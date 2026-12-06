use crate::isobmff::{iter_top_level_boxes_allowing_trailer, make_box};

/// 16-byte UUID identifying vivo's proprietary live-photo metadata box (`"vivoMediaExtInfo"`).
pub const VIVO_EXT_INFO_UUID: [u8; 16] = *b"vivoMediaExtInfo";

/// 16-byte UUID identifying vivo's stream/watermark box (`"vivoMediaEStream"`).
pub const VIVO_ESTREAM_UUID: [u8; 16] = *b"vivoMediaEStream";

/// Fixed 47-byte footer inside `vivoMediaExtInfo` after `"cameralbum!"`.
const VIVO_CAMERALBUM_MARKER: &[u8; 11] = b"cameralbum!";
const VIVO_MOTIONPHOTO_TAG: &[u8; 28] = b"motionphoto00010000000000000";
const VIVO_TAIL_BYTES: [u8; 11] = [0x1b, 0x2a, 0x39, 0x48, 0x57, 0x66, 0x75, 0x84, 0x93, 0xa2, 0xb3];

/// Returns `true` if the MP4 byte slice contains a top-level `uuid` box for `vivoMediaExtInfo`.
pub fn has_vivo_ext_info_box(mp4_data: &[u8]) -> bool {
    let Ok(boxes) = iter_top_level_boxes_allowing_trailer(mp4_data) else {
        return false;
    };
    boxes.iter().any(|b| {
        &b.box_type == b"uuid"
            && b.payload(mp4_data)
                .get(..16)
                .is_some_and(|u| u == VIVO_EXT_INFO_UUID)
    })
}

/// Returns `true` if the MP4 is a companion video from a vivo two-file Live Photo pair
/// (`.jpg` + `.mp4` sharing the same stem, where the `.mp4` carries `vivoMediaExtInfo`
/// with `"live_photo"` metadata).
pub fn has_vivo_live_photo_mp4_pair(mp4_data: &[u8]) -> bool {
    let Ok(boxes) = iter_top_level_boxes_allowing_trailer(mp4_data) else {
        return false;
    };
    boxes.iter().any(|b| {
        if &b.box_type != b"uuid" {
            return false;
        }
        let payload = b.payload(mp4_data);
        payload.get(..16).is_some_and(|u| u == VIVO_EXT_INFO_UUID)
            && (payload.windows(10).any(|w| w == b"live_photo")
                || payload
                    .windows(28)
                    .any(|w| w == b"com.android.camera.livephoto"))
    })
}

/// Extract the legacy vivo two-file Live Photo pairing ID (`"com.android.camera.livephoto":"<id>"`)
/// from the tail of either the `.jpg` or its companion `.mp4`.
///
/// Returns `None` for single-file Motion Photos whose tag starts with `"motionphoto"`.
pub fn extract_vivo_live_photo_id(data: &[u8]) -> Option<String> {
    let tail = if data.len() > 4096 {
        &data[data.len() - 4096..]
    } else {
        data
    };
    const KEY: &[u8] = b"\"com.android.camera.livephoto\"";
    let key_pos = tail.windows(KEY.len()).position(|w| w == KEY)?;
    let rest = &tail[key_pos + KEY.len()..];
    let colon_pos = rest.iter().position(|&b| b == b':')?;
    let mut after = &rest[colon_pos + 1..];
    while after.first().is_some_and(|&b| b == b' ' || b == b'\t') {
        after = &after[1..];
    }
    if after.first() != Some(&b'"') {
        return None;
    }
    let val_bytes = &after[1..];
    let end_quote = val_bytes.iter().position(|&b| b == b'"')?;
    let id = std::str::from_utf8(&val_bytes[..end_quote]).ok()?.trim();
    if id.is_empty() || id.starts_with("motionphoto") {
        return None;
    }
    Some(id.to_string())
}

/// Build vivo's proprietary `uuid` (`vivoMediaExtInfo`) box to append to an embedded Motion Photo MP4.
///
/// Layout observed on OriginOS (vivo S60 / X-series):
/// - `uuid` (16B): `"vivoMediaExtInfo"`
/// - magic (4B): `"vivo"`
/// - JSON payload (UTF-8)
/// - JSON length (u32 BE)
/// - `"cameralbum!"` (11B)
/// - tail length (u32 BE = 47)
/// - `"motionphoto00010000000000000"` (28B)
/// - `0xFFFFFFFF` (4B)
/// - 11-byte fixed suffix (`1b 2a 39 ... b3`)
pub fn build_vivo_ext_info_box(pts_us: i64) -> Vec<u8> {
    // Approximate cover frame index at 30 fps (observed `imageTime: 24` for `pts_us: 837201`).
    let image_time = (pts_us.max(0) / 33_333) as u64;
    let json = format!(
        r#"{{"com.vivo.gallery.file.convert":10004,"com.android.camera.imageTime":{image_time},"version":2202,"com.android.camera.livephoto":"motionphoto00010000000000000"}}"#
    );
    let json_bytes = json.as_bytes();
    let json_len = json_bytes.len() as u32;
    let tail_len = (4 + VIVO_MOTIONPHOTO_TAG.len() + 4 + VIVO_TAIL_BYTES.len()) as u32; // 47

    let mut payload = Vec::with_capacity(
        VIVO_EXT_INFO_UUID.len()
            + 4
            + json_bytes.len()
            + 4
            + VIVO_CAMERALBUM_MARKER.len()
            + tail_len as usize,
    );
    payload.extend_from_slice(&VIVO_EXT_INFO_UUID);
    payload.extend_from_slice(b"vivo");
    payload.extend_from_slice(json_bytes);
    payload.extend_from_slice(&json_len.to_be_bytes());
    payload.extend_from_slice(VIVO_CAMERALBUM_MARKER);
    payload.extend_from_slice(&tail_len.to_be_bytes());
    payload.extend_from_slice(VIVO_MOTIONPHOTO_TAG);
    payload.extend_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
    payload.extend_from_slice(&VIVO_TAIL_BYTES);

    make_box(*b"uuid", &payload)
}
