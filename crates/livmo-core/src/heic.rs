use std::collections::HashMap;

use crate::error::LivmoError;
use crate::exif::{read_apple_content_identifier, write_apple_content_identifier};
use crate::isobmff::{iter_boxes, make_box};
use crate::types::MotionPhotoVersion;
use crate::xmp::{MotionPhotoXmp, parse_motion_photo_xmp, strip_motion_photo_xmp};

const HEIC_BRANDS: [&[u8; 4]; 5] = [b"heic", b"heix", b"mif1", b"msf1", b"hevc"];

/// Inspected metadata extracted from an HEIC/HEIF container.
#[derive(Debug, Clone, Default)]
pub struct HeicInfo {
    pub asset_id: Option<String>,
    pub motion_xmp: Option<MotionPhotoXmp>,
    pub motion_version: Option<MotionPhotoVersion>,
    pub trailing_video_offset: Option<u64>,
    pub trailing_video_length: Option<u64>,
    pub presentation_timestamp_us: Option<i64>,
}

/// Return `true` if `data` starts with a HEIC/HEIF `ftyp` box.
pub fn is_heic(data: &[u8]) -> bool {
    if data.len() < 12 || &data[4..8] != b"ftyp" {
        return false;
    }
    let ftyp_size = u32::from_be_bytes(data[0..4].try_into().unwrap()) as usize;
    let end = ftyp_size.min(data.len());
    let major = &data[8..12];
    if HEIC_BRANDS.iter().any(|b| b.as_slice() == major) {
        return true;
    }
    let mut pos = 16;
    while pos + 4 <= end {
        let compat = &data[pos..pos + 4];
        if HEIC_BRANDS.iter().any(|b| b.as_slice() == compat) {
            return true;
        }
        pos += 4;
    }
    false
}

/// Inspect a HEIC/HEIF buffer for EXIF Apple MakerNote Tag 17 and Motion Photo XMP / trailing MP4.
pub fn inspect_heic(data: &[u8]) -> Result<HeicInfo, LivmoError> {
    if !is_heic(data) {
        return Err(LivmoError::InvalidHeic("not an HEIC/HEIF file".into()));
    }

    // Parse top-level ISOBMFF boxes carefully; trailing MP4 bytes after the primary HEIC
    // container may cause iter_boxes on the whole file to hit a second ftyp or trailing data.
    let (top_boxes, container_end) = iter_heic_container_boxes(data)?;
    let meta_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"meta")
        .ok_or_else(|| LivmoError::InvalidHeic("missing meta box".into()))?;

    let meta_payload = meta_box.payload(data);
    if meta_payload.len() < 4 {
        return Err(LivmoError::InvalidHeic("truncated meta box".into()));
    }
    let meta_children_slice = &meta_payload[4..]; // FullBox version + flags
    let meta_children = iter_boxes(meta_children_slice)
        .map_err(|e| LivmoError::InvalidHeic(e.to_string()))?;

    let mut item_types: HashMap<u32, ItemKind> = HashMap::new();
    if let Some(iinf) = meta_children.iter().find(|b| &b.box_type == b"iinf") {
        parse_iinf(iinf.payload(meta_children_slice), &mut item_types);
    }

    let idat_payload = meta_children
        .iter()
        .find(|b| &b.box_type == b"idat")
        .map(|b| b.payload(meta_children_slice));

    let mut info = HeicInfo::default();
    if let Some(iloc) = meta_children.iter().find(|b| &b.box_type == b"iloc") {
        let locations = parse_iloc(iloc.payload(meta_children_slice), 0)?;
        for loc in locations {
            let Some(kind) = item_types.get(&loc.item_id) else {
                continue;
            };
            let Some(item_bytes) = resolve_iloc_slice(data, idat_payload, &loc) else {
                continue;
            };
            match kind {
                ItemKind::Exif => {
                    // HEIF Exif items start with a 4-byte offset before the TIFF header.
                    if item_bytes.len() > 4 {
                        let tiff_offset =
                            u32::from_be_bytes(item_bytes[0..4].try_into().unwrap()) as usize;
                        let start = 4usize.saturating_add(tiff_offset);
                        if start < item_bytes.len()
                            && let Some(id) = read_apple_content_identifier(&item_bytes[start..])
                        {
                            info.asset_id = Some(id);
                        }
                    }
                }
                ItemKind::Xmp => {
                    if let Ok(xml) = std::str::from_utf8(item_bytes)
                        && let Some(mp) = parse_motion_photo_xmp(xml)
                    {
                        info.motion_xmp = Some(mp);
                    }
                }
            }
        }
    }

    if let Some(ref mp) = info.motion_xmp
        && (data.len() as u64) >= mp.video_length
    {
        let start = (data.len() as u64) - mp.video_length;
        if start >= container_end as u64 || data.get(start as usize + 4..start as usize + 8) == Some(b"ftyp") {
            let mut version = mp.version;
            if version == MotionPhotoVersion::V1
                && crate::vivo::has_vivo_ext_info_box(&data[start as usize..])
            {
                version = MotionPhotoVersion::VivoLive;
            }
            info.trailing_video_offset = Some(start);
            info.trailing_video_length = Some(mp.video_length);
            info.motion_version = Some(version);
        }
    }

    // Fallback for Samsung HEIF Motion Photos storing embedded MP4 inside an `mpvd` box.
    if info.trailing_video_offset.is_none()
        && let Some(mpvd) = top_boxes.iter().find(|b| &b.box_type == b"mpvd")
    {
        let payload = mpvd.payload(data);
        if payload.len() >= 12 && &payload[4..8] == b"ftyp" {
            info.trailing_video_offset = Some((mpvd.start + mpvd.header_size) as u64);
            info.trailing_video_length = Some(payload.len() as u64);
            info.motion_version = info.motion_xmp.as_ref().map(|m| m.version).or(Some(MotionPhotoVersion::V1));
        }
    }

    // Fallback for versionless Samsung HEIC storing `MotionPhoto_Data` + MP4 inside `sefd`.
    if info.trailing_video_offset.is_none()
        && let Some(sefd) = top_boxes.iter().find(|b| &b.box_type == b"sefd")
    {
        let payload = sefd.payload(data);
        const MARKER: &[u8] = b"MotionPhoto_Data";
        if let Some(pos) = payload.windows(MARKER.len()).position(|w| w == MARKER) {
            let mp4_rel = pos + MARKER.len();
            if payload.len() >= mp4_rel + 12 && &payload[mp4_rel + 4..mp4_rel + 8] == b"ftyp" {
                let abs_start = sefd.start + sefd.header_size + mp4_rel;
                info.trailing_video_offset = Some(abs_start as u64);
                info.trailing_video_length = Some((payload.len() - mp4_rel) as u64);
                info.motion_version = Some(MotionPhotoVersion::SamsungMotionPhotoData);
            }
        }
    }

    // Fallback for Huawei / HarmonyOS `LIVE_` trailing footer appended after HEIC container.
    if info.trailing_video_offset.is_none()
        && let Some(hw) = crate::huawei::parse_huawei_live_trailer(data)
    {
        info.trailing_video_offset = Some(hw.video_offset as u64);
        info.trailing_video_length = Some(hw.video_length as u64);
        info.motion_version = Some(MotionPhotoVersion::HuaweiLive);
        info.presentation_timestamp_us = Some(hw.presentation_timestamp_us);
    }

    Ok(info)
}

/// Extract the raw EXIF bytes (without the 4-byte HEIF Exif offset prefix) from an HEIC buffer.
pub fn read_heic_exif_bytes(data: &[u8]) -> Result<Option<Vec<u8>>, LivmoError> {
    if !is_heic(data) {
        return Err(LivmoError::InvalidHeic("not an HEIC/HEIF file".into()));
    }
    let (top_boxes, _) = iter_heic_container_boxes(data)?;
    let meta_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"meta")
        .ok_or_else(|| LivmoError::InvalidHeic("missing meta box".into()))?;
    let meta_payload = meta_box.payload(data);
    if meta_payload.len() < 4 {
        return Err(LivmoError::InvalidHeic("truncated meta box".into()));
    }
    let meta_children_slice = &meta_payload[4..];
    let meta_children = iter_boxes(meta_children_slice)
        .map_err(|e| LivmoError::InvalidHeic(e.to_string()))?;

    let mut item_types: HashMap<u32, ItemKind> = HashMap::new();
    if let Some(iinf) = meta_children.iter().find(|b| &b.box_type == b"iinf") {
        parse_iinf(iinf.payload(meta_children_slice), &mut item_types);
    }
    let idat_payload = meta_children
        .iter()
        .find(|b| &b.box_type == b"idat")
        .map(|b| b.payload(meta_children_slice));
    let Some(iloc) = meta_children.iter().find(|b| &b.box_type == b"iloc") else {
        return Ok(None);
    };
    let locations = parse_iloc(iloc.payload(meta_children_slice), 0)?;
    for loc in locations {
        if matches!(item_types.get(&loc.item_id), Some(ItemKind::Exif))
            && let Some(item_bytes) = resolve_iloc_slice(data, idat_payload, &loc)
            && item_bytes.len() > 4
        {
            let tiff_offset = u32::from_be_bytes(item_bytes[0..4].try_into().unwrap()) as usize;
            let start = 4usize.saturating_add(tiff_offset);
            if start < item_bytes.len() {
                return Ok(Some(item_bytes[start..].to_vec()));
            }
        }
    }
    Ok(None)
}

/// Strip embedded Motion Photo video from an HEIC file and inject Apple MakerNote Tag `17` (`asset_id`)
/// by appending a new `mdat` box and patching the `Exif` item's `iloc` extent in-place.
pub fn strip_motion_video_and_set_asset_id(
    data: &[u8],
    asset_id: &str,
) -> Result<Vec<u8>, LivmoError> {
    if !is_heic(data) {
        return Err(LivmoError::InvalidHeic("not an HEIC/HEIF file".into()));
    }
    let (top_boxes, container_end) = iter_heic_container_boxes(data)?;

    // Strip any trailing concatenated MP4 as well as trailing Samsung `mpvd` / `sefd` boxes.
    let mut keep_end = container_end;
    for b in top_boxes.iter().rev() {
        if (&b.box_type == b"mpvd" || &b.box_type == b"sefd") && b.start + b.size == keep_end {
            keep_end = b.start;
        } else {
            break;
        }
    }
    let mut clean = data[..keep_end].to_vec();

    let meta_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"meta" && b.start + b.size <= keep_end)
        .ok_or_else(|| LivmoError::InvalidHeic("missing meta box".into()))?;
    let meta_payload_abs = meta_box.start + meta_box.header_size;
    let meta_payload = meta_box.payload(data);
    if meta_payload.len() < 4 {
        return Err(LivmoError::InvalidHeic("truncated meta box".into()));
    }
    let meta_children_abs = meta_payload_abs + 4;
    let meta_children_slice = &meta_payload[4..];
    let meta_children = iter_boxes(meta_children_slice)
        .map_err(|e| LivmoError::InvalidHeic(e.to_string()))?;

    let mut item_types: HashMap<u32, ItemKind> = HashMap::new();
    if let Some(iinf) = meta_children.iter().find(|b| &b.box_type == b"iinf") {
        parse_iinf(iinf.payload(meta_children_slice), &mut item_types);
    }

    let idat_payload_abs = meta_children
        .iter()
        .find(|b| &b.box_type == b"idat")
        .map(|b| meta_children_abs + b.start + b.header_size);
    let iloc = meta_children
        .iter()
        .find(|b| &b.box_type == b"iloc")
        .ok_or_else(|| LivmoError::InvalidHeic("missing iloc box".into()))?;
    let iloc_payload_abs = meta_children_abs + iloc.start + iloc.header_size;
    let locations = parse_iloc(iloc.payload(meta_children_slice), iloc_payload_abs)?;

    // If an XMP item exists inside the HEIC and contains MotionPhoto tags, scrub those tags in-place
    // (space-padded to exact original length) so no other item offsets shift.
    for loc in &locations {
        if matches!(item_types.get(&loc.item_id), Some(ItemKind::Xmp)) {
            let abs_off = match loc.construction_method {
                0 => Some(loc.offset),
                1 => idat_payload_abs.and_then(|base| base.checked_add(loc.offset)),
                _ => None,
            };
            let Some(off) = abs_off else { continue };
            let Some(end) = off.checked_add(loc.length) else { continue };
            if end <= clean.len()
                && let Ok(xml) = std::str::from_utf8(&clean[off..end])
                && parse_motion_photo_xmp(xml).is_some()
            {
                let replacement = strip_motion_photo_xmp(xml).unwrap_or_default();
                if replacement.len() <= loc.length {
                    clean[off..end].fill(b' ');
                    clean[off..off + replacement.len()]
                        .copy_from_slice(replacement.as_bytes());
                }
            }
        }
    }

    let exif_loc = locations
        .into_iter()
        .find(|loc| matches!(item_types.get(&loc.item_id), Some(ItemKind::Exif)))
        .ok_or_else(|| {
            LivmoError::InvalidHeic("HEIC has no patchable Exif item in iloc".into())
        })?;

    if exif_loc.construction_method != 0 {
        return Err(LivmoError::InvalidHeic(
            "HEIC Exif item uses non-file construction_method".into(),
        ));
    }

    let existing_tiff = {
        let end = exif_loc.offset.saturating_add(exif_loc.length);
        if end <= data.len() && exif_loc.length > 4 {
            let item_bytes = &data[exif_loc.offset..end];
            let tiff_offset = u32::from_be_bytes(item_bytes[0..4].try_into().unwrap()) as usize;
            let start = 4usize.saturating_add(tiff_offset);
            if start < item_bytes.len() {
                Some(&item_bytes[start..])
            } else {
                None
            }
        } else {
            None
        }
    };

    let updated_exif_with_prefix = write_apple_content_identifier(existing_tiff, asset_id)?;
    let tiff_bytes = updated_exif_with_prefix
        .strip_prefix(b"Exif\0\0")
        .unwrap_or(&updated_exif_with_prefix);

    let mut new_heif_exif = Vec::with_capacity(4 + tiff_bytes.len());
    new_heif_exif.extend_from_slice(&0u32.to_be_bytes());
    new_heif_exif.extend_from_slice(tiff_bytes);

    let new_mdat_box = make_box(*b"mdat", &new_heif_exif);
    let mdat_hdr_size = if new_heif_exif.len() + 8 > u32::MAX as usize {
        16
    } else {
        8
    };
    let new_exif_file_offset = (clean.len() + mdat_hdr_size) as u64;
    let rel_offset = new_exif_file_offset
        .checked_sub(exif_loc.base_offset)
        .ok_or_else(|| LivmoError::InvalidHeic("iloc base_offset exceeds new mdat offset".into()))?;

    clean.extend_from_slice(&new_mdat_box);

    write_uint_n(
        &mut clean,
        exif_loc.extent_offset_field_abs,
        exif_loc.offset_size,
        rel_offset,
    )?;
    write_uint_n(
        &mut clean,
        exif_loc.extent_length_field_abs,
        exif_loc.length_size,
        new_heif_exif.len() as u64,
    )?;

    Ok(clean)
}

#[derive(Debug, Clone, Copy)]
enum ItemKind {
    Exif,
    Xmp,
}

fn iter_heic_container_boxes(data: &[u8]) -> Result<(Vec<crate::isobmff::BoxSlice>, usize), LivmoError> {
    let mut boxes = Vec::new();
    let mut offset = 0;
    let mut seen_ftyp = false;

    while offset + 8 <= data.len() {
        let size32 = u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
        let box_type: [u8; 4] = data[offset + 4..offset + 8].try_into().unwrap();
        if seen_ftyp && &box_type == b"ftyp" {
            // Trailing concatenated MP4 starts here.
            break;
        }
        if &box_type == b"ftyp" {
            seen_ftyp = true;
        }
        let (header_size, size) = if size32 == 1 {
            if offset + 16 > data.len() {
                break;
            }
            let size64_u64 =
                u64::from_be_bytes(data[offset + 8..offset + 16].try_into().unwrap());
            let Ok(size64) = usize::try_from(size64_u64) else {
                break;
            };
            (16, size64)
        } else if size32 == 0 {
            (8, data.len() - offset)
        } else {
            (8, size32)
        };
        let Some(end) = offset.checked_add(size) else {
            break;
        };
        if size < header_size || end > data.len() {
            break;
        }
        boxes.push(crate::isobmff::BoxSlice {
            box_type,
            start: offset,
            header_size,
            size,
        });
        offset = end;
    }

    Ok((boxes, offset))
}

fn parse_iinf(payload: &[u8], out: &mut HashMap<u32, ItemKind>) {
    if payload.len() < 6 {
        return;
    }
    let version = payload[0];
    let (count_len, start) = if version == 0 { (2, 4) } else { (4, 4) };
    if payload.len() < start + count_len {
        return;
    }
    let entries_slice = &payload[start + count_len..];
    let Ok(entries) = iter_boxes(entries_slice) else {
        return;
    };

    for infe in entries {
        if &infe.box_type != b"infe" {
            continue;
        }
        let p = infe.payload(entries_slice);
        if p.len() < 8 {
            continue;
        }
        let infe_ver = p[0];
        if infe_ver == 2 && p.len() >= 12 {
            let item_id = u16::from_be_bytes(p[4..6].try_into().unwrap()) as u32;
            let item_type = &p[8..12];
            if item_type == b"Exif" {
                out.insert(item_id, ItemKind::Exif);
            } else if item_type == b"mime" {
                let rest = &p[12..];
                if rest.windows(b"application/rdf+xml".len()).any(|w| w == b"application/rdf+xml") {
                    out.insert(item_id, ItemKind::Xmp);
                }
            }
        } else if infe_ver == 3 && p.len() >= 14 {
            let item_id = u32::from_be_bytes(p[4..8].try_into().unwrap());
            let item_type = &p[10..14];
            if item_type == b"Exif" {
                out.insert(item_id, ItemKind::Exif);
            } else if item_type == b"mime" {
                let rest = &p[14..];
                if rest.windows(b"application/rdf+xml".len()).any(|w| w == b"application/rdf+xml") {
                    out.insert(item_id, ItemKind::Xmp);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct IlocExtent {
    item_id: u32,
    construction_method: u8,
    base_offset: u64,
    offset: usize,
    length: usize,
    offset_size: usize,
    length_size: usize,
    extent_offset_field_abs: usize,
    extent_length_field_abs: usize,
}

fn parse_iloc(payload: &[u8], payload_abs_offset: usize) -> Result<Vec<IlocExtent>, LivmoError> {
    if payload.len() < 8 {
        return Err(LivmoError::InvalidHeic("truncated iloc box".into()));
    }
    let version = payload[0];
    let offset_size = (payload[4] >> 4) as usize;
    let length_size = (payload[4] & 0x0F) as usize;
    let base_offset_size = (payload[5] >> 4) as usize;
    let index_size = if version == 1 || version == 2 {
        (payload[5] & 0x0F) as usize
    } else {
        0
    };

    let mut pos = 6;
    let item_count = if version < 2 {
        if pos + 2 > payload.len() {
            return Ok(Vec::new());
        }
        let c = u16::from_be_bytes(payload[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        c
    } else {
        if pos + 4 > payload.len() {
            return Ok(Vec::new());
        }
        let c = u32::from_be_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        c
    };

    let mut results = Vec::new();
    for _ in 0..item_count {
        let item_id = if version < 2 {
            if pos + 2 > payload.len() {
                break;
            }
            let id = u16::from_be_bytes(payload[pos..pos + 2].try_into().unwrap()) as u32;
            pos += 2;
            id
        } else {
            if pos + 4 > payload.len() {
                break;
            }
            let id = u32::from_be_bytes(payload[pos..pos + 4].try_into().unwrap());
            pos += 4;
            id
        };

        let construction_method = if version == 1 || version == 2 {
            if pos + 2 > payload.len() {
                break;
            }
            let cm = payload[pos + 1] & 0x0F;
            pos += 2;
            cm
        } else {
            0
        };

        if pos + 2 > payload.len() {
            break;
        }
        let _data_ref_idx = u16::from_be_bytes(payload[pos..pos + 2].try_into().unwrap());
        pos += 2;

        let Some(base_offset) = read_uint_n(payload, &mut pos, base_offset_size) else {
            break;
        };

        if pos + 2 > payload.len() {
            break;
        }
        let extent_count = u16::from_be_bytes(payload[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;

        let mut first_extent: Option<IlocExtent> = None;
        let mut truncated = false;
        for i in 0..extent_count {
            if read_uint_n(payload, &mut pos, index_size).is_none() {
                truncated = true;
                break;
            }
            let off_field_abs = payload_abs_offset + pos;
            let Some(ext_off) = read_uint_n(payload, &mut pos, offset_size) else {
                truncated = true;
                break;
            };
            let len_field_abs = payload_abs_offset + pos;
            let Some(ext_len) = read_uint_n(payload, &mut pos, length_size) else {
                truncated = true;
                break;
            };
            if i == 0 && extent_count == 1 && ext_len > 0 {
                if let Some(abs_off_u64) = base_offset.checked_add(ext_off)
                    && let Ok(abs_off) = usize::try_from(abs_off_u64)
                    && let Ok(length) = usize::try_from(ext_len)
                {
                    first_extent = Some(IlocExtent {
                        item_id,
                        construction_method,
                        base_offset,
                        offset: abs_off,
                        length,
                        offset_size,
                        length_size,
                        extent_offset_field_abs: off_field_abs,
                        extent_length_field_abs: len_field_abs,
                    });
                }
            }
        }
        if truncated {
            break;
        }
        if let Some(ext) = first_extent {
            results.push(ext);
        }
    }

    Ok(results)
}

fn resolve_iloc_slice<'a>(
    data: &'a [u8],
    idat_payload: Option<&'a [u8]>,
    loc: &IlocExtent,
) -> Option<&'a [u8]> {
    let end = loc.offset.checked_add(loc.length)?;
    match loc.construction_method {
        0 => data.get(loc.offset..end),
        1 => idat_payload?.get(loc.offset..end),
        _ => None,
    }
}

fn read_uint_n(data: &[u8], pos: &mut usize, size: usize) -> Option<u64> {
    if size == 0 {
        return Some(0);
    }
    if *pos + size > data.len() {
        return None;
    }
    let mut val = 0u64;
    for &b in &data[*pos..*pos + size] {
        val = (val << 8) | (b as u64);
    }
    *pos += size;
    Some(val)
}

fn write_uint_n(data: &mut [u8], abs_pos: usize, size: usize, value: u64) -> Result<(), LivmoError> {
    if size == 0 || size > 8 || abs_pos.checked_add(size).is_none_or(|end| end > data.len()) {
        return Err(LivmoError::InvalidHeic("invalid iloc field size or offset".into()));
    }
    let max_val = if size >= 8 {
        u64::MAX
    } else {
        (1u64 << (size * 8)) - 1
    };
    if value > max_val {
        return Err(LivmoError::InvalidHeic(
            "patched iloc value exceeds field width".into(),
        ));
    }
    let be = value.to_be_bytes();
    data[abs_pos..abs_pos + size].copy_from_slice(&be[8 - size..8]);
    Ok(())
}
