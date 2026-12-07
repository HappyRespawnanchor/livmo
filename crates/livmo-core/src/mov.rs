use crate::error::LivmoError;
use crate::isobmff::{
    BoxSlice, iter_boxes, iter_top_level_boxes_allowing_trailer, make_box, make_full_box,
    patch_moov_chunk_offsets,
};

const KEY_CONTENT_IDENTIFIER: &[u8] = b"com.apple.quicktime.content.identifier";
const KEY_STILL_IMAGE_TIME: &[u8] = b"com.apple.quicktime.still-image-time";

/// 9-byte `mebx` timed metadata sample: size(9) + local_key_id(1) + SInt8(0).
const STILL_IMAGE_SAMPLE_BYTES: [u8; 9] = [0, 0, 0, 9, 0, 0, 0, 1, 0];

/// Metadata inspected from a `.mov` / `.mp4` container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovMetadata {
    pub content_identifier: Option<String>,
    pub has_still_image_time: bool,
    pub still_image_time_us: Option<i64>,
    pub has_lpcm_audio: bool,
    pub duration_us: Option<i64>,
    pub is_quicktime: bool,
}

/// Inspect a QuickTime `.mov` or `.mp4` buffer for Live Photo metadata.
pub fn inspect_mov(data: &[u8]) -> Result<MovMetadata, LivmoError> {
    let top_boxes = iter_top_level_boxes_allowing_trailer(data)?;
    let ftyp = top_boxes
        .iter()
        .find(|b| &b.box_type == b"ftyp")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing ftyp box".into()))?;
    let ftyp_payload = ftyp.payload(data);
    let is_quicktime = ftyp_payload.len() >= 4 && &ftyp_payload[0..4] == b"qt  ";

    let moov = top_boxes
        .iter()
        .find(|b| &b.box_type == b"moov")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing moov box".into()))?;
    let moov_payload = moov.payload(data);
    let moov_children = iter_boxes(moov_payload)?;

    let mvhd_info = moov_children
        .iter()
        .find(|b| &b.box_type == b"mvhd")
        .and_then(|b| parse_mvhd(b.payload(moov_payload)).ok());

    let duration_us = mvhd_info.and_then(|m| {
        if m.timescale == 0 {
            None
        } else {
            Some(
                ((m.duration as u128 * 1_000_000) / m.timescale as u128)
                    .min(i64::MAX as u128) as i64,
            )
        }
    });

    let mut content_identifier = None;
    for meta_box in moov_children.iter().filter(|b| &b.box_type == b"meta") {
        if let Some(id) = parse_meta_content_id(meta_box.payload(moov_payload)) {
            content_identifier = Some(id);
            break;
        }
    }

    let mut has_still_image_time = false;
    let mut still_image_time_us = None;
    let mut video_empty_edit_us = 0i64;
    let mut has_lpcm_audio = false;
    let movie_ts = mvhd_info.map(|m| m.timescale).unwrap_or(600);
    for trak in moov_children.iter().filter(|b| &b.box_type == b"trak") {
        let tp = trak.payload(moov_payload);
        if trak_handler_type(tp).as_ref() == Some(b"vide")
            && let Some(empty_us) = extract_leading_empty_edit_us(tp, movie_ts)
        {
            video_empty_edit_us = empty_us;
        }
        if trak_has_still_image_time(tp) {
            has_still_image_time = true;
            still_image_time_us = extract_still_image_time_us(tp, movie_ts);
        }
        if trak_has_lpcm_audio(tp) {
            has_lpcm_audio = true;
        }
    }
    if video_empty_edit_us > 0
        && let Some(raw_pts) = still_image_time_us
    {
        still_image_time_us = Some(raw_pts.saturating_sub(video_empty_edit_us).max(0));
    }

    Ok(MovMetadata {
        content_identifier,
        has_still_image_time,
        still_image_time_us,
        has_lpcm_audio,
        duration_us,
        is_quicktime,
    })
}

fn write_mdat_header<W: std::io::Write>(writer: &mut W, payload_len: u64) -> std::io::Result<u64> {
    let total_small = payload_len + 8;
    if total_small > u32::MAX as u64 {
        writer.write_all(&1u32.to_be_bytes())?;
        writer.write_all(b"mdat")?;
        writer.write_all(&(payload_len + 16).to_be_bytes())?;
        Ok(16)
    } else {
        writer.write_all(&(total_small as u32).to_be_bytes())?;
        writer.write_all(b"mdat")?;
        Ok(8)
    }
}

/// Losslessly remux an MP4 byte slice into an Apple Live Photo QuickTime `.mov`.
pub fn mp4_to_live_mov(
    mp4_data: &[u8],
    asset_id: &str,
    still_image_time_us: i64,
) -> Result<Vec<u8>, LivmoError> {
    let mut out = Vec::with_capacity(mp4_data.len() + 2048);
    mp4_to_live_mov_writer(mp4_data, asset_id, still_image_time_us, &mut out)?;
    Ok(out)
}

/// Locate the effective `mdat` payload span across one or more top-level `mdat` boxes.
/// Ignores 0-byte placeholder `mdat` boxes (common in QuickTime `.mov`), and if multiple
/// non-empty `mdat` boxes exist, spans from the first payload start to the last payload end
/// so a single uniform `stco`/`co64` delta keeps all chunk offsets exact.
fn locate_mdat_span<'a>(
    top_boxes: &[crate::isobmff::BoxSlice],
    data: &'a [u8],
) -> Result<(usize, &'a [u8]), LivmoError> {
    let mut first_start: Option<usize> = None;
    let mut last_end: usize = 0;
    for b in top_boxes {
        if &b.box_type == b"mdat" {
            let payload_start = b.start + b.header_size;
            let payload_end = b.start + b.size;
            if payload_end > payload_start {
                if first_start.is_none() {
                    first_start = Some(payload_start);
                }
                if payload_end > last_end {
                    last_end = payload_end;
                }
            }
        }
    }
    let Some(start) = first_start else {
        return Err(LivmoError::InvalidIsobmff("missing non-empty mdat box".into()));
    };
    Ok((start, &data[start..last_end]))
}

/// Stream a losslessly remuxed Apple Live Photo QuickTime `.mov` directly into `writer`
/// without allocating intermediate copies of the `mdat` video payload.
pub fn mp4_to_live_mov_writer<W: std::io::Write>(
    mp4_data: &[u8],
    asset_id: &str,
    still_image_time_us: i64,
    writer: &mut W,
) -> Result<u64, LivmoError> {
    let top_boxes = iter_top_level_boxes_allowing_trailer(mp4_data)?;
    if top_boxes.iter().any(|b| &b.box_type == b"moof") {
        return Err(LivmoError::UnsupportedFormat(
            "fragmented MP4 (moof/traf) is not supported for lossless remux; please re-encode to a standard moov/mdat MP4"
                .into(),
        ));
    }
    let moov_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"moov")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing moov box in MP4".into()))?;
    let (old_mdat_payload_start, old_mdat_payload) = locate_mdat_span(&top_boxes, mp4_data)?;

    let ftyp_box = build_quicktime_ftyp();
    let new_mdat_payload_len = (old_mdat_payload.len() + STILL_IMAGE_SAMPLE_BYTES.len()) as u64;
    let new_mdat_header_size = if new_mdat_payload_len + 8 > u32::MAX as u64 {
        16usize
    } else {
        8usize
    };
    let new_mdat_payload_start = ftyp_box.len() + new_mdat_header_size;
    let delta = (new_mdat_payload_start as i64) - (old_mdat_payload_start as i64);
    let still_sample_offset = (new_mdat_payload_start + old_mdat_payload.len()) as u64;

    // Patch existing moov chunk offsets, bump mvhd next_track_ID, and replace moov/meta.
    let moov_payload = moov_box.payload(mp4_data);
    let shifted_moov = patch_moov_chunk_offsets(moov_payload, delta)?;
    let moov_children = iter_boxes(&shifted_moov)?;

    let mvhd_box = moov_children
        .iter()
        .find(|b| &b.box_type == b"mvhd")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing mvhd box".into()))?;
    let mvhd_info = parse_mvhd(mvhd_box.payload(&shifted_moov))?;
    let max_existing_id = moov_children
        .iter()
        .filter(|b| &b.box_type == b"trak")
        .filter_map(|b| parse_tkhd_track_id(b.payload(&shifted_moov)))
        .max()
        .unwrap_or(0);
    let min_unused_id = max_existing_id
        .checked_add(1)
        .ok_or_else(|| LivmoError::InvalidIsobmff("track ID space exhausted".into()))?;
    // Per ISO/IEC 14496-12, next_track_ID == 0xFFFFFFFF means "search existing tracks for an unused ID".
    let new_track_id = if mvhd_info.next_track_id == u32::MAX || mvhd_info.next_track_id == 0 {
        min_unused_id
    } else {
        mvhd_info.next_track_id.max(min_unused_id)
    };
    let bumped_next_id = new_track_id.saturating_add(1);
    let updated_mvhd = bump_mvhd_next_track_id(mvhd_box.payload(&shifted_moov), bumped_next_id)?;

    let mut video_empty_edit_us = 0i64;
    let mut preserved_mdta: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut new_moov_children = Vec::with_capacity(shifted_moov.len() + 1024);
    for child in &moov_children {
        match &child.box_type {
            b"mvhd" => new_moov_children.extend_from_slice(&updated_mvhd),
            b"meta" => {
                // Preserve location / creationdate / camera metadata while replacing content.identifier cleanly.
                preserved_mdta.extend(extract_preserved_mdta_entries(child.payload(&shifted_moov)));
            }
            b"trak" => {
                // Keep only non-empty, valid audio/video tracks (drop Android `mett`/`meta` and 0-sample dummy tracks).
                let trak_payload = child.payload(&shifted_moov);
                if is_playable_av_trak(trak_payload) {
                    if trak_handler_type(trak_payload).as_ref() == Some(b"vide")
                        && let Some(empty_us) = extract_leading_empty_edit_us(trak_payload, mvhd_info.timescale)
                    {
                        video_empty_edit_us = empty_us;
                    }
                    let normalized = normalize_trak_for_container(
                        trak_payload,
                        old_mdat_payload,
                        new_mdat_payload_start as u64,
                        true,
                    )?;
                    new_moov_children.extend_from_slice(&normalized);
                }
            }
            _ => new_moov_children.extend_from_slice(child.raw(&shifted_moov)),
        }
    }

    // Add QuickTime moov/meta (plain container box) with content.identifier + preserved location/creationdate.
    new_moov_children.extend_from_slice(&build_quicktime_moov_meta(asset_id, &preserved_mdta));

    // Synthesize still-image-time timed metadata track, aligned with any leading video empty edit.
    let aligned_still_us = still_image_time_us.max(0).saturating_add(video_empty_edit_us);
    let still_trak = build_still_image_time_trak(
        new_track_id,
        mvhd_info.timescale,
        mvhd_info.duration,
        aligned_still_us as u64,
        still_sample_offset,
    );
    new_moov_children.extend_from_slice(&still_trak);

    let new_moov_box = make_box(*b"moov", &new_moov_children);

    writer.write_all(&ftyp_box)?;
    let mdat_hdr_len = write_mdat_header(writer, new_mdat_payload_len)?;
    writer.write_all(old_mdat_payload)?;
    writer.write_all(&STILL_IMAGE_SAMPLE_BYTES)?;
    writer.write_all(&new_moov_box)?;
    Ok(ftyp_box.len() as u64 + mdat_hdr_len + new_mdat_payload_len + new_moov_box.len() as u64)
}

/// Losslessly remux a QuickTime `.mov` (or vendor `.mp4`) into a clean MP4 suitable for Google Motion Photo.
pub fn mov_to_motion_mp4(mov_data: &[u8]) -> Result<Vec<u8>, LivmoError> {
    let mut out = Vec::with_capacity(mov_data.len() + 256);
    remux_to_clean_mp4_writer(mov_data, None, &mut out)?;
    Ok(out)
}

/// Stream a losslessly remuxed clean MP4 directly into `writer` without copying `mdat`.
pub fn mov_to_motion_mp4_writer<W: std::io::Write>(
    mov_data: &[u8],
    writer: &mut W,
) -> Result<u64, LivmoError> {
    remux_to_clean_mp4_writer(mov_data, None, writer)
}

/// Losslessly remux a QuickTime `.mov` or `.mp4` into a clean MP4 with OpenHarmony `com.openharmony.covertime` metadata.
pub fn mov_to_huawei_mp4(mov_data: &[u8], pts_us: i64) -> Result<Vec<u8>, LivmoError> {
    let cover_ms_f32 = (pts_us.max(0) as f32) / 1000.0;
    let mut data_payload = Vec::with_capacity(12);
    data_payload.extend_from_slice(&23u32.to_be_bytes()); // type = Float32BE
    data_payload.extend_from_slice(&0u32.to_be_bytes()); // locale = 0
    data_payload.extend_from_slice(&cover_ms_f32.to_be_bytes());
    let data_box = make_box(*b"data", &data_payload);
    let covertime_entry = (b"com.openharmony.covertime".to_vec(), data_box);

    let mut out = Vec::with_capacity(mov_data.len() + 256);
    remux_to_clean_mp4_writer(mov_data, Some(covertime_entry), &mut out)?;
    Ok(out)
}

fn remux_to_clean_mp4_writer<W: std::io::Write>(
    mov_data: &[u8],
    extra_mdta_entry: Option<(Vec<u8>, Vec<u8>)>,
    writer: &mut W,
) -> Result<u64, LivmoError> {
    let top_boxes = iter_top_level_boxes_allowing_trailer(mov_data)?;
    if top_boxes.iter().any(|b| &b.box_type == b"moof") {
        return Err(LivmoError::UnsupportedFormat(
            "fragmented MP4 (moof/traf) is not supported for lossless remux; please re-encode to a standard moov/mdat MP4"
                .into(),
        ));
    }
    let moov_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"moov")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing moov box in MOV".into()))?;
    let (old_mdat_payload_start, mdat_payload) = locate_mdat_span(&top_boxes, mov_data)?;

    let ftyp_box = build_mp4_ftyp();
    let mdat_payload_len = mdat_payload.len() as u64;
    let new_mdat_header_size = if mdat_payload_len + 8 > u32::MAX as u64 {
        16usize
    } else {
        8usize
    };
    let new_mdat_payload_start = ftyp_box.len() + new_mdat_header_size;
    let delta = (new_mdat_payload_start as i64) - (old_mdat_payload_start as i64);

    let moov_payload = moov_box.payload(mov_data);
    let shifted_moov = patch_moov_chunk_offsets(moov_payload, delta)?;
    let moov_children = iter_boxes(&shifted_moov)?;

    let mut preserved_mdta: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    if let Some(entry) = extra_mdta_entry {
        preserved_mdta.push(entry);
    }
    let mut filtered_moov_payload = Vec::with_capacity(shifted_moov.len() + 128);
    for child in &moov_children {
        match &child.box_type {
            b"meta" => {
                for (k, v) in extract_preserved_mdta_entries(child.payload(&shifted_moov)) {
                    if !preserved_mdta.iter().any(|(ek, _)| ek == &k) {
                        preserved_mdta.push((k, v));
                    }
                }
            }
            b"trak" => {
                let trak_payload = child.payload(&shifted_moov);
                if is_playable_av_trak(trak_payload) {
                    let normalized = normalize_trak_for_container(
                        trak_payload,
                        mdat_payload,
                        new_mdat_payload_start as u64,
                        false,
                    )?;
                    filtered_moov_payload.extend_from_slice(&normalized);
                }
            }
            _ => filtered_moov_payload.extend_from_slice(child.raw(&shifted_moov)),
        }
    }
    if !preserved_mdta.is_empty() {
        filtered_moov_payload.extend_from_slice(&build_iso_moov_meta(&preserved_mdta));
    }

    let new_moov_box = make_box(*b"moov", &filtered_moov_payload);

    writer.write_all(&ftyp_box)?;
    let mdat_hdr_len = write_mdat_header(writer, mdat_payload_len)?;
    writer.write_all(mdat_payload)?;
    writer.write_all(&new_moov_box)?;
    Ok(ftyp_box.len() as u64 + mdat_hdr_len + mdat_payload_len + new_moov_box.len() as u64)
}

#[derive(Debug, Clone, Copy)]
struct MvhdInfo {
    timescale: u32,
    duration: u64,
    next_track_id: u32,
}

fn parse_mvhd(payload: &[u8]) -> Result<MvhdInfo, LivmoError> {
    if payload.len() < 4 {
        return Err(LivmoError::InvalidIsobmff("truncated mvhd".into()));
    }
    let version = payload[0];
    if version == 0 {
        if payload.len() < 100 {
            return Err(LivmoError::InvalidIsobmff("truncated mvhd v0".into()));
        }
        let timescale = u32::from_be_bytes(payload[12..16].try_into().unwrap());
        let duration = u32::from_be_bytes(payload[16..20].try_into().unwrap()) as u64;
        let next_track_id = u32::from_be_bytes(payload[96..100].try_into().unwrap());
        Ok(MvhdInfo {
            timescale,
            duration,
            next_track_id,
        })
    } else {
        if payload.len() < 112 {
            return Err(LivmoError::InvalidIsobmff("truncated mvhd v1".into()));
        }
        let timescale = u32::from_be_bytes(payload[20..24].try_into().unwrap());
        let duration = u64::from_be_bytes(payload[24..32].try_into().unwrap());
        let next_track_id = u32::from_be_bytes(payload[108..112].try_into().unwrap());
        Ok(MvhdInfo {
            timescale,
            duration,
            next_track_id,
        })
    }
}

fn bump_mvhd_next_track_id(payload: &[u8], next_id: u32) -> Result<Vec<u8>, LivmoError> {
    let mut updated = payload.to_vec();
    let version = *updated
        .first()
        .ok_or_else(|| LivmoError::InvalidIsobmff("empty mvhd".into()))?;
    if version == 0 {
        if updated.len() < 100 {
            return Err(LivmoError::InvalidIsobmff("truncated mvhd v0".into()));
        }
        updated[96..100].copy_from_slice(&next_id.to_be_bytes());
    } else {
        if updated.len() < 112 {
            return Err(LivmoError::InvalidIsobmff("truncated mvhd v1".into()));
        }
        updated[108..112].copy_from_slice(&next_id.to_be_bytes());
    }
    Ok(make_box(*b"mvhd", &updated))
}

fn parse_meta_content_id(meta_payload: &[u8]) -> Option<String> {
    // Support both QuickTime plain `meta` container and ISO FullBox `meta` (4-byte version/flags).
    let children = iter_boxes(meta_payload)
        .ok()
        .filter(|b| b.iter().any(|x| &x.box_type == b"hdlr" || &x.box_type == b"keys"))
        .or_else(|| {
            meta_payload
                .get(4..)
                .and_then(|rest| iter_boxes(rest).ok())
        })?;

    let container_slice = if iter_boxes(meta_payload)
        .ok()
        .is_some_and(|b| b.iter().any(|x| &x.box_type == b"hdlr" || &x.box_type == b"keys"))
    {
        meta_payload
    } else {
        meta_payload.get(4..)?
    };

    let keys_box = children.iter().find(|b| &b.box_type == b"keys")?;
    let ilst_box = children.iter().find(|b| &b.box_type == b"ilst")?;

    let keys_payload = keys_box.payload(container_slice);
    if keys_payload.len() < 8 {
        return None;
    }
    let entry_count = u32::from_be_bytes(keys_payload[4..8].try_into().ok()?) as usize;
    let mut cursor: usize = 8;
    let mut target_index_1based: Option<u32> = None;

    for idx in 1..=entry_count {
        let Some(hdr_end) = cursor.checked_add(8) else {
            break;
        };
        if hdr_end > keys_payload.len() {
            break;
        }
        let key_size =
            u32::from_be_bytes(keys_payload[cursor..cursor + 4].try_into().ok()?) as usize;
        let Some(entry_end) = cursor.checked_add(key_size) else {
            break;
        };
        if key_size < 8 || entry_end > keys_payload.len() {
            break;
        }
        let key_ns = &keys_payload[cursor + 4..cursor + 8];
        let key_val = &keys_payload[cursor + 8..entry_end];
        if key_ns == b"mdta" && key_val == KEY_CONTENT_IDENTIFIER {
            target_index_1based = Some(idx as u32);
            break;
        }
        cursor = entry_end;
    }

    let target_idx = target_index_1based?;
    let ilst_payload = ilst_box.payload(container_slice);
    let items = iter_boxes(ilst_payload).ok()?;
    for item in items {
        if u32::from_be_bytes(item.box_type) == target_idx {
            let item_payload = item.payload(ilst_payload);
            let sub = iter_boxes(item_payload).ok()?;
            for data_box in sub {
                if &data_box.box_type == b"data" {
                    let dp = data_box.payload(item_payload);
                    if dp.len() > 8 {
                        let s = std::str::from_utf8(&dp[8..])
                            .ok()?
                            .trim_end_matches('\0')
                            .trim();
                        if !s.is_empty() {
                            return Some(s.to_string());
                        }
                    }
                }
            }
        }
    }

    None
}

fn trak_has_still_image_time(trak_payload: &[u8]) -> bool {
    if !is_metadata_trak(trak_payload) {
        return false;
    }
    trak_payload
        .windows(KEY_STILL_IMAGE_TIME.len())
        .any(|w| w == KEY_STILL_IMAGE_TIME)
}

fn extract_leading_empty_edit_us(trak_payload: &[u8], movie_timescale: u32) -> Option<i64> {
    let trak_children = iter_boxes(trak_payload).ok()?;
    let edts = trak_children.iter().find(|b| &b.box_type == b"edts")?;
    let ep = edts.payload(trak_payload);
    let edts_children = iter_boxes(ep).ok()?;
    let elst = edts_children.iter().find(|b| &b.box_type == b"elst")?;
    let elst_p = elst.payload(ep);
    if elst_p.len() < 8 || movie_timescale == 0 {
        return None;
    }
    let version = elst_p[0];
    let count = u32::from_be_bytes(elst_p[4..8].try_into().ok()?) as usize;
    let mut leading_empty_ticks = 0u64;
    let mut found_active = false;
    let mut pos = 8;
    for _ in 0..count {
        if version == 0 {
            if pos + 12 > elst_p.len() {
                break;
            }
            let seg_dur = u32::from_be_bytes(elst_p[pos..pos + 4].try_into().ok()?) as u64;
            let media_time = i32::from_be_bytes(elst_p[pos + 4..pos + 8].try_into().ok()?);
            pos += 12;
            if media_time == -1 {
                leading_empty_ticks = leading_empty_ticks.saturating_add(seg_dur);
            } else {
                found_active = true;
                break;
            }
        } else {
            if pos + 20 > elst_p.len() {
                break;
            }
            let seg_dur = u64::from_be_bytes(elst_p[pos..pos + 8].try_into().ok()?);
            let media_time = i64::from_be_bytes(elst_p[pos + 8..pos + 16].try_into().ok()?);
            pos += 20;
            if media_time == -1 {
                leading_empty_ticks = leading_empty_ticks.saturating_add(seg_dur);
            } else {
                found_active = true;
                break;
            }
        }
    }
    if found_active && leading_empty_ticks > 0 {
        let us = (leading_empty_ticks as u128 * 1_000_000) / movie_timescale as u128;
        Some(us.min(i64::MAX as u128) as i64)
    } else {
        None
    }
}

fn extract_still_image_time_us(trak_payload: &[u8], movie_timescale: u32) -> Option<i64> {
    if let Some(empty_us) = extract_leading_empty_edit_us(trak_payload, movie_timescale) {
        return Some(empty_us);
    }
    let trak_children = iter_boxes(trak_payload).ok()?;

    // 2. Fallback for Apple native Live Photo MOVs where `stts` has a leading filler sample
    //    (empty `stsz` sample 0) before the still-image-time sample.
    let mdia = trak_children.iter().find(|b| &b.box_type == b"mdia")?;
    let mdp = mdia.payload(trak_payload);
    let mdia_children = iter_boxes(mdp).ok()?;
    let mdhd = mdia_children.iter().find(|b| &b.box_type == b"mdhd")?;
    let mdhd_p = mdhd.payload(mdp);
    let track_ts = if mdhd_p.first() == Some(&0) && mdhd_p.len() >= 16 {
        u32::from_be_bytes(mdhd_p[12..16].try_into().ok()?)
    } else if mdhd_p.first() == Some(&1) && mdhd_p.len() >= 24 {
        u32::from_be_bytes(mdhd_p[20..24].try_into().ok()?)
    } else {
        return None;
    };
    if track_ts == 0 {
        return None;
    }

    let minf = mdia_children.iter().find(|b| &b.box_type == b"minf")?;
    let minfp = minf.payload(mdp);
    let minf_children = iter_boxes(minfp).ok()?;
    let stbl = minf_children.iter().find(|b| &b.box_type == b"stbl")?;
    let stblp = stbl.payload(minfp);
    let stbl_children = iter_boxes(stblp).ok()?;
    let stts = stbl_children.iter().find(|b| &b.box_type == b"stts")?;
    let stts_p = stts.payload(stblp);
    if stts_p.len() >= 24 {
        let entry_count = u32::from_be_bytes(stts_p[4..8].try_into().ok()?);
        if entry_count >= 2 {
            let first_count = u32::from_be_bytes(stts_p[8..12].try_into().ok()?) as u64;
            let first_delta = u32::from_be_bytes(stts_p[12..16].try_into().ok()?) as u64;
            let ticks = first_count.saturating_mul(first_delta);
            let us = (ticks as u128 * 1_000_000) / track_ts as u128;
            return Some(us.min(i64::MAX as u128) as i64);
        }
    }

    Some(0)
}

fn trak_handler_type(trak_payload: &[u8]) -> Option<[u8; 4]> {
    let trak_children = iter_boxes(trak_payload).ok()?;
    let mdia = trak_children.iter().find(|b| &b.box_type == b"mdia")?;
    let mdia_payload = mdia.payload(trak_payload);
    let mdia_children = iter_boxes(mdia_payload).ok()?;
    let hdlr = mdia_children.iter().find(|b| &b.box_type == b"hdlr")?;
    let hp = hdlr.payload(mdia_payload);
    if hp.len() >= 12 {
        hp[8..12].try_into().ok()
    } else {
        None
    }
}

/// Check whether an MP4/MOV buffer contains an audio track with a codec unsupported by Apple Live Photos
/// (i.e. neither AAC `mp4a` nor PCM `lpcm`/`sowt`/`twos`/`in24`/`in32`).
pub fn has_non_live_photo_audio(data: &[u8]) -> bool {
    let Ok(top_boxes) = iter_top_level_boxes_allowing_trailer(data) else {
        return false;
    };
    let Some(moov) = top_boxes.iter().find(|b| &b.box_type == b"moov") else {
        return false;
    };
    let mp = moov.payload(data);
    let Ok(children) = iter_boxes(mp) else {
        return false;
    };
    for child in children.iter().filter(|b| &b.box_type == b"trak") {
        let tp = child.payload(mp);
        if !is_playable_av_trak(tp) || trak_handler_type(tp).as_ref() != Some(b"soun") {
            continue;
        }
        if let Some(fourcc) = trak_sample_entry_fourcc(tp) {
            let ok = matches!(
                &fourcc,
                b"mp4a" | b"lpcm" | b"sowt" | b"twos" | b"in24" | b"in32" | b"fl32" | b"fl64"
            );
            if !ok {
                return true;
            }
        }
    }
    false
}

/// Return a remuxed MP4 buffer keeping only valid video tracks (dropping incompatible audio tracks).
pub fn strip_audio_tracks(data: &[u8]) -> Result<Vec<u8>, LivmoError> {
    let top_boxes = iter_top_level_boxes_allowing_trailer(data)?;
    if top_boxes.iter().any(|b| &b.box_type == b"moof") {
        return Err(LivmoError::UnsupportedFormat(
            "fragmented MP4 (moof/traf) is not supported for lossless remuxing".into(),
        ));
    }
    let moov_box = top_boxes
        .iter()
        .find(|b| &b.box_type == b"moov")
        .ok_or_else(|| LivmoError::InvalidIsobmff("missing moov box".into()))?;
    let (old_mdat_payload_start, mdat_payload) = locate_mdat_span(&top_boxes, data)?;

    let ftyp_box = build_mp4_ftyp();
    let new_mdat_box = make_box(*b"mdat", mdat_payload);
    let new_mdat_header_size = if mdat_payload.len() + 8 > u32::MAX as usize { 16 } else { 8 };
    let new_mdat_payload_start = ftyp_box.len() + new_mdat_header_size;
    let delta = (new_mdat_payload_start as i64) - (old_mdat_payload_start as i64);

    let shifted_moov = patch_moov_chunk_offsets(moov_box.payload(data), delta)?;
    let moov_children = iter_boxes(&shifted_moov)?;
    let mut preserved_mdta: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut new_moov_payload = Vec::with_capacity(shifted_moov.len());
    for child in &moov_children {
        match &child.box_type {
            b"meta" => {
                preserved_mdta.extend(extract_preserved_mdta_entries(child.payload(&shifted_moov)));
            }
            b"trak" => {
                let tp = child.payload(&shifted_moov);
                if is_playable_av_trak(tp) && trak_handler_type(tp).as_ref() == Some(b"vide") {
                    new_moov_payload.extend_from_slice(child.raw(&shifted_moov));
                }
            }
            _ => new_moov_payload.extend_from_slice(child.raw(&shifted_moov)),
        }
    }
    if !preserved_mdta.is_empty() {
        new_moov_payload.extend_from_slice(&build_iso_moov_meta(&preserved_mdta));
    }
    let new_moov_box = make_box(*b"moov", &new_moov_payload);
    let mut out = Vec::with_capacity(ftyp_box.len() + new_mdat_box.len() + new_moov_box.len());
    out.extend_from_slice(&ftyp_box);
    out.extend_from_slice(&new_mdat_box);
    out.extend_from_slice(&new_moov_box);
    Ok(out)
}

fn is_playable_av_trak(trak_payload: &[u8]) -> bool {
    if !matches!(
        trak_handler_type(trak_payload).as_ref(),
        Some(b"vide") | Some(b"soun")
    ) {
        return false;
    }
    // Reject malformed / 0-sample dummy tracks (such as Xiaomi muted `soun` tracks with an empty `stbl`).
    let Ok(trak_children) = iter_boxes(trak_payload) else {
        return false;
    };
    let Some(mdia) = trak_children.iter().find(|b| &b.box_type == b"mdia") else {
        return false;
    };
    let mdia_p = mdia.payload(trak_payload);
    let Ok(mdia_children) = iter_boxes(mdia_p) else {
        return false;
    };
    let Some(minf) = mdia_children.iter().find(|b| &b.box_type == b"minf") else {
        return false;
    };
    let minf_p = minf.payload(mdia_p);
    let Ok(minf_children) = iter_boxes(minf_p) else {
        return false;
    };
    let Some(stbl) = minf_children.iter().find(|b| &b.box_type == b"stbl") else {
        return false;
    };
    let stbl_p = stbl.payload(minf_p);
    let Ok(stbl_children) = iter_boxes(stbl_p) else {
        return false;
    };

    let has_valid_stsd = stbl_children
        .iter()
        .find(|b| &b.box_type == b"stsd")
        .is_some_and(|stsd| {
            let sp = stsd.payload(stbl_p);
            sp.len() >= 16 && u32::from_be_bytes(sp[4..8].try_into().unwrap_or([0; 4])) >= 1
        });
    let has_samples = stbl_children
        .iter()
        .find(|b| &b.box_type == b"stsz")
        .is_some_and(|stsz| {
            let zp = stsz.payload(stbl_p);
            zp.len() >= 12 && u32::from_be_bytes(zp[8..12].try_into().unwrap_or([0; 4])) > 0
        });
    let has_chunks = stbl_children.iter().any(|b| {
        (&b.box_type == b"stco" || &b.box_type == b"co64") && {
            let cp = b.payload(stbl_p);
            cp.len() >= 8 && u32::from_be_bytes(cp[4..8].try_into().unwrap_or([0; 4])) > 0
        }
    });

    has_valid_stsd && has_samples && has_chunks
}

fn trak_sample_entry_fourcc(trak_payload: &[u8]) -> Option<[u8; 4]> {
    let trak_children = iter_boxes(trak_payload).ok()?;
    let mdia = trak_children.iter().find(|b| &b.box_type == b"mdia")?;
    let mdia_p = mdia.payload(trak_payload);
    let mdia_children = iter_boxes(mdia_p).ok()?;
    let minf = mdia_children.iter().find(|b| &b.box_type == b"minf")?;
    let minf_p = minf.payload(mdia_p);
    let minf_children = iter_boxes(minf_p).ok()?;
    let stbl = minf_children.iter().find(|b| &b.box_type == b"stbl")?;
    let stbl_p = stbl.payload(minf_p);
    let stbl_children = iter_boxes(stbl_p).ok()?;
    let stsd = stbl_children.iter().find(|b| &b.box_type == b"stsd")?;
    let sp = stsd.payload(stbl_p);
    if sp.len() < 16 {
        return None;
    }
    sp[12..16].try_into().ok()
}

fn trak_has_lpcm_audio(trak_payload: &[u8]) -> bool {
    if trak_handler_type(trak_payload).as_ref() != Some(b"soun") {
        return false;
    }
    let Some(fourcc) = trak_sample_entry_fourcc(trak_payload) else {
        return false;
    };
    matches!(
        &fourcc,
        b"lpcm" | b"sowt" | b"twos" | b"in24" | b"in32" | b"fl32" | b"fl64"
    )
}

fn normalize_trak_for_container(
    trak_payload: &[u8],
    mdat_payload: &[u8],
    mdat_payload_file_offset: u64,
    target_quicktime: bool,
) -> Result<Vec<u8>, LivmoError> {
    let trak_children = iter_boxes(trak_payload)?;
    let mut out_trak = Vec::with_capacity(trak_payload.len() + 128);

    for child in trak_children {
        if &child.box_type == b"mdia" {
            let mdia_p = child.payload(trak_payload);
            let mdia_children = iter_boxes(mdia_p)?;
            let mut out_mdia = Vec::with_capacity(mdia_p.len() + 128);
            for mchild in mdia_children {
                match &mchild.box_type {
                    b"hdlr" => {
                        let hp = mchild.payload(mdia_p);
                        if hp.len() >= 12
                            && matches!(&hp[8..12], b"vide" | b"soun")
                        {
                            let mut patched = hp.to_vec();
                            if target_quicktime && &patched[4..8] == b"\0\0\0\0" {
                                patched[4..8].copy_from_slice(b"mhlr");
                            } else if !target_quicktime && &patched[4..8] == b"mhlr" {
                                patched[4..8].copy_from_slice(b"\0\0\0\0");
                            }
                            out_mdia.extend_from_slice(&make_box(*b"hdlr", &patched));
                        } else {
                            out_mdia.extend_from_slice(mchild.raw(mdia_p));
                        }
                    }
                    b"minf" => {
                        let minf_p = mchild.payload(mdia_p);
                        let minf_children = iter_boxes(minf_p)?;
                        let mut out_minf = Vec::with_capacity(minf_p.len() + 128);
                        for fchild in minf_children {
                            match &fchild.box_type {
                                // Drop QuickTime-only `dhlr` inside `minf` when remuxing to ISO MP4.
                                b"hdlr" if !target_quicktime => {}
                                b"stbl" => {
                                    let stbl_p = fchild.payload(minf_p);
                                    let patched_stbl = normalize_stbl(
                                        stbl_p,
                                        mdat_payload,
                                        mdat_payload_file_offset,
                                        target_quicktime,
                                    )?;
                                    out_minf.extend_from_slice(&make_box(*b"stbl", &patched_stbl));
                                }
                                _ => out_minf.extend_from_slice(fchild.raw(minf_p)),
                            }
                        }
                        out_mdia.extend_from_slice(&make_box(*b"minf", &out_minf));
                    }
                    _ => out_mdia.extend_from_slice(mchild.raw(mdia_p)),
                }
            }
            out_trak.extend_from_slice(&make_box(*b"mdia", &out_mdia));
        } else {
            out_trak.extend_from_slice(child.raw(trak_payload));
        }
    }

    Ok(make_box(*b"trak", &out_trak))
}

fn normalize_stbl(
    stbl_payload: &[u8],
    mdat_payload: &[u8],
    mdat_payload_file_offset: u64,
    target_quicktime: bool,
) -> Result<Vec<u8>, LivmoError> {
    let stbl_children = iter_boxes(stbl_payload)?;
    let first_sample = locate_first_sample_slice(&stbl_children, stbl_payload, mdat_payload, mdat_payload_file_offset);
    let audio_samples_per_pkt = locate_first_stts_delta(&stbl_children, stbl_payload).unwrap_or(1024);

    let mut out = Vec::with_capacity(stbl_payload.len() + 128);
    for child in stbl_children {
        if &child.box_type == b"stsd" {
            let sp = child.payload(stbl_payload);
            if sp.len() >= 8
                && let Ok(entries) = iter_boxes(&sp[8..])
            {
                let mut new_stsd = Vec::with_capacity(sp.len() + 128);
                new_stsd.extend_from_slice(&sp[..8]);
                for entry in entries {
                    let ep = entry.payload(&sp[8..]);
                    match &entry.box_type {
                        b"hev1" | b"hvc1" => {
                            let fixed = normalize_hevc_sample_entry(ep, first_sample);
                            new_stsd.extend_from_slice(&make_box(*b"hvc1", &fixed));
                        }
                        b"avc3" => {
                            let fixed = normalize_avc_sample_entry(ep, first_sample);
                            new_stsd.extend_from_slice(&make_box(*b"avc1", &fixed));
                        }
                        b"mp4a" => {
                            let fixed = if target_quicktime {
                                upgrade_mp4a_iso_to_qt(ep, audio_samples_per_pkt)
                            } else {
                                downgrade_mp4a_qt_to_iso(ep)
                            };
                            new_stsd.extend_from_slice(&make_box(*b"mp4a", &fixed));
                        }
                        _ => new_stsd.extend_from_slice(entry.raw(&sp[8..])),
                    }
                }
                out.extend_from_slice(&make_box(*b"stsd", &new_stsd));
                continue;
            }
        }
        out.extend_from_slice(child.raw(stbl_payload));
    }
    Ok(out)
}

fn parse_tkhd_track_id(trak_payload: &[u8]) -> Option<u32> {
    let boxes = iter_boxes(trak_payload).ok()?;
    let tkhd = boxes.iter().find(|b| &b.box_type == b"tkhd")?;
    let p = tkhd.payload(trak_payload);
    let version = *p.first()?;
    if version == 0 && p.len() >= 16 {
        Some(u32::from_be_bytes(p[12..16].try_into().ok()?))
    } else if version == 1 && p.len() >= 24 {
        Some(u32::from_be_bytes(p[20..24].try_into().ok()?))
    } else {
        None
    }
}

fn locate_first_sample_slice<'a>(
    stbl_children: &[BoxSlice],
    stbl_payload: &[u8],
    mdat_payload: &'a [u8],
    mdat_payload_file_offset: u64,
) -> Option<&'a [u8]> {
    let first_offset = stbl_children
        .iter()
        .find_map(|b| {
            let p = b.payload(stbl_payload);
            if &b.box_type == b"stco" && p.len() >= 12 {
                Some(u32::from_be_bytes(p[8..12].try_into().ok()?) as u64)
            } else if &b.box_type == b"co64" && p.len() >= 16 {
                Some(u64::from_be_bytes(p[8..16].try_into().ok()?))
            } else {
                None
            }
        })?;
    let first_size = stbl_children
        .iter()
        .find(|b| &b.box_type == b"stsz")
        .and_then(|stsz| {
            let p = stsz.payload(stbl_payload);
            if p.len() < 12 {
                return None;
            }
            let uniform = u32::from_be_bytes(p[4..8].try_into().ok()?) as usize;
            if uniform > 0 {
                Some(uniform)
            } else if p.len() >= 16 {
                Some(u32::from_be_bytes(p[12..16].try_into().ok()?) as usize)
            } else {
                None
            }
        })?;
    let rel = usize::try_from(first_offset.checked_sub(mdat_payload_file_offset)?).ok()?;
    let end = rel.checked_add(first_size)?;
    mdat_payload.get(rel..end)
}

fn locate_first_stts_delta(stbl_children: &[BoxSlice], stbl_payload: &[u8]) -> Option<u32> {
    let stts = stbl_children.iter().find(|b| &b.box_type == b"stts")?;
    let p = stts.payload(stbl_payload);
    if p.len() >= 16 && u32::from_be_bytes(p[4..8].try_into().ok()?) >= 1 {
        let delta = u32::from_be_bytes(p[12..16].try_into().ok()?);
        if matches!(delta, 480 | 512 | 960 | 1024 | 2048 | 4096) {
            return Some(delta);
        }
    }
    None
}

/// Convert `hev1` / `hvc1` SampleEntry payload so `hvcC` carries out-of-band VPS/SPS/PPS with
/// `array_completeness = 1`, satisfying Apple AVFoundation & PhotoKit (`hvc1` requirement).
fn normalize_hevc_sample_entry(entry_payload: &[u8], first_sample: Option<&[u8]>) -> Vec<u8> {
    const VISUAL_HEADER_LEN: usize = 78;
    if entry_payload.len() < VISUAL_HEADER_LEN + 8 {
        return entry_payload.to_vec();
    }
    let ext = &entry_payload[VISUAL_HEADER_LEN..];
    let Ok(children) = iter_boxes(ext) else {
        return entry_payload.to_vec();
    };
    let mut out = Vec::with_capacity(entry_payload.len() + 128);
    out.extend_from_slice(&entry_payload[..VISUAL_HEADER_LEN]);
    for child in children {
        if &child.box_type == b"hvcC" {
            let fixed = ensure_hvcc_completeness(child.payload(ext), first_sample);
            out.extend_from_slice(&make_box(*b"hvcC", &fixed));
        } else {
            out.extend_from_slice(child.raw(ext));
        }
    }
    out
}

fn ensure_hvcc_completeness(hvcc: &[u8], first_sample: Option<&[u8]>) -> Vec<u8> {
    if hvcc.len() < 23 {
        return hvcc.to_vec();
    }
    let length_size = ((hvcc[21] & 0x03) + 1) as usize;
    let num_arrays = hvcc[22] as usize;

    if num_arrays > 0 {
        let mut out = hvcc.to_vec();
        let mut pos = 23usize;
        let mut valid = true;
        for _ in 0..num_arrays {
            if pos + 3 > out.len() {
                valid = false;
                break;
            }
            let nal_type = out[pos] & 0x3F;
            if matches!(nal_type, 32..=34) {
                out[pos] |= 0x80; // array_completeness = 1
            }
            let nalu_count = u16::from_be_bytes([out[pos + 1], out[pos + 2]]) as usize;
            pos += 3;
            for _ in 0..nalu_count {
                if pos + 2 > out.len() {
                    valid = false;
                    break;
                }
                let nlen = u16::from_be_bytes([out[pos], out[pos + 1]]) as usize;
                pos += 2 + nlen;
                if pos > out.len() {
                    valid = false;
                    break;
                }
            }
            if !valid {
                break;
            }
        }
        if valid {
            return out;
        }
        return hvcc.to_vec();
    }

    // `numOfArrays == 0`: extract in-band VPS (32), SPS (33), PPS (34) from the first sync sample in `mdat`.
    let Some(sample) = first_sample else {
        return hvcc.to_vec();
    };
    let mut vps_list: Vec<&[u8]> = Vec::new();
    let mut sps_list: Vec<&[u8]> = Vec::new();
    let mut pps_list: Vec<&[u8]> = Vec::new();

    for nal in iter_length_prefixed_nalus(sample, length_size) {
        if nal.len() < 2 {
            continue;
        }
        let nal_type = (nal[0] >> 1) & 0x3F;
        match nal_type {
            32 if !vps_list.contains(&nal) => vps_list.push(nal),
            33 if !sps_list.contains(&nal) => sps_list.push(nal),
            34 if !pps_list.contains(&nal) => pps_list.push(nal),
            _ => {}
        }
    }

    let groups: [(u8, &[&[u8]]); 3] = [(32, &vps_list), (33, &sps_list), (34, &pps_list)];
    let active_groups: Vec<(u8, &[&[u8]])> =
        groups.into_iter().filter(|(_, g)| !g.is_empty()).collect();
    if active_groups.is_empty() {
        return hvcc.to_vec();
    }

    let mut out = hvcc[..22].to_vec();
    out.push(active_groups.len() as u8);
    for (nal_type, list) in active_groups {
        out.push(0x80 | nal_type);
        out.extend_from_slice(&(list.len() as u16).to_be_bytes());
        for nal in list {
            if let Ok(nlen) = u16::try_from(nal.len()) {
                out.extend_from_slice(&nlen.to_be_bytes());
                out.extend_from_slice(nal);
            }
        }
    }
    out
}

fn normalize_avc_sample_entry(entry_payload: &[u8], first_sample: Option<&[u8]>) -> Vec<u8> {
    const VISUAL_HEADER_LEN: usize = 78;
    if entry_payload.len() < VISUAL_HEADER_LEN + 8 {
        return entry_payload.to_vec();
    }
    let ext = &entry_payload[VISUAL_HEADER_LEN..];
    let Ok(children) = iter_boxes(ext) else {
        return entry_payload.to_vec();
    };
    let mut out = Vec::with_capacity(entry_payload.len() + 64);
    out.extend_from_slice(&entry_payload[..VISUAL_HEADER_LEN]);
    for child in children {
        if &child.box_type == b"avcC" {
            let avcc = child.payload(ext);
            if avcc.len() >= 7 && (avcc[5] & 0x1F) == 0
                && let Some(sample) = first_sample
            {
                let length_size = ((avcc[4] & 0x03) + 1) as usize;
                let mut sps: Vec<&[u8]> = Vec::new();
                let mut pps: Vec<&[u8]> = Vec::new();
                for nal in iter_length_prefixed_nalus(sample, length_size) {
                    if nal.is_empty() {
                        continue;
                    }
                    match nal[0] & 0x1F {
                        7 if !sps.contains(&nal) => sps.push(nal),
                        8 if !pps.contains(&nal) => pps.push(nal),
                        _ => {}
                    }
                }
                if let Some(first_sps) = sps.first()
                    && first_sps.len() >= 4
                {
                    let mut rebuilt = vec![1, first_sps[1], first_sps[2], first_sps[3], avcc[4]];
                    let sps_cnt = sps.len().min(31) as u8;
                    rebuilt.push(0xE0 | sps_cnt);
                    for s in sps.iter().take(31) {
                        if let Ok(l) = u16::try_from(s.len()) {
                            rebuilt.extend_from_slice(&l.to_be_bytes());
                            rebuilt.extend_from_slice(s);
                        }
                    }
                    let pps_cnt = pps.len().min(255) as u8;
                    rebuilt.push(pps_cnt);
                    for p in pps.iter().take(255) {
                        if let Ok(l) = u16::try_from(p.len()) {
                            rebuilt.extend_from_slice(&l.to_be_bytes());
                            rebuilt.extend_from_slice(p);
                        }
                    }
                    out.extend_from_slice(&make_box(*b"avcC", &rebuilt));
                    continue;
                }
            }
            out.extend_from_slice(child.raw(ext));
        } else {
            out.extend_from_slice(child.raw(ext));
        }
    }
    out
}

fn iter_length_prefixed_nalus(sample: &[u8], length_size: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    if !matches!(length_size, 1 | 2 | 4) {
        return out;
    }
    let mut pos = 0usize;
    while pos + length_size <= sample.len() {
        let nlen = match length_size {
            1 => sample[pos] as usize,
            2 => u16::from_be_bytes([sample[pos], sample[pos + 1]]) as usize,
            4 => u32::from_be_bytes(sample[pos..pos + 4].try_into().unwrap()) as usize,
            _ => break,
        };
        pos += length_size;
        let Some(end) = pos.checked_add(nlen) else {
            break;
        };
        if nlen == 0 || end > sample.len() {
            break;
        }
        out.push(&sample[pos..end]);
        pos = end;
    }
    out
}

/// Upgrade an ISO MP4 `mp4a` AudioSampleEntry (v0 + direct `esds` box) into a QuickTime `.mov`
/// SoundSampleDescription v1 (`compression_id = -2` + `wave` atom containing `frma`, `mp4a`, `esds`).
fn upgrade_mp4a_iso_to_qt(entry_payload: &[u8], samples_per_packet: u32) -> Vec<u8> {
    if entry_payload.len() < 36 {
        return entry_payload.to_vec();
    }
    let version = u16::from_be_bytes([entry_payload[8], entry_payload[9]]);
    if version != 0 {
        return entry_payload.to_vec();
    }
    let ext = &entry_payload[28..];
    let Ok(children) = iter_boxes(ext) else {
        return entry_payload.to_vec();
    };
    let Some(esds) = children.iter().find(|b| &b.box_type == b"esds") else {
        return entry_payload.to_vec();
    };

    let frma = make_box(*b"frma", b"mp4a");
    let mp4a_inner = make_box(*b"mp4a", &0u32.to_be_bytes());
    let esds_raw = esds.raw(ext);
    let terminator = [0u8, 0, 0, 8, 0, 0, 0, 0];
    let mut wave_payload =
        Vec::with_capacity(frma.len() + mp4a_inner.len() + esds_raw.len() + terminator.len());
    wave_payload.extend_from_slice(&frma);
    wave_payload.extend_from_slice(&mp4a_inner);
    wave_payload.extend_from_slice(esds_raw);
    wave_payload.extend_from_slice(&terminator);
    let wave = make_box(*b"wave", &wave_payload);

    let mut out = Vec::with_capacity(44 + wave.len());
    out.extend_from_slice(&entry_payload[0..8]); // reserved + data_reference_index
    out.extend_from_slice(&1u16.to_be_bytes()); // QuickTime SoundDescription v1
    out.extend_from_slice(&[0u8; 6]); // revision + vendor
    out.extend_from_slice(&entry_payload[16..20]); // channelcount + samplesize
    out.extend_from_slice(&(-2i16).to_be_bytes()); // VBR compression_id = -2
    out.extend_from_slice(&0u16.to_be_bytes()); // packet_size = 0
    out.extend_from_slice(&entry_payload[24..28]); // samplerate (16.16 fixed)
    out.extend_from_slice(&samples_per_packet.to_be_bytes()); // samplesPerPacket
    out.extend_from_slice(&0u32.to_be_bytes()); // bytesPerPacket
    out.extend_from_slice(&0u32.to_be_bytes()); // bytesPerFrame
    out.extend_from_slice(&2u32.to_be_bytes()); // bytesPerSample
    out.extend_from_slice(&wave);
    for child in children {
        if &child.box_type != b"esds" && &child.box_type != b"wave" {
            out.extend_from_slice(child.raw(ext));
        }
    }
    out
}

/// Downgrade a QuickTime `.mov` `mp4a` SoundSampleDescription (v1 or v2 with `wave/esds`)
/// into a standard ISO MP4 `mp4a` AudioSampleEntry (v0 + direct `esds`).
fn downgrade_mp4a_qt_to_iso(entry_payload: &[u8]) -> Vec<u8> {
    if entry_payload.len() < 44 {
        return entry_payload.to_vec();
    }
    let version = u16::from_be_bytes([entry_payload[8], entry_payload[9]]);
    let ext_offset = match version {
        1 => 44usize,
        2 => 64usize,
        _ => return entry_payload.to_vec(),
    };
    if entry_payload.len() <= ext_offset {
        return entry_payload.to_vec();
    }
    let ext = &entry_payload[ext_offset..];
    let Some(esds_raw) = find_esds_in_qt_extensions(ext) else {
        return entry_payload.to_vec();
    };

    let (channels, sample_size, sample_rate_fixed): (u16, u16, u32) = if version == 1 {
        let ch = u16::from_be_bytes([entry_payload[16], entry_payload[17]]);
        let ss = u16::from_be_bytes([entry_payload[18], entry_payload[19]]);
        let sr = u32::from_be_bytes(entry_payload[24..28].try_into().unwrap());
        (ch, ss, sr)
    } else {
        // SoundDescription v2: float64 sampleRate at [32..40], u32 channels at [40..44]
        let sr_f64 = f64::from_be_bytes(entry_payload[32..40].try_into().unwrap());
        let sr_hz = if sr_f64 > 0.0 && sr_f64 <= 65535.0 {
            (sr_f64.round() as u32) << 16
        } else {
            48000u32 << 16
        };
        let ch = u32::from_be_bytes(entry_payload[40..44].try_into().unwrap()).clamp(1, 8) as u16;
        (ch, 16, sr_hz)
    };

    let mut out = Vec::with_capacity(28 + esds_raw.len());
    out.extend_from_slice(&entry_payload[0..8]); // reserved + data_reference_index
    out.extend_from_slice(&[0u8; 8]); // version = 0, revision = 0, vendor = 0
    out.extend_from_slice(&channels.to_be_bytes());
    out.extend_from_slice(&sample_size.to_be_bytes());
    out.extend_from_slice(&[0u8; 4]); // pre_defined = 0, reserved = 0
    out.extend_from_slice(&sample_rate_fixed.to_be_bytes());
    out.extend_from_slice(&esds_raw);
    out
}

fn find_esds_in_qt_extensions(ext: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 0usize;
    while pos + 8 <= ext.len() {
        let sz = u32::from_be_bytes(ext[pos..pos + 4].try_into().ok()?) as usize;
        let bt = &ext[pos + 4..pos + 8];
        if sz == 8 && bt == b"\0\0\0\0" {
            break;
        }
        let Some(end) = pos.checked_add(sz) else {
            break;
        };
        if sz < 8 || end > ext.len() {
            break;
        }
        if bt == b"esds" {
            return Some(ext[pos..end].to_vec());
        }
        if bt == b"wave"
            && let Some(found) = find_esds_in_qt_extensions(&ext[pos + 8..end])
        {
            return Some(found);
        }
        pos = end;
    }
    None
}

fn is_metadata_trak(trak_payload: &[u8]) -> bool {
    let Ok(trak_children) = iter_boxes(trak_payload) else {
        return false;
    };
    let Some(mdia) = trak_children.iter().find(|b| &b.box_type == b"mdia") else {
        return false;
    };
    let mdia_payload = mdia.payload(trak_payload);
    let Ok(mdia_children) = iter_boxes(mdia_payload) else {
        return false;
    };

    if let Some(hdlr) = mdia_children.iter().find(|b| &b.box_type == b"hdlr") {
        let hp = hdlr.payload(mdia_payload);
        if hp.len() >= 12 && &hp[8..12] == b"meta" {
            return true;
        }
    }

    // Also inspect stsd entry type for `mebx`.
    if let Some(minf) = mdia_children.iter().find(|b| &b.box_type == b"minf") {
        let minf_payload = minf.payload(mdia_payload);
        if let Ok(minf_children) = iter_boxes(minf_payload)
            && let Some(stbl) = minf_children.iter().find(|b| &b.box_type == b"stbl")
        {
            let stbl_payload = stbl.payload(minf_payload);
            if let Ok(stbl_children) = iter_boxes(stbl_payload)
                && let Some(stsd) = stbl_children.iter().find(|b| &b.box_type == b"stsd")
            {
                let sp = stsd.payload(stbl_payload);
                if sp.len() >= 16 && &sp[12..16] == b"mebx" {
                    return true;
                }
            }
        }
    }

    false
}

fn build_quicktime_ftyp() -> Vec<u8> {
    let mut payload = Vec::with_capacity(12);
    payload.extend_from_slice(b"qt  ");
    payload.extend_from_slice(&0u32.to_be_bytes());
    payload.extend_from_slice(b"qt  ");
    make_box(*b"ftyp", &payload)
}

fn build_mp4_ftyp() -> Vec<u8> {
    let mut payload = Vec::with_capacity(20);
    payload.extend_from_slice(b"isom");
    payload.extend_from_slice(&512u32.to_be_bytes());
    payload.extend_from_slice(b"isom");
    payload.extend_from_slice(b"iso2");
    payload.extend_from_slice(b"mp41");
    make_box(*b"ftyp", &payload)
}

/// Extract safe `mdta` metadata entries (such as `com.apple.quicktime.location.ISO6709` and
/// `com.apple.quicktime.creationdate`) from an existing `moov/meta` box so location and date
/// metadata survive container remuxing.
fn extract_preserved_mdta_entries(meta_payload: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut preserved = Vec::new();
    let container_slice = if iter_boxes(meta_payload)
        .ok()
        .is_some_and(|b| b.iter().any(|x| &x.box_type == b"hdlr" || &x.box_type == b"keys"))
    {
        meta_payload
    } else if let Some(rest) = meta_payload.get(4..) {
        rest
    } else {
        return preserved;
    };

    let Ok(children) = iter_boxes(container_slice) else {
        return preserved;
    };
    let Some(keys_box) = children.iter().find(|b| &b.box_type == b"keys") else {
        return preserved;
    };
    let Some(ilst_box) = children.iter().find(|b| &b.box_type == b"ilst") else {
        return preserved;
    };

    let keys_payload = keys_box.payload(container_slice);
    if keys_payload.len() < 8 {
        return preserved;
    }
    let entry_count = u32::from_be_bytes(keys_payload[4..8].try_into().unwrap()) as usize;
    let mut cursor = 8usize;
    let mut index_to_key: Vec<(u32, Vec<u8>)> = Vec::new();

    for idx in 1..=entry_count {
        if cursor + 8 > keys_payload.len() {
            break;
        }
        let key_size =
            u32::from_be_bytes(keys_payload[cursor..cursor + 4].try_into().unwrap()) as usize;
        if key_size < 8 || cursor.checked_add(key_size).is_none_or(|e| e > keys_payload.len()) {
            break;
        }
        let key_ns = &keys_payload[cursor + 4..cursor + 8];
        let key_val = &keys_payload[cursor + 8..cursor + key_size];
        if key_ns == b"mdta"
            && matches!(
                key_val,
                b"com.apple.quicktime.location.ISO6709"
                    | b"com.apple.quicktime.location.accuracy.horizontal"
                    | b"com.apple.quicktime.creationdate"
                    | b"com.apple.quicktime.make"
                    | b"com.apple.quicktime.model"
                    | b"com.apple.quicktime.software"
            )
        {
            index_to_key.push((idx as u32, key_val.to_vec()));
        }
        cursor += key_size;
    }

    if index_to_key.is_empty() {
        return preserved;
    }

    let ilst_payload = ilst_box.payload(container_slice);
    let Ok(items) = iter_boxes(ilst_payload) else {
        return preserved;
    };
    for item in items {
        let item_idx = u32::from_be_bytes(item.box_type);
        if let Some((_, key_val)) = index_to_key.iter().find(|(i, _)| *i == item_idx) {
            let item_payload = item.payload(ilst_payload);
            if !item_payload.is_empty() && !preserved.iter().any(|(k, _)| k == key_val) {
                preserved.push((key_val.clone(), item_payload.to_vec()));
            }
        }
    }
    preserved
}

fn build_mdta_meta_children(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    // hdlr (FullBox v0 flags 0): component_type=0, component_subtype='mdta', reserved=0, name=""
    let mut hdlr_payload = Vec::with_capacity(21);
    hdlr_payload.extend_from_slice(&0u32.to_be_bytes());
    hdlr_payload.extend_from_slice(b"mdta");
    hdlr_payload.extend_from_slice(&[0u8; 12]);
    hdlr_payload.push(0);
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_payload);

    let mut keys_payload = Vec::new();
    keys_payload.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    let mut ilst_children = Vec::new();

    for (idx, (key, item_payload)) in entries.iter().enumerate() {
        let key_size = (8 + key.len()) as u32;
        keys_payload.extend_from_slice(&key_size.to_be_bytes());
        keys_payload.extend_from_slice(b"mdta");
        keys_payload.extend_from_slice(key);

        let item_box = make_box(((idx + 1) as u32).to_be_bytes(), item_payload);
        ilst_children.extend_from_slice(&item_box);
    }

    let keys = make_full_box(*b"keys", 0, 0, &keys_payload);
    let ilst = make_box(*b"ilst", &ilst_children);

    let mut meta_children = Vec::with_capacity(hdlr.len() + keys.len() + ilst.len());
    meta_children.extend_from_slice(&hdlr);
    meta_children.extend_from_slice(&keys);
    meta_children.extend_from_slice(&ilst);
    meta_children
}

fn build_quicktime_moov_meta(asset_id: &str, preserved: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut data_payload = Vec::with_capacity(8 + asset_id.len());
    data_payload.extend_from_slice(&1u32.to_be_bytes()); // UTF-8
    data_payload.extend_from_slice(&0u32.to_be_bytes()); // locale
    data_payload.extend_from_slice(asset_id.as_bytes());
    let data_box = make_box(*b"data", &data_payload);

    let mut all_entries = Vec::with_capacity(1 + preserved.len());
    all_entries.push((KEY_CONTENT_IDENTIFIER.to_vec(), data_box));
    all_entries.extend(preserved.iter().cloned());

    let meta_children = build_mdta_meta_children(&all_entries);
    // QuickTime moov/meta is a plain container box (NOT a FullBox).
    make_box(*b"meta", &meta_children)
}

fn build_iso_moov_meta(preserved: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let meta_children = build_mdta_meta_children(preserved);
    // ISO BMFF moov/meta is a FullBox (4-byte version/flags = 0).
    make_full_box(*b"meta", 0, 0, &meta_children)
}

fn build_still_image_time_trak(
    track_id: u32,
    movie_timescale: u32,
    movie_duration: u64,
    still_image_time_us: u64,
    sample_file_offset: u64,
) -> Vec<u8> {
    let track_timescale: u32 = 600;
    let movie_ts = movie_timescale.max(1);
    let effective_movie_dur = movie_duration.max(1);

    // Convert still_image_time_us to movie timescale and track timescale.
    let offset_movie_ticks =
        ((still_image_time_us as u128 * movie_ts as u128) / 1_000_000) as u64;
    let active_movie_ticks = effective_movie_dur
        .saturating_sub(offset_movie_ticks)
        .max(1);
    let track_sample_duration =
        ((active_movie_ticks as u128 * track_timescale as u128) / movie_ts as u128)
            .min(u32::MAX as u128) as u32;
    let track_sample_duration = track_sample_duration.max(1);

    // tkhd v0 (flags=0x0F enabled/in-movie/in-preview/in-poster, 80 bytes payload)
    let mut tkhd_payload = vec![0u8; 80];
    tkhd_payload[8..12].copy_from_slice(&track_id.to_be_bytes());
    tkhd_payload[16..20].copy_from_slice(&(effective_movie_dur.min(u32::MAX as u64) as u32).to_be_bytes());
    // identity matrix at offset 36..72: a=0x00010000, d=0x00010000, w=0x40000000
    tkhd_payload[36..40].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd_payload[52..56].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd_payload[68..72].copy_from_slice(&0x4000_0000u32.to_be_bytes());
    let tkhd = make_full_box(*b"tkhd", 0, 0x00000F, &tkhd_payload);

    // Optional edts/elst when still_image_time_us > 0.
    let edts = if offset_movie_ticks > 0 {
        let mut elst_payload = Vec::with_capacity(4 + 24);
        elst_payload.extend_from_slice(&2u32.to_be_bytes()); // entry_count = 2
        // Empty edit before still-image-time.
        elst_payload.extend_from_slice(&(offset_movie_ticks.min(u32::MAX as u64) as u32).to_be_bytes());
        elst_payload.extend_from_slice(&(-1i32).to_be_bytes());
        elst_payload.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        // Active edit starting at sample media time 0.
        elst_payload.extend_from_slice(&(active_movie_ticks.min(u32::MAX as u64) as u32).to_be_bytes());
        elst_payload.extend_from_slice(&0i32.to_be_bytes());
        elst_payload.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        let elst = make_full_box(*b"elst", 0, 0, &elst_payload);
        make_box(*b"edts", &elst)
    } else {
        Vec::new()
    };

    // mdhd v0 (20 bytes payload)
    let mut mdhd_payload = vec![0u8; 20];
    mdhd_payload[8..12].copy_from_slice(&track_timescale.to_be_bytes());
    mdhd_payload[12..16].copy_from_slice(&track_sample_duration.to_be_bytes());
    mdhd_payload[16..18].copy_from_slice(&0x55C4u16.to_be_bytes()); // und
    let mdhd = make_full_box(*b"mdhd", 0, 0, &mdhd_payload);

    // hdlr: mhlr / meta
    let mut hdlr_payload = Vec::with_capacity(21);
    hdlr_payload.extend_from_slice(b"mhlr");
    hdlr_payload.extend_from_slice(b"meta");
    hdlr_payload.extend_from_slice(&[0u8; 12]);
    hdlr_payload.push(0);
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_payload);

    // minf -> nmhd, dinf/dref/url , stbl
    let nmhd = make_full_box(*b"nmhd", 0, 0, &[]);
    let url_box = make_full_box(*b"url ", 0, 1, &[]);
    let mut dref_payload = Vec::with_capacity(4 + url_box.len());
    dref_payload.extend_from_slice(&1u32.to_be_bytes());
    dref_payload.extend_from_slice(&url_box);
    let dref = make_full_box(*b"dref", 0, 0, &dref_payload);
    let dinf = make_box(*b"dinf", &dref);

    // stsd -> mebx -> keys -> [local_key=1] -> keyd + dtyp
    let mut keyd_payload = Vec::with_capacity(4 + KEY_STILL_IMAGE_TIME.len());
    keyd_payload.extend_from_slice(b"mdta");
    keyd_payload.extend_from_slice(KEY_STILL_IMAGE_TIME);
    let keyd = make_box(*b"keyd", &keyd_payload);

    let mut dtyp_payload = Vec::with_capacity(8);
    dtyp_payload.extend_from_slice(&0u32.to_be_bytes());
    dtyp_payload.extend_from_slice(&0x0000_0043u32.to_be_bytes()); // datatype 0x43 (SInt8)
    let dtyp = make_box(*b"dtyp", &dtyp_payload);

    let mut key1_payload = Vec::with_capacity(keyd.len() + dtyp.len());
    key1_payload.extend_from_slice(&keyd);
    key1_payload.extend_from_slice(&dtyp);
    let key1_box = make_box(1u32.to_be_bytes(), &key1_payload);
    let mebx_keys = make_box(*b"keys", &key1_box);

    let mut mebx_payload = Vec::with_capacity(8 + mebx_keys.len());
    mebx_payload.extend_from_slice(&[0u8; 6]); // reserved
    mebx_payload.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index = 1
    mebx_payload.extend_from_slice(&mebx_keys);
    let mebx = make_box(*b"mebx", &mebx_payload);

    let mut stsd_payload = Vec::with_capacity(4 + mebx.len());
    stsd_payload.extend_from_slice(&1u32.to_be_bytes());
    stsd_payload.extend_from_slice(&mebx);
    let stsd = make_full_box(*b"stsd", 0, 0, &stsd_payload);

    // stts: 1 entry (sample_count=1, sample_delta=track_sample_duration)
    let mut stts_payload = Vec::with_capacity(12);
    stts_payload.extend_from_slice(&1u32.to_be_bytes());
    stts_payload.extend_from_slice(&1u32.to_be_bytes());
    stts_payload.extend_from_slice(&track_sample_duration.to_be_bytes());
    let stts = make_full_box(*b"stts", 0, 0, &stts_payload);

    // stsc: 1 entry (first_chunk=1, samples_per_chunk=1, sample_description_index=1)
    let mut stsc_payload = Vec::with_capacity(16);
    stsc_payload.extend_from_slice(&1u32.to_be_bytes());
    stsc_payload.extend_from_slice(&1u32.to_be_bytes());
    stsc_payload.extend_from_slice(&1u32.to_be_bytes());
    stsc_payload.extend_from_slice(&1u32.to_be_bytes());
    let stsc = make_full_box(*b"stsc", 0, 0, &stsc_payload);

    // stsz: sample_size = 9, sample_count = 1
    let mut stsz_payload = Vec::with_capacity(8);
    stsz_payload.extend_from_slice(&(STILL_IMAGE_SAMPLE_BYTES.len() as u32).to_be_bytes());
    stsz_payload.extend_from_slice(&1u32.to_be_bytes());
    let stsz = make_full_box(*b"stsz", 0, 0, &stsz_payload);

    // stco or co64 pointing to the 9-byte sample appended to mdat
    let chunk_offset_box = if let Ok(off32) = u32::try_from(sample_file_offset) {
        let mut p = Vec::with_capacity(8);
        p.extend_from_slice(&1u32.to_be_bytes());
        p.extend_from_slice(&off32.to_be_bytes());
        make_full_box(*b"stco", 0, 0, &p)
    } else {
        let mut p = Vec::with_capacity(12);
        p.extend_from_slice(&1u32.to_be_bytes());
        p.extend_from_slice(&sample_file_offset.to_be_bytes());
        make_full_box(*b"co64", 0, 0, &p)
    };

    let mut stbl_payload = Vec::new();
    stbl_payload.extend_from_slice(&stsd);
    stbl_payload.extend_from_slice(&stts);
    stbl_payload.extend_from_slice(&stsc);
    stbl_payload.extend_from_slice(&stsz);
    stbl_payload.extend_from_slice(&chunk_offset_box);
    let stbl = make_box(*b"stbl", &stbl_payload);

    let mut minf_payload = Vec::with_capacity(nmhd.len() + dinf.len() + stbl.len());
    minf_payload.extend_from_slice(&nmhd);
    minf_payload.extend_from_slice(&dinf);
    minf_payload.extend_from_slice(&stbl);
    let minf = make_box(*b"minf", &minf_payload);

    let mut mdia_payload = Vec::with_capacity(mdhd.len() + hdlr.len() + minf.len());
    mdia_payload.extend_from_slice(&mdhd);
    mdia_payload.extend_from_slice(&hdlr);
    mdia_payload.extend_from_slice(&minf);
    let mdia = make_box(*b"mdia", &mdia_payload);

    let mut trak_payload = Vec::with_capacity(tkhd.len() + edts.len() + mdia.len());
    trak_payload.extend_from_slice(&tkhd);
    trak_payload.extend_from_slice(&edts);
    trak_payload.extend_from_slice(&mdia);
    make_box(*b"trak", &trak_payload)
}

#[allow(dead_code)]
fn _box_type_str(b: &BoxSlice) -> String {
    String::from_utf8_lossy(&b.box_type).to_string()
}
