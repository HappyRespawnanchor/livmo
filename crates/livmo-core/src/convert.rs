use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::error::LivmoError;
use crate::exif::{read_apple_content_identifier, write_apple_content_identifier};
use crate::heic::{
    inspect_heic, is_heic, read_heic_exif_bytes, strip_motion_video_and_set_asset_id,
};
use crate::huawei::{build_huawei_live_trailer, parse_huawei_live_trailer};
use crate::isobmff::iter_top_level_boxes_allowing_trailer;
use crate::jpeg::{ParsedJpeg, parse_jpeg};
use crate::mov::{inspect_mov, mov_to_huawei_mp4, mov_to_motion_mp4, mp4_to_live_mov};
use crate::types::{
    ConvertMode, ConvertOptions, ImageFormat, InspectReport, LivePhotoOutput, MediaKind,
    MediaTranscoder, MotionPhotoOutput, MotionPhotoVersion,
};
use crate::xmp::{build_motion_photo_xmp, parse_motion_photo_xmp, strip_motion_photo_xmp};

/// Inspect a file and classify whether it is a Google Motion Photo, Apple Live Photo component, still image, or video.
pub fn inspect_path(path: &Path) -> Result<InspectReport, LivmoError> {
    let data = fs::read(path)?;
    let file_size = data.len() as u64;

    if data.starts_with(&[0xFF, 0xD8]) {
        let jpeg = parse_jpeg(&data)?;
        let asset_id = jpeg
            .find_exif()
            .and_then(read_apple_content_identifier);
        let motion_xmp = jpeg.find_xmp().and_then(parse_motion_photo_xmp);

        if let Some((video_start, video_len, version, pts_us)) = locate_motion_video(&data, &jpeg) {
            return Ok(InspectReport {
                path: path.to_path_buf(),
                kind: MediaKind::MotionPhoto,
                image_format: Some(ImageFormat::Jpeg),
                motion_version: Some(version),
                asset_id,
                video_offset: Some(video_start as u64),
                video_length: Some(video_len as u64),
                presentation_timestamp_us: Some(pts_us),
                has_still_image_time: false,
                file_size,
            });
        }

        if let Some(mp) = motion_xmp {
            return Ok(InspectReport {
                path: path.to_path_buf(),
                kind: MediaKind::StillImage,
                image_format: Some(ImageFormat::Jpeg),
                motion_version: Some(mp.version),
                asset_id,
                video_offset: None,
                video_length: Some(mp.video_length),
                presentation_timestamp_us: Some(mp.presentation_timestamp_us),
                has_still_image_time: false,
                file_size,
            });
        }

        let kind = if asset_id.is_some() {
            MediaKind::LivePhotoImage
        } else {
            MediaKind::StillImage
        };

        return Ok(InspectReport {
            path: path.to_path_buf(),
            kind,
            image_format: Some(ImageFormat::Jpeg),
            motion_version: None,
            asset_id,
            video_offset: None,
            video_length: None,
            presentation_timestamp_us: None,
            has_still_image_time: false,
            file_size,
        });
    }

    if is_heic(&data) {
        let heic = inspect_heic(&data)?;
        let kind = if heic.trailing_video_offset.is_some() {
            MediaKind::MotionPhoto
        } else if heic.asset_id.is_some() {
            MediaKind::LivePhotoImage
        } else {
            MediaKind::StillImage
        };
        return Ok(InspectReport {
            path: path.to_path_buf(),
            kind,
            image_format: Some(ImageFormat::Heic),
            motion_version: heic
                .motion_version
                .or_else(|| heic.motion_xmp.as_ref().map(|m| m.version)),
            asset_id: heic.asset_id,
            video_offset: heic.trailing_video_offset,
            video_length: heic.trailing_video_length,
            presentation_timestamp_us: heic
                .presentation_timestamp_us
                .or_else(|| heic.motion_xmp.map(|m| m.presentation_timestamp_us)),
            has_still_image_time: false,
            file_size,
        });
    }

    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let mov = inspect_mov(&data)?;
        let kind = if mov.is_quicktime
            && mov.content_identifier.is_some()
            && mov.has_still_image_time
        {
            MediaKind::LivePhotoVideo
        } else {
            MediaKind::Video
        };
        return Ok(InspectReport {
            path: path.to_path_buf(),
            kind,
            image_format: None,
            motion_version: None,
            asset_id: mov.content_identifier,
            video_offset: None,
            video_length: Some(file_size),
            presentation_timestamp_us: mov.duration_us,
            has_still_image_time: mov.has_still_image_time,
            file_size,
        });
    }

    Ok(InspectReport {
        path: path.to_path_buf(),
        kind: MediaKind::Unknown,
        image_format: None,
        motion_version: None,
        asset_id: None,
        video_offset: None,
        video_length: None,
        presentation_timestamp_us: None,
        has_still_image_time: false,
        file_size,
    })
}

/// Convert a Google Motion Photo (`.jpg` or `.heic`/`.heif`) into an Apple Live Photo pair.
pub fn motion_to_live(
    input: &Path,
    output_dir: &Path,
    opts: &ConvertOptions,
) -> Result<LivePhotoOutput, LivmoError> {
    motion_to_live_with_transcoder(input, output_dir, opts, None)
}

/// Convert a Google Motion Photo into an Apple Live Photo pair, using `transcoder` if
/// `opts.mode == ConvertMode::Compat` and transcoding is requested.
pub fn motion_to_live_with_transcoder(
    input: &Path,
    output_dir: &Path,
    opts: &ConvertOptions,
    _transcoder: Option<&dyn MediaTranscoder>,
) -> Result<LivePhotoOutput, LivmoError> {
    let data = fs::read(input)?;
    let asset_id = opts
        .asset_id
        .clone()
        .unwrap_or_else(|| Uuid::new_v4().to_string().to_uppercase());

    if is_heic(&data) {
        let heic = inspect_heic(&data)?;
        let (Some(v_off), Some(v_len)) = (heic.trailing_video_offset, heic.trailing_video_length)
        else {
            return Err(LivmoError::MissingVideo(input.to_path_buf()));
        };
        let v_off = v_off as usize;
        let v_len = v_len as usize;
        if v_off + v_len > data.len() {
            return Err(LivmoError::MissingVideo(input.to_path_buf()));
        }
        let mp4_slice = &data[v_off..v_off + v_len];
        let pts_us = heic
            .presentation_timestamp_us
            .or_else(|| heic.motion_xmp.map(|m| m.presentation_timestamp_us))
            .unwrap_or(0);

        let still_bytes = strip_motion_video_and_set_asset_id(&data, &asset_id)?;
        let mov_bytes = mp4_to_live_mov(mp4_slice, &asset_id, pts_us)?;

        fs::create_dir_all(output_dir)?;
        let stem = input
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
        let ext = input
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.eq_ignore_ascii_case("heic") || e.eq_ignore_ascii_case("heif"))
            .unwrap_or("heic");
        let image_path = output_dir.join(format!("{stem}.{ext}"));
        let video_path = output_dir.join(format!("{stem}.mov"));

        ensure_writable(&image_path, opts.overwrite)?;
        ensure_writable(&video_path, opts.overwrite)?;
        fs::write(&image_path, &still_bytes)?;
        fs::write(&video_path, &mov_bytes)?;

        return Ok(LivePhotoOutput {
            image_path,
            video_path,
            asset_id,
        });
    }

    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(LivmoError::UnsupportedFormat(format!(
            "unsupported Motion Photo input: {}",
            input.display()
        )));
    }

    let mut jpeg = parse_jpeg(&data)?;
    let (video_start, video_len, _version, pts_us) = locate_motion_video(&data, &jpeg)
        .ok_or_else(|| LivmoError::MissingVideo(input.to_path_buf()))?;
    let mp4_slice = &data[video_start..video_start + video_len];

    // Update EXIF with Apple MakerNote Tag 17 and strip Motion Photo XMP.
    let updated_exif = write_apple_content_identifier(jpeg.find_exif(), &asset_id)?;
    jpeg.set_exif(updated_exif)?;
    let stripped_xmp = jpeg.find_xmp().and_then(strip_motion_photo_xmp);
    jpeg.set_xmp(stripped_xmp.as_deref())?;

    let still_bytes = jpeg.serialize(&[]);
    let mov_bytes = mp4_to_live_mov(mp4_slice, &asset_id, pts_us)?;

    fs::create_dir_all(output_dir)?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
    let image_path = output_dir.join(format!("{stem}.jpg"));
    let video_path = output_dir.join(format!("{stem}.mov"));

    ensure_writable(&image_path, opts.overwrite)?;
    ensure_writable(&video_path, opts.overwrite)?;

    fs::write(&image_path, &still_bytes)?;
    fs::write(&video_path, &mov_bytes)?;

    Ok(LivePhotoOutput {
        image_path,
        video_path,
        asset_id,
    })
}

/// Convert an Apple Live Photo pair (`image_path` + paired `.mov`) or Huawei/HarmonyOS Live Photo
/// into a Google Motion Photo (`.jpg`).
pub fn live_to_motion(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
) -> Result<MotionPhotoOutput, LivmoError> {
    live_to_motion_with_transcoder(image_path, video_path, output_dir, opts, None)
}

/// Convert an Apple Live Photo pair or Huawei/HarmonyOS Live Photo into a Google Motion Photo (`.jpg`),
/// selectively transcoding only incompatible components (HEIC still -> JPEG, LPCM audio -> AAC)
/// when `opts.mode == ConvertMode::Compat`.
pub fn live_to_motion_with_transcoder(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<MotionPhotoOutput, LivmoError> {
    let (mut jpeg, raw_video, pts_us, has_lpcm_audio) =
        extract_still_and_video(image_path, video_path, opts, transcoder)?;

    let mut mp4_bytes = mov_to_motion_mp4(&raw_video)?;
    if opts.mode == ConvertMode::Compat
        && has_lpcm_audio
        && let Some(tc) = transcoder
    {
        mp4_bytes = tc.transcode_audio_to_aac(&mp4_bytes)?;
    }

    let xmp_xml = build_motion_photo_xmp("image/jpeg", mp4_bytes.len() as u64, pts_us);
    jpeg.set_xmp(Some(&xmp_xml))?;

    let final_bytes = jpeg.serialize(&mp4_bytes);

    fs::create_dir_all(output_dir)?;
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
    let output_path = output_dir.join(format!("{stem}.jpg"));
    ensure_writable(&output_path, opts.overwrite)?;
    fs::write(&output_path, &final_bytes)?;

    Ok(MotionPhotoOutput {
        output_path,
        video_size: mp4_bytes.len() as u64,
        presentation_timestamp_us: pts_us,
    })
}

/// Convert an Apple Live Photo pair or Google/Samsung Motion Photo into a Huawei / HarmonyOS Live Photo (`.jpg`).
pub fn to_huawei_live(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
) -> Result<MotionPhotoOutput, LivmoError> {
    to_huawei_live_with_transcoder(image_path, video_path, output_dir, opts, None)
}

/// Convert an Apple Live Photo pair or Google/Samsung Motion Photo into a Huawei / HarmonyOS Live Photo (`.jpg`),
/// writing `com.openharmony.covertime` into `moov/meta` and appending the 60-byte `v6_f2 / 0:<ms> / LIVE_<len>` footer.
pub fn to_huawei_live_with_transcoder(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<MotionPhotoOutput, LivmoError> {
    let (mut jpeg, raw_video, pts_us, has_lpcm_audio) =
        extract_still_and_video(image_path, video_path, opts, transcoder)?;

    let mut mp4_bytes = mov_to_huawei_mp4(&raw_video, pts_us)?;
    if opts.mode == ConvertMode::Compat
        && has_lpcm_audio
        && let Some(tc) = transcoder
    {
        let transcoded = tc.transcode_audio_to_aac(&mp4_bytes)?;
        mp4_bytes = mov_to_huawei_mp4(&transcoded, pts_us)?;
    }

    // Strip any Google Motion Photo XMP so Huawei / HarmonyOS gallery reads the `LIVE_` footer cleanly.
    let stripped_xmp = jpeg.find_xmp().and_then(strip_motion_photo_xmp);
    jpeg.set_xmp(stripped_xmp.as_deref())?;

    let trailer = build_huawei_live_trailer(mp4_bytes.len(), pts_us);
    let mut payload = Vec::with_capacity(mp4_bytes.len() + trailer.len());
    payload.extend_from_slice(&mp4_bytes);
    payload.extend_from_slice(&trailer);

    let final_bytes = jpeg.serialize(&payload);

    fs::create_dir_all(output_dir)?;
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
    let output_path = output_dir.join(format!("{stem}.jpg"));
    ensure_writable(&output_path, opts.overwrite)?;
    fs::write(&output_path, &final_bytes)?;

    Ok(MotionPhotoOutput {
        output_path,
        video_size: mp4_bytes.len() as u64,
        presentation_timestamp_us: pts_us,
    })
}

/// Extract a clean still JPEG, raw embedded/paired video bytes, cover timestamp (us), and LPCM flag
/// from either an embedded Motion Photo (Google/Samsung/Huawei) or an Apple Live Photo pair.
fn extract_still_and_video(
    image_path: &Path,
    video_path: Option<&Path>,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<(ParsedJpeg, Vec<u8>, i64, bool), LivmoError> {
    let img_data = fs::read(image_path)?;

    // 1. Single-file embedded Motion Photo / HuaweiLive input (when no explicit paired video is passed)
    if video_path.is_none() {
        if img_data.starts_with(&[0xFF, 0xD8]) {
            let parsed = parse_jpeg(&img_data)?;
            if let Some((v_start, v_len, _version, pts_us)) =
                locate_motion_video(&img_data, &parsed)
            {
                let mp4_slice = &img_data[v_start..v_start + v_len];
                let has_lpcm = inspect_mov(mp4_slice)
                    .map(|m| m.has_lpcm_audio)
                    .unwrap_or(false);
                return Ok((parsed, mp4_slice.to_vec(), pts_us, has_lpcm));
            }
        } else if is_heic(&img_data) {
            let heic = inspect_heic(&img_data)?;
            if let (Some(v_off), Some(v_len)) =
                (heic.trailing_video_offset, heic.trailing_video_length)
            {
                let v_off = v_off as usize;
                let v_len = v_len as usize;
                if v_off + v_len <= img_data.len() {
                    let jpeg = transcode_heic_still_to_jpeg(image_path, &img_data, opts, transcoder)?;
                    let mp4_slice = &img_data[v_off..v_off + v_len];
                    let has_lpcm = inspect_mov(mp4_slice)
                        .map(|m| m.has_lpcm_audio)
                        .unwrap_or(false);
                    let pts_us = heic
                        .presentation_timestamp_us
                        .or_else(|| heic.motion_xmp.map(|m| m.presentation_timestamp_us))
                        .unwrap_or(0);
                    return Ok((jpeg, mp4_slice.to_vec(), pts_us, has_lpcm));
                }
            }
        }
    }

    // 2. Apple Live Photo pair (`image_path` + `.mov`)
    let resolved_video = match video_path {
        Some(p) => p.to_path_buf(),
        None => find_live_photo_video_pair(image_path)
            .ok_or_else(|| LivmoError::MissingPair(image_path.to_path_buf()))?,
    };
    let mov_data = fs::read(&resolved_video)?;
    let mov_meta = inspect_mov(&mov_data)?;

    let (jpeg, img_asset_id) = if is_heic(&img_data) {
        let heic_info = inspect_heic(&img_data)?;
        let parsed = transcode_heic_still_to_jpeg(image_path, &img_data, opts, transcoder)?;
        (parsed, heic_info.asset_id)
    } else if img_data.starts_with(&[0xFF, 0xD8]) {
        let parsed = parse_jpeg(&img_data)?;
        let id = parsed.find_exif().and_then(read_apple_content_identifier);
        (parsed, id)
    } else {
        return Err(LivmoError::UnsupportedFormat(format!(
            "unsupported Live Photo still image format: {}",
            image_path.display()
        )));
    };

    if let (Some(img_id), Some(mov_id)) = (&img_asset_id, &mov_meta.content_identifier)
        && !img_id.eq_ignore_ascii_case(mov_id)
    {
        return Err(LivmoError::AssetIdMismatch {
            image_id: img_id.clone(),
            video_id: mov_id.clone(),
        });
    }

    let pts_us = mov_meta.still_image_time_us.unwrap_or(0);
    Ok((jpeg, mov_data, pts_us, mov_meta.has_lpcm_audio))
}

fn transcode_heic_still_to_jpeg(
    image_path: &Path,
    img_data: &[u8],
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<ParsedJpeg, LivmoError> {
    if opts.mode != ConvertMode::Compat {
        return Err(LivmoError::UnsupportedFormat(
            "HEIC still images require HEIC->JPEG transcoding; pass --compat (-c) to enable selective transcoding"
                .into(),
        ));
    }
    let tc = transcoder.ok_or_else(|| {
        LivmoError::UnsupportedFormat(
            "HEIC->JPEG transcoding requested (--compat) but no MediaTranscoder was provided"
                .into(),
        )
    })?;
    let orig_exif = read_heic_exif_bytes(img_data).ok().flatten();
    let jpg_bytes = tc.heic_to_jpeg(image_path)?;
    let mut parsed = parse_jpeg(&jpg_bytes)?;
    if parsed.find_exif().is_none()
        && let Some(ex) = orig_exif
    {
        let _ = parsed.set_exif(ex);
    }
    Ok(parsed)
}

/// Find a paired `.mov` / `.MOV` file for `image_path` by same stem, or by matching EXIF/QuickTime `AssetIdentifier`.
pub fn find_live_photo_video_pair(image_path: &Path) -> Option<PathBuf> {
    let parent = image_path.parent()?;
    let stem = image_path.file_stem()?.to_str()?;

    for ext in ["mov", "MOV", "Mov"] {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // Fallback: case-insensitive scan of directory entries matching `<stem>.mov`.
    let mut sibling_movs = Vec::new();
    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("mov"))
            {
                if p.file_stem().and_then(|s| s.to_str()) == Some(stem) {
                    return Some(p);
                }
                sibling_movs.push(p);
            }
        }
    }

    // Liberal fallback: match by Apple AssetIdentifier across differently-named files in same directory.
    if !sibling_movs.is_empty()
        && let Some(img_id) = read_image_asset_id(image_path)
    {
        sibling_movs.sort();
        for mov in sibling_movs {
            if let Ok(bytes) = fs::read(&mov)
                && let Ok(meta) = inspect_mov(&bytes)
                && meta
                    .content_identifier
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&img_id))
            {
                return Some(mov);
            }
        }
    }

    None
}

fn read_image_asset_id(image_path: &Path) -> Option<String> {
    let data = fs::read(image_path).ok()?;
    if data.starts_with(&[0xFF, 0xD8]) {
        parse_jpeg(&data)
            .ok()?
            .find_exif()
            .and_then(read_apple_content_identifier)
    } else if is_heic(&data) {
        inspect_heic(&data).ok()?.asset_id
    } else {
        None
    }
}

/// Locate embedded MP4 payload inside a JPEG Motion Photo (supporting Google XMP, Samsung `MotionPhoto_Data`, and raw trailing MP4).
fn locate_motion_video(
    data: &[u8],
    jpeg: &ParsedJpeg,
) -> Option<(usize, usize, MotionPhotoVersion, i64)> {
    let trailing_offset = data.len().saturating_sub(jpeg.trailing_data.len());

    // 1. Google Motion Photo v1 or Legacy MicroVideo XMP
    if let Some(mp) = jpeg.find_xmp().and_then(parse_motion_photo_xmp) {
        let len = mp.video_length as usize;
        if len >= 12 && data.len() >= len {
            let start = data.len() - len;
            if is_valid_mp4_start(&data[start..]) {
                return Some((start, len, mp.version, mp.presentation_timestamp_us));
            }
        }
        // Liberal fallback if XMP length was padded slightly: search trailing_data for `ftyp`.
        if let Some(rel) = find_valid_mp4_in_slice(&jpeg.trailing_data) {
            let start = trailing_offset + rel;
            return Some((
                start,
                data.len() - start,
                mp.version,
                mp.presentation_timestamp_us,
            ));
        }
    }

    // 2. Huawei / HarmonyOS `LIVE_` trailing footer (60B v6_f2 / 40B / 20B)
    if let Some(hw) = parse_huawei_live_trailer(data) {
        return Some((
            hw.video_offset,
            hw.video_length,
            MotionPhotoVersion::HuaweiLive,
            hw.presentation_timestamp_us,
        ));
    }

    // 3. Samsung versionless `MotionPhoto_Data` trailer without Google XMP
    const SAMSUNG_MARKER: &[u8] = b"MotionPhoto_Data";
    if let Some(pos) = jpeg
        .trailing_data
        .windows(SAMSUNG_MARKER.len())
        .position(|w| w == SAMSUNG_MARKER)
    {
        let mp4_rel = pos + SAMSUNG_MARKER.len();
        if mp4_rel < jpeg.trailing_data.len() && is_valid_mp4_start(&jpeg.trailing_data[mp4_rel..]) {
            let start = trailing_offset + mp4_rel;
            return Some((
                start,
                data.len() - start,
                MotionPhotoVersion::SamsungMotionPhotoData,
                0,
            ));
        }
    }

    // 3. Stripped-XMP raw trailing MP4 fallback
    if let Some(rel) = find_valid_mp4_in_slice(&jpeg.trailing_data) {
        let start = trailing_offset + rel;
        return Some((
            start,
            data.len() - start,
            MotionPhotoVersion::TrailingMp4Fallback,
            0,
        ));
    }

    None
}

fn is_valid_mp4_start(slice: &[u8]) -> bool {
    if slice.len() < 12 || &slice[4..8] != b"ftyp" {
        return false;
    }
    let Ok(boxes) = iter_top_level_boxes_allowing_trailer(slice) else {
        return false;
    };
    boxes.iter().any(|b| &b.box_type == b"moov") && boxes.iter().any(|b| &b.box_type == b"mdat")
}

fn find_valid_mp4_in_slice(slice: &[u8]) -> Option<usize> {
    if slice.len() < 12 {
        return None;
    }
    if is_valid_mp4_start(slice) {
        return Some(0);
    }
    for (idx, win) in slice.windows(4).enumerate() {
        if win == b"ftyp" && idx >= 4 {
            let start = idx - 4;
            if is_valid_mp4_start(&slice[start..]) {
                return Some(start);
            }
        }
    }
    None
}

fn ensure_writable(path: &Path, overwrite: bool) -> Result<(), LivmoError> {
    if path.exists() && !overwrite {
        return Err(LivmoError::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!(
                "output file already exists (pass --overwrite to replace): {}",
                path.display()
            ),
        )));
    }
    Ok(())
}
