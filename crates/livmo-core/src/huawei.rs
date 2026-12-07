use crate::isobmff::{iter_boxes, iter_top_level_boxes_allowing_trailer, make_box, make_full_box};

/// Parsed Huawei / HarmonyOS (`LIVE_`) trailing metadata and embedded MP4 location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HuaweiLiveTrailer {
    pub video_offset: usize,
    pub video_length: usize,
    pub presentation_timestamp_us: i64,
}

const FIELD_LEN: usize = 20;

/// Parse Huawei EMUI / HarmonyOS NEXT (`LIVE_<len>`) trailing footer and verify the embedded MP4.
///
/// Supports:
/// - HarmonyOS 6.x 60-byte trailer: `[20B version e.g. "v6_f2"][20B "start:cover_ms"][20B "LIVE_<mp4_len+20>"]`
/// - Legacy Huawei 40-byte trailer: `[20B tag/cover][20B "LIVE_<len>"]`
/// - Legacy Huawei 20-byte trailer: `[20B "LIVE_<len>"]`
pub fn parse_huawei_live_trailer(data: &[u8]) -> Option<HuaweiLiveTrailer> {
    if data.len() < FIELD_LEN + 12 {
        return None;
    }

    let tail20 = &data[data.len() - FIELD_LEN..];
    if !tail20.starts_with(b"LIVE_") {
        return None;
    }

    let num_str = std::str::from_utf8(&tail20[5..])
        .ok()?
        .trim_end_matches([' ', '\0', '\r', '\n']);
    let live_len: usize = num_str.parse().ok()?;
    if live_len < 12 {
        return None;
    }

    // Parse optional cover timestamp (`start:cover_ms`) from `[EOF-40..EOF-20]`.
    let trailer_cover_us = if data.len() >= FIELD_LEN * 2 {
        let mid20 = &data[data.len() - FIELD_LEN * 2..data.len() - FIELD_LEN];
        parse_cover_time_field(mid20)
    } else {
        None
    };

    // Candidate `(start_offset, expected_mp4_len)` pairs in priority order.
    let mut candidates = Vec::with_capacity(4);

    // 1. HarmonyOS 6.x 60-byte footer: `LIVE_<mp4_len + 20>` preceded by `0:<cover_ms>` (20B) and `v6_f2` (20B).
    if let Some(total) = live_len.checked_add(FIELD_LEN * 2)
        && data.len() >= total
        && live_len >= FIELD_LEN
    {
        candidates.push((data.len() - total, live_len - FIELD_LEN));
    }
    // 2. 40-byte footer where `live_len` is exact MP4 length.
    if let Some(total) = live_len.checked_add(FIELD_LEN * 2)
        && data.len() >= total
    {
        candidates.push((data.len() - total, live_len));
    }
    // 3. 20-byte footer where `live_len` is exact MP4 length.
    if let Some(total) = live_len.checked_add(FIELD_LEN)
        && data.len() >= total
    {
        candidates.push((data.len() - total, live_len));
    }
    // 4. 20-byte footer where `live_len` includes the 20B footer itself.
    if data.len() >= live_len && live_len > FIELD_LEN {
        candidates.push((data.len() - live_len, live_len - FIELD_LEN));
    }

    for (start, expected_len) in candidates {
        if start.checked_add(expected_len).is_none_or(|end| end > data.len()) || expected_len < 12 {
            continue;
        }
        let slice = &data[start..];
        if &slice[4..8] != b"ftyp" {
            continue;
        }
        let Ok(boxes) = iter_top_level_boxes_allowing_trailer(slice) else {
            continue;
        };
        let has_moov = boxes.iter().any(|b| &b.box_type == b"moov");
        let has_mdat = boxes.iter().any(|b| &b.box_type == b"mdat");
        if !has_moov || !has_mdat {
            continue;
        }

        // Exact MP4 length stops cleanly at the end of the last valid ISOBMFF box (excluding footer).
        let exact_mp4_len = boxes
            .last()
            .map(|b| b.start + b.size)
            .unwrap_or(expected_len)
            .min(data.len() - start);
        let mp4_slice = &data[start..start + exact_mp4_len];

        let pts_us = extract_openharmony_covertime_us(mp4_slice)
            .or(trailer_cover_us)
            .unwrap_or(0);

        return Some(HuaweiLiveTrailer {
            video_offset: start,
            video_length: exact_mp4_len,
            presentation_timestamp_us: pts_us,
        });
    }

    None
}

/// Build a HarmonyOS NEXT 6.x 60-byte `LIVE_` footer for an embedded MP4 of `mp4_len` bytes.
pub fn build_huawei_live_trailer(mp4_len: usize, pts_us: i64) -> [u8; 60] {
    let mut out = [b' '; 60];

    // Field 1 (20B): HarmonyOS 6.x format tag
    let tag = b"v6_f2";
    out[..tag.len()].copy_from_slice(tag);

    // Field 2 (20B): `0:<cover_ms>`
    let cover_ms = pts_us.max(0) / 1000;
    let time_str = format!("0:{cover_ms}");
    let time_bytes = time_str.as_bytes();
    let time_len = time_bytes.len().min(FIELD_LEN);
    out[FIELD_LEN..FIELD_LEN + time_len].copy_from_slice(&time_bytes[..time_len]);

    // Field 3 (20B): `LIVE_<mp4_len + 20>` (includes Field 1)
    let live_str = format!("LIVE_{}", mp4_len + FIELD_LEN);
    let live_bytes = live_str.as_bytes();
    let live_len = live_bytes.len().min(FIELD_LEN);
    out[FIELD_LEN * 2..FIELD_LEN * 2 + live_len].copy_from_slice(&live_bytes[..live_len]);

    out
}

/// Build an OpenHarmony `moov/meta` box containing `com.openharmony.covertime` (Float32 ms).
pub fn build_openharmony_covertime_meta(pts_us: i64) -> Vec<u8> {
    // hdlr box (`mdta`)
    let mut hdlr_payload = vec![0u8; 21];
    hdlr_payload[4..8].copy_from_slice(b"mdta");
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_payload);

    // keys box: 1 entry (`mdta` + `com.openharmony.covertime`)
    let key_name = b"com.openharmony.covertime";
    let entry_size = (8 + key_name.len()) as u32;
    let mut keys_payload = Vec::with_capacity(4 + entry_size as usize);
    keys_payload.extend_from_slice(&1u32.to_be_bytes());
    keys_payload.extend_from_slice(&entry_size.to_be_bytes());
    keys_payload.extend_from_slice(b"mdta");
    keys_payload.extend_from_slice(key_name);
    let keys = make_full_box(*b"keys", 0, 0, &keys_payload);

    // ilst box: item #1 -> data (type 23 = Float32BE in milliseconds)
    let cover_ms_f32 = (pts_us.max(0) as f32) / 1000.0;
    let mut data_payload = Vec::with_capacity(12);
    data_payload.extend_from_slice(&23u32.to_be_bytes()); // type = Float32BE
    data_payload.extend_from_slice(&0u32.to_be_bytes()); // locale = 0
    data_payload.extend_from_slice(&cover_ms_f32.to_be_bytes());
    let data_box = make_box(*b"data", &data_payload);
    let item_box = make_box(1u32.to_be_bytes(), &data_box);
    let ilst = make_box(*b"ilst", &item_box);

    let mut meta_payload = Vec::with_capacity(hdlr.len() + keys.len() + ilst.len());
    meta_payload.extend_from_slice(&hdlr);
    meta_payload.extend_from_slice(&keys);
    meta_payload.extend_from_slice(&ilst);
    make_full_box(*b"meta", 0, 0, &meta_payload)
}

/// Extract `com.openharmony.covertime` (in microseconds) from an embedded MP4's `moov/meta` box.
pub fn extract_openharmony_covertime_us(mp4_data: &[u8]) -> Option<i64> {
    let top_boxes = iter_top_level_boxes_allowing_trailer(mp4_data).ok()?;
    let moov = top_boxes.iter().find(|b| &b.box_type == b"moov")?;
    let moov_payload = moov.payload(mp4_data);
    let moov_children = iter_boxes(moov_payload).ok()?;

    for child in moov_children {
        if &child.box_type != b"meta" {
            continue;
        }
        let meta_payload = child.payload(moov_payload);
        // `meta` may be a FullBox (4-byte version+flags) or plain box
        let inner = if meta_payload.len() >= 12 && &meta_payload[8..12] == b"hdlr" {
            &meta_payload[4..]
        } else {
            meta_payload
        };
        let Ok(meta_children) = iter_boxes(inner) else {
            continue;
        };

        let mut target_index: Option<u32> = None;
        for mc in &meta_children {
            if &mc.box_type == b"keys" {
                let kp = mc.payload(inner);
                if kp.len() < 8 {
                    continue;
                }
                let count = u32::from_be_bytes(kp[4..8].try_into().ok()?);
                let mut pos = 8usize;
                for i in 1..=count {
                    let Some(hdr_end) = pos.checked_add(8) else {
                        break;
                    };
                    if hdr_end > kp.len() {
                        break;
                    }
                    let ksz = u32::from_be_bytes(kp[pos..pos + 4].try_into().ok()?) as usize;
                    let Some(entry_end) = pos.checked_add(ksz) else {
                        break;
                    };
                    if ksz < 8 || entry_end > kp.len() {
                        break;
                    }
                    let val = &kp[pos + 8..entry_end];
                    if val == b"com.openharmony.covertime" {
                        target_index = Some(i);
                        break;
                    }
                    pos = entry_end;
                }
            }
        }

        let Some(idx) = target_index else {
            continue;
        };

        for mc in &meta_children {
            if &mc.box_type == b"ilst" {
                let ip = mc.payload(inner);
                let Ok(items) = iter_boxes(ip) else {
                    continue;
                };
                for item in items {
                    let item_id = u32::from_be_bytes(item.box_type);
                    if item_id != idx {
                        continue;
                    }
                    let item_payload = item.payload(ip);
                    let Ok(sub_boxes) = iter_boxes(item_payload) else {
                        continue;
                    };
                    for sub in sub_boxes {
                        if &sub.box_type == b"data" {
                            let dp = sub.payload(item_payload);
                            if dp.len() < 8 {
                                continue;
                            }
                            let dtype = u32::from_be_bytes(dp[0..4].try_into().ok()?);
                            let val = &dp[8..];
                            if dtype == 23 && val.len() == 4 {
                                let ms = f32::from_be_bytes(val.try_into().ok()?);
                                if ms.is_finite() && ms >= 0.0 {
                                    return Some((ms as f64 * 1000.0).round() as i64);
                                }
                            } else if dtype == 24 && val.len() == 8 {
                                let ms = f64::from_be_bytes(val.try_into().ok()?);
                                if ms.is_finite() && ms >= 0.0 {
                                    return Some((ms * 1000.0).round() as i64);
                                }
                            } else if dtype == 1
                                && let Ok(s) = std::str::from_utf8(val)
                                && let Ok(ms) = s.trim().parse::<f64>()
                                && ms.is_finite()
                                && ms >= 0.0
                            {
                                return Some((ms * 1000.0).round() as i64);
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

fn parse_cover_time_field(field: &[u8]) -> Option<i64> {
    let s = std::str::from_utf8(field)
        .ok()?
        .trim_matches([' ', '\0', '\r', '\n']);
    let (_, rhs) = s.split_once(':')?;
    let cover_ms: i64 = rhs.trim().parse().ok()?;
    if cover_ms >= 0 {
        Some(cover_ms.saturating_mul(1000))
    } else {
        None
    }
}
