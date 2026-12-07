use crate::error::LivmoError;

const EXIF_HEADER: &[u8; 6] = b"Exif\0\0";
const APPLE_MN_PREFIX: &[u8; 10] = b"Apple iOS\0";

const TAG_ORIENTATION: u16 = 0x0112;
const TAG_EXIF_IFD: u16 = 0x8769;
const TAG_GPS_IFD: u16 = 0x8825;
const TAG_INTEROP_IFD: u16 = 0xA005;
const TAG_MAKER_NOTE: u16 = 0x927C;
const TAG_JPEG_INTERCHANGE_FORMAT: u16 = 0x0201;
const TAG_JPEG_INTERCHANGE_FORMAT_LENGTH: u16 = 0x0202;
const TAG_APPLE_CONTENT_ID: u16 = 0x0011;

const TYPE_ASCII: u16 = 2;
const TYPE_SHORT: u16 = 3;
const TYPE_LONG: u16 = 4;
const TYPE_UNDEFINED: u16 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    fn read_u16(self, b: &[u8]) -> Option<u16> {
        let arr: [u8; 2] = b.get(..2)?.try_into().ok()?;
        Some(match self {
            Self::Little => u16::from_le_bytes(arr),
            Self::Big => u16::from_be_bytes(arr),
        })
    }

    fn read_u32(self, b: &[u8]) -> Option<u32> {
        let arr: [u8; 4] = b.get(..4)?.try_into().ok()?;
        Some(match self {
            Self::Little => u32::from_le_bytes(arr),
            Self::Big => u32::from_be_bytes(arr),
        })
    }

    fn write_u16(self, v: u16, out: &mut Vec<u8>) {
        let bytes = match self {
            Self::Little => v.to_le_bytes(),
            Self::Big => v.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_u32(self, v: u32, out: &mut Vec<u8>) {
        let bytes = match self {
            Self::Little => v.to_le_bytes(),
            Self::Big => v.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }
}

#[derive(Debug, Clone)]
struct IfdEntry {
    tag: u16,
    typ: u16,
    count: u32,
    raw_value: Vec<u8>,
}

fn type_unit_size(typ: u16) -> Option<usize> {
    match typ {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 => Some(4),
        5 | 10 | 12 => Some(8),
        13 => Some(4), // IFD pointer
        _ => None,
    }
}

fn strip_exif_prefix(data: &[u8]) -> &[u8] {
    data.strip_prefix(EXIF_HEADER).unwrap_or(data)
}

fn parse_tiff_header(tiff: &[u8]) -> Result<(Endian, usize), LivmoError> {
    if tiff.len() < 8 {
        return Err(LivmoError::InvalidExif("TIFF header too short".into()));
    }
    let endian = match &tiff[0..2] {
        b"II" => Endian::Little,
        b"MM" => Endian::Big,
        _ => return Err(LivmoError::InvalidExif("invalid TIFF byte order".into())),
    };
    if endian.read_u16(&tiff[2..4]) != Some(42) {
        return Err(LivmoError::InvalidExif("invalid TIFF magic 42".into()));
    }
    let ifd0_offset = endian
        .read_u32(&tiff[4..8])
        .ok_or_else(|| LivmoError::InvalidExif("missing IFD0 offset".into()))?
        as usize;
    Ok((endian, ifd0_offset))
}

fn parse_ifd(
    buf: &[u8],
    ifd_offset: usize,
    endian: Endian,
    base_offset: usize,
) -> Result<(Vec<IfdEntry>, u32), LivmoError> {
    let entries_start = ifd_offset
        .checked_add(2)
        .filter(|&end| end <= buf.len())
        .ok_or_else(|| LivmoError::InvalidExif("IFD offset out of bounds".into()))?;
    let count = endian
        .read_u16(&buf[ifd_offset..entries_start])
        .ok_or_else(|| LivmoError::InvalidExif("missing IFD entry count".into()))?
        as usize;

    let table_bytes = count
        .checked_mul(12)
        .ok_or_else(|| LivmoError::InvalidExif("IFD entry count overflow".into()))?;
    let next_ifd_pos = entries_start
        .checked_add(table_bytes)
        .ok_or_else(|| LivmoError::InvalidExif("IFD offset overflow".into()))?;
    let next_ifd_end = next_ifd_pos
        .checked_add(4)
        .ok_or_else(|| LivmoError::InvalidExif("IFD offset overflow".into()))?;
    if next_ifd_end > buf.len() {
        return Err(LivmoError::InvalidExif("IFD entries extend past buffer".into()));
    }

    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let off = entries_start + i * 12;
        let tag = endian.read_u16(&buf[off..off + 2]).unwrap();
        let typ = endian.read_u16(&buf[off + 2..off + 4]).unwrap();
        let val_count = endian.read_u32(&buf[off + 4..off + 8]).unwrap();
        let inline_or_ptr = &buf[off + 8..off + 12];

        let unit = type_unit_size(typ).unwrap_or(1);
        let Some(byte_len) = (val_count as usize).checked_mul(unit) else {
            continue;
        };

        let raw_value = if byte_len <= 4 {
            inline_or_ptr[..byte_len].to_vec()
        } else {
            let ptr = endian.read_u32(inline_or_ptr).unwrap() as usize;
            let Some(abs) = base_offset.checked_add(ptr) else {
                continue;
            };
            let Some(end) = abs.checked_add(byte_len) else {
                continue;
            };
            if end > buf.len() {
                // Skip malformed out-of-bounds vendor tags gracefully (Postel's law).
                continue;
            }
            buf[abs..end].to_vec()
        };

        entries.push(IfdEntry {
            tag,
            typ,
            count: val_count,
            raw_value,
        });
    }

    let next_ifd = endian.read_u32(&buf[next_ifd_pos..next_ifd_pos + 4]).unwrap();
    Ok((entries, next_ifd))
}

fn entry_as_u32(entry: &IfdEntry, endian: Endian) -> Option<u32> {
    if entry.raw_value.len() >= 4 {
        endian.read_u32(&entry.raw_value[..4])
    } else if entry.raw_value.len() >= 2 {
        endian.read_u16(&entry.raw_value[..2]).map(u32::from)
    } else {
        None
    }
}

/// Normalize IFD0 `Orientation` (`0x0112`) to `1` (upright) in-place when pixels have already been rotated.
pub fn normalize_exif_orientation_to_1(exif_payload: &[u8]) -> Option<Vec<u8>> {
    let prefix_len = if exif_payload.starts_with(EXIF_HEADER) {
        EXIF_HEADER.len()
    } else {
        0
    };
    let tiff = &exif_payload[prefix_len..];
    let (endian, ifd0_offset) = parse_tiff_header(tiff).ok()?;
    let entries_start = ifd0_offset.checked_add(2).filter(|&end| end <= tiff.len())?;
    let count = endian.read_u16(&tiff[ifd0_offset..entries_start])? as usize;
    let table_bytes = count.checked_mul(12)?;
    if entries_start.checked_add(table_bytes)? > tiff.len() {
        return None;
    }
    for i in 0..count {
        let off = entries_start + i * 12;
        let tag = endian.read_u16(&tiff[off..off + 2])?;
        if tag == TAG_ORIENTATION {
            let mut out = exif_payload.to_vec();
            let abs = prefix_len + off;
            let mut tmp = Vec::with_capacity(10);
            endian.write_u16(TYPE_SHORT, &mut tmp);
            endian.write_u32(1, &mut tmp);
            endian.write_u16(1, &mut tmp);
            tmp.extend_from_slice(&[0, 0]);
            out[abs + 2..abs + 12].copy_from_slice(&tmp);
            return Some(out);
        }
    }
    None
}

/// Read Apple Content Identifier (`AssetIdentifier`) from EXIF payload (with or without `Exif\0\0` prefix).
pub fn read_apple_content_identifier(exif_payload: &[u8]) -> Option<String> {
    let tiff = strip_exif_prefix(exif_payload);
    let (endian, ifd0_offset) = parse_tiff_header(tiff).ok()?;
    let (ifd0, _) = parse_ifd(tiff, ifd0_offset, endian, 0).ok()?;

    let exif_ifd_off = ifd0
        .iter()
        .find(|e| e.tag == TAG_EXIF_IFD)
        .and_then(|e| entry_as_u32(e, endian))? as usize;

    let (exif_ifd, _) = parse_ifd(tiff, exif_ifd_off, endian, 0).ok()?;
    let maker_note = exif_ifd.iter().find(|e| e.tag == TAG_MAKER_NOTE)?;

    parse_apple_makernote_content_id(&maker_note.raw_value)
}

fn parse_apple_makernote_content_id(mn: &[u8]) -> Option<String> {
    if !mn.starts_with(APPLE_MN_PREFIX) || mn.len() < 16 {
        return None;
    }
    let mn_endian = match &mn[12..14] {
        b"MM" => Endian::Big,
        b"II" => Endian::Little,
        _ => return None,
    };
    let (entries, _) = parse_ifd(mn, 14, mn_endian, 0).ok()?;
    let tag17 = entries.iter().find(|e| e.tag == TAG_APPLE_CONTENT_ID)?;
    let s = std::str::from_utf8(&tag17.raw_value)
        .ok()?
        .trim_end_matches('\0')
        .trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

/// Build or update an EXIF payload (`Exif\0\0...`) containing Apple MakerNote Tag `17` (`asset_id`).
pub fn write_apple_content_identifier(
    existing_exif: Option<&[u8]>,
    asset_id: &str,
) -> Result<Vec<u8>, LivmoError> {
    let Some(existing) = existing_exif else {
        let mn = build_apple_makernote(None, asset_id)?;
        return Ok(build_minimal_exif_with_makernote(&mn));
    };

    let tiff = strip_exif_prefix(existing);
    let (endian, ifd0_offset) = parse_tiff_header(tiff)?;
    let (mut ifd0, next_ifd0) = parse_ifd(tiff, ifd0_offset, endian, 0)?;

    // Parse optional sub-IFDs & IFD1 thumbnail so every pointer stays valid after repacking.
    let mut exif_ifd = if let Some(e) = ifd0.iter().find(|e| e.tag == TAG_EXIF_IFD) {
        let off = entry_as_u32(e, endian).ok_or_else(|| {
            LivmoError::InvalidExif("invalid ExifIFD pointer".into())
        })? as usize;
        parse_ifd(tiff, off, endian, 0)?.0
    } else {
        Vec::new()
    };

    let gps_ifd = if let Some(e) = ifd0.iter().find(|e| e.tag == TAG_GPS_IFD) {
        let off = entry_as_u32(e, endian).ok_or_else(|| {
            LivmoError::InvalidExif("invalid GPSIFD pointer".into())
        })? as usize;
        Some(parse_ifd(tiff, off, endian, 0)?.0)
    } else {
        None
    };

    let interop_ifd = if let Some(e) = exif_ifd.iter().find(|e| e.tag == TAG_INTEROP_IFD) {
        let off = entry_as_u32(e, endian).ok_or_else(|| {
            LivmoError::InvalidExif("invalid InteropIFD pointer".into())
        })? as usize;
        Some(parse_ifd(tiff, off, endian, 0)?.0)
    } else {
        None
    };

    let mut ifd1_and_thumb: Option<(Vec<IfdEntry>, Vec<u8>)> = None;
    if next_ifd0 != 0 && (next_ifd0 as usize) < tiff.len()
        && let Ok((mut ifd1, _)) = parse_ifd(tiff, next_ifd0 as usize, endian, 0)
    {
        let thumb_off = ifd1
            .iter()
            .find(|e| e.tag == TAG_JPEG_INTERCHANGE_FORMAT)
            .and_then(|e| entry_as_u32(e, endian))
            .map(|v| v as usize);
        let thumb_len = ifd1
            .iter()
            .find(|e| e.tag == TAG_JPEG_INTERCHANGE_FORMAT_LENGTH)
            .and_then(|e| entry_as_u32(e, endian))
            .map(|v| v as usize);

        let thumb_bytes = match (thumb_off, thumb_len) {
            (Some(o), Some(l)) if o.checked_add(l).is_some_and(|end| end <= tiff.len()) => {
                tiff[o..o + l].to_vec()
            }
            _ => Vec::new(),
        };
        if thumb_bytes.is_empty() {
            ifd1.retain(|e| {
                e.tag != TAG_JPEG_INTERCHANGE_FORMAT && e.tag != TAG_JPEG_INTERCHANGE_FORMAT_LENGTH
            });
        }
        ifd1_and_thumb = Some((ifd1, thumb_bytes));
    }

    // Update MakerNote inside ExifIFD.
    let existing_mn = exif_ifd
        .iter()
        .find(|e| e.tag == TAG_MAKER_NOTE)
        .map(|e| e.raw_value.as_slice());
    let new_mn = build_apple_makernote(existing_mn, asset_id)?;
    upsert_entry(
        &mut exif_ifd,
        IfdEntry {
            tag: TAG_MAKER_NOTE,
            typ: TYPE_UNDEFINED,
            count: new_mn.len() as u32,
            raw_value: new_mn,
        },
    );

    // Normalize malformed Orientation tags (e.g. Xiaomi writing Orientation=0 as LONG),
    // which can cause strict decoders like Apple PhotoKit / ImageIO to reject the resource.
    if let Some(orient) = ifd0.iter_mut().find(|e| e.tag == TAG_ORIENTATION) {
        let val = entry_as_u32(orient, endian).unwrap_or(0);
        let safe_val: u16 = if (1..=8).contains(&val) { val as u16 } else { 1 };
        orient.typ = TYPE_SHORT;
        orient.count = 1;
        let mut raw = Vec::with_capacity(2);
        endian.write_u16(safe_val, &mut raw);
        orient.raw_value = raw;
    }

    // Ensure IFD0 has ExifIFD pointer placeholder (will be patched below).
    upsert_entry(
        &mut ifd0,
        IfdEntry {
            tag: TAG_EXIF_IFD,
            typ: TYPE_LONG,
            count: 1,
            raw_value: vec![0; 4],
        },
    );

    // Compute exact layout sequentially starting at TIFF offset 8.
    let mut out = Vec::new();
    out.extend_from_slice(EXIF_HEADER);
    let tiff_start = out.len();
    match endian {
        Endian::Little => out.extend_from_slice(b"II"),
        Endian::Big => out.extend_from_slice(b"MM"),
    }
    endian.write_u16(42, &mut out);
    endian.write_u32(8, &mut out); // IFD0 starts immediately at offset 8

    let ifd0_size = ifd_block_size(&ifd0);
    let exif_ifd_offset = 8 + ifd0_size;
    let exif_ifd_size = ifd_block_size(&exif_ifd);

    let mut cursor = exif_ifd_offset + exif_ifd_size;
    let gps_ifd_offset = gps_ifd.as_ref().map(|g| {
        let off = cursor;
        cursor += ifd_block_size(g);
        off
    });
    let interop_ifd_offset = interop_ifd.as_ref().map(|i| {
        let off = cursor;
        cursor += ifd_block_size(i);
        off
    });
    let ifd1_offset = ifd1_and_thumb.as_ref().map(|(entries, _)| {
        let off = cursor;
        cursor += ifd_block_size(entries);
        off
    });

    // Patch pointer tags now that every IFD's exact TIFF offset is known.
    patch_u32_entry(&mut ifd0, TAG_EXIF_IFD, exif_ifd_offset as u32, endian);
    if let Some(off) = gps_ifd_offset {
        patch_u32_entry(&mut ifd0, TAG_GPS_IFD, off as u32, endian);
    }
    if let Some(off) = interop_ifd_offset {
        patch_u32_entry(&mut exif_ifd, TAG_INTEROP_IFD, off as u32, endian);
    }

    // Reserve space for all IFD tables + out-of-line data area.
    let total_ifd_bytes = cursor - 8;
    out.resize(tiff_start + 8 + total_ifd_bytes, 0);

    let mut data_tail = cursor;
    // Write thumbnail bytes if present, and patch IFD1 pointer before serializing IFD1.
    if let Some((ref mut ifd1, ref thumb)) = ifd1_and_thumb
        && !thumb.is_empty()
    {
        let thumb_off = data_tail;
        out.extend_from_slice(thumb);
        data_tail += thumb.len();
        patch_u32_entry(ifd1, TAG_JPEG_INTERCHANGE_FORMAT, thumb_off as u32, endian);
        patch_u32_entry(
            ifd1,
            TAG_JPEG_INTERCHANGE_FORMAT_LENGTH,
            thumb.len() as u32,
            endian,
        );
    }

    let _ = data_tail;
    write_ifd_at(
        &mut out,
        tiff_start,
        8,
        &ifd0,
        ifd1_offset.unwrap_or(0) as u32,
        endian,
    );
    write_ifd_at(&mut out, tiff_start, exif_ifd_offset, &exif_ifd, 0, endian);
    if let (Some(gps), Some(off)) = (gps_ifd.as_ref(), gps_ifd_offset) {
        write_ifd_at(&mut out, tiff_start, off, gps, 0, endian);
    }
    if let (Some(interop), Some(off)) = (interop_ifd.as_ref(), interop_ifd_offset) {
        write_ifd_at(&mut out, tiff_start, off, interop, 0, endian);
    }
    if let (Some((ifd1, _)), Some(off)) = (ifd1_and_thumb.as_ref(), ifd1_offset) {
        write_ifd_at(&mut out, tiff_start, off, ifd1, 0, endian);
    }

    Ok(out)
}

fn build_apple_makernote(existing_mn: Option<&[u8]>, asset_id: &str) -> Result<Vec<u8>, LivmoError> {
    let mut endian = Endian::Big;
    let mut entries: Vec<IfdEntry> = Vec::new();

    if let Some(mn) = existing_mn
        && mn.starts_with(APPLE_MN_PREFIX)
        && mn.len() >= 16
    {
        let parsed_endian = match &mn[12..14] {
            b"MM" => Some(Endian::Big),
            b"II" => Some(Endian::Little),
            _ => None,
        };
        if let Some(e) = parsed_endian
            && let Ok((parsed, _)) = parse_ifd(mn, 14, e, 0)
        {
            endian = e;
            entries = parsed;
        }
    }

    let mut id_bytes = asset_id.as_bytes().to_vec();
    id_bytes.push(0);
    upsert_entry(
        &mut entries,
        IfdEntry {
            tag: TAG_APPLE_CONTENT_ID,
            typ: TYPE_ASCII,
            count: id_bytes.len() as u32,
            raw_value: id_bytes,
        },
    );

    let mut out = Vec::new();
    out.extend_from_slice(APPLE_MN_PREFIX);
    out.extend_from_slice(&[0x00, 0x01]);
    match endian {
        Endian::Big => out.extend_from_slice(b"MM"),
        Endian::Little => out.extend_from_slice(b"II"),
    }

    let ifd_offset = out.len(); // 14
    let ifd_bytes = ifd_block_size(&entries);
    out.resize(ifd_offset + ifd_bytes, 0);
    write_ifd_at(&mut out, 0, ifd_offset, &entries, 0, endian);
    Ok(out)
}

fn build_minimal_exif_with_makernote(makernote: &[u8]) -> Vec<u8> {
    let endian = Endian::Big;
    let exif_ifd = vec![IfdEntry {
        tag: TAG_MAKER_NOTE,
        typ: TYPE_UNDEFINED,
        count: makernote.len() as u32,
        raw_value: makernote.to_vec(),
    }];

    let ifd0_size = ifd_block_size(&[IfdEntry {
        tag: TAG_EXIF_IFD,
        typ: TYPE_LONG,
        count: 1,
        raw_value: vec![0; 4],
    }]);
    let exif_ifd_offset = 8 + ifd0_size;
    let exif_ifd_size = ifd_block_size(&exif_ifd);

    let ifd0 = vec![IfdEntry {
        tag: TAG_EXIF_IFD,
        typ: TYPE_LONG,
        count: 1,
        raw_value: (exif_ifd_offset as u32).to_be_bytes().to_vec(),
    }];

    let mut out = Vec::new();
    out.extend_from_slice(EXIF_HEADER);
    let tiff_start = out.len();
    out.extend_from_slice(b"MM");
    endian.write_u16(42, &mut out);
    endian.write_u32(8, &mut out);
    out.resize(tiff_start + exif_ifd_offset + exif_ifd_size, 0);

    write_ifd_at(&mut out, tiff_start, 8, &ifd0, 0, endian);
    write_ifd_at(&mut out, tiff_start, exif_ifd_offset, &exif_ifd, 0, endian);
    out
}

fn upsert_entry(entries: &mut Vec<IfdEntry>, entry: IfdEntry) {
    if let Some(existing) = entries.iter_mut().find(|e| e.tag == entry.tag) {
        *existing = entry;
    } else {
        entries.push(entry);
    }
    entries.sort_by_key(|e| e.tag);
}

fn patch_u32_entry(entries: &mut [IfdEntry], tag: u16, val: u32, endian: Endian) {
    if let Some(e) = entries.iter_mut().find(|e| e.tag == tag) {
        e.typ = TYPE_LONG;
        e.count = 1;
        e.raw_value = match endian {
            Endian::Little => val.to_le_bytes().to_vec(),
            Endian::Big => val.to_be_bytes().to_vec(),
        };
    }
}

fn ifd_block_size(entries: &[IfdEntry]) -> usize {
    2 + entries.len() * 12 + 4
}

fn write_ifd_at(
    out: &mut Vec<u8>,
    tiff_start: usize,
    ifd_rel_offset: usize,
    entries: &[IfdEntry],
    next_ifd: u32,
    endian: Endian,
) {
    let mut table = Vec::with_capacity(ifd_block_size(entries));
    endian.write_u16(entries.len() as u16, &mut table);

    for e in entries {
        endian.write_u16(e.tag, &mut table);
        endian.write_u16(e.typ, &mut table);
        endian.write_u32(e.count, &mut table);

        if e.raw_value.len() <= 4 {
            let mut buf = [0u8; 4];
            buf[..e.raw_value.len()].copy_from_slice(&e.raw_value);
            table.extend_from_slice(&buf);
        } else {
            let rel_data_offset = (out.len() - tiff_start) as u32;
            out.extend_from_slice(&e.raw_value);
            if out.len() % 2 == 1 {
                out.push(0);
            }
            endian.write_u32(rel_data_offset, &mut table);
        }
    }

    endian.write_u32(next_ifd, &mut table);
    let abs_start = tiff_start + ifd_rel_offset;
    out[abs_start..abs_start + table.len()].copy_from_slice(&table);
}
