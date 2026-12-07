use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use uuid::Uuid;

use crate::error::LivmoError;
use crate::exif::{
    normalize_exif_orientation_to_1, read_apple_content_identifier, write_apple_content_identifier,
};
use crate::heic::{
    inspect_heic, is_heic, read_heic_exif_bytes, strip_motion_video_and_set_asset_id,
};
use crate::huawei::{build_huawei_live_trailer, parse_huawei_live_trailer};
use crate::isobmff::iter_top_level_boxes_allowing_trailer;
use crate::jpeg::{ParsedJpeg, extract_gainmap_jpeg, parse_jpeg, scan_jpeg_layout};
use crate::mov::{
    has_non_live_photo_audio, inspect_mov, mov_to_huawei_mp4, mov_to_motion_mp4,
    mov_to_motion_mp4_writer, mp4_to_live_mov_writer, strip_audio_tracks,
};
use crate::types::{
    ConvertMode, ConvertOptions, ImageFormat, InspectReport, LivePhotoOutput, MediaKind,
    MediaTranscoder, MotionPhotoOutput, MotionPhotoVersion,
};
use crate::vivo::{
    build_vivo_ext_info_box, extract_vivo_live_photo_id, has_vivo_ext_info_box,
    has_vivo_live_photo_mp4_pair,
};
use crate::xmp::{
    merge_gainmap_only_xmp, merge_motion_photo_xmp, merge_vivo_motion_photo_xmp,
    parse_motion_photo_xmp, strip_motion_photo_xmp,
};

/// Inspect a file and classify whether it is a Google Motion Photo, Apple Live Photo component, still image, or video.
pub fn inspect_path(path: &Path) -> Result<InspectReport, LivmoError> {
    let data = fs::read(path)?;
    let file_size = data.len() as u64;

    if data.starts_with(&[0xFF, 0xD8]) {
        let layout = scan_jpeg_layout(&data)?;
        let asset_id = layout.exif.and_then(read_apple_content_identifier);
        let motion_xmp = layout.xmp.and_then(parse_motion_photo_xmp);

        if let Some((video_start, video_len, version, pts_us)) =
            locate_motion_video_slices(&data, layout.xmp, layout.trailing_data)
        {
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
            presentation_timestamp_us: mov.still_image_time_us,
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

/// Extract and normalize the embedded MP4 video stream from any Motion Photo (`.jpg` or `.heic`)
/// or paired Live Photo (`.jpg`/`.heic` + `.mov`/`.mp4`) into a clean, standalone, universally
/// playable `.mp4` file (normalizing `hev1` -> `hvc1`, stripping vendor trailers, metadata tracks,
/// and 0-sample dummy tracks).
pub fn extract_motion_video(input: &Path, output_mp4: &Path) -> Result<u64, LivmoError> {
    let data = fs::read(input)?;
    let raw_slice: std::borrow::Cow<'_, [u8]> = if data.starts_with(&[0xFF, 0xD8]) {
        let layout = scan_jpeg_layout(&data)?;
        if let Some((v_start, v_len, _, _)) =
            locate_motion_video_slices(&data, layout.xmp, layout.trailing_data)
        {
            std::borrow::Cow::Borrowed(&data[v_start..v_start + v_len])
        } else if let Some(pair) = find_live_photo_video_pair(input) {
            std::borrow::Cow::Owned(fs::read(pair)?)
        } else {
            return Err(LivmoError::MissingVideo(input.to_path_buf()));
        }
    } else if is_heic(&data) {
        let heic = inspect_heic(&data)?;
        if let (Some(v_off), Some(v_len)) = (heic.trailing_video_offset, heic.trailing_video_length)
        {
            let start = v_off as usize;
            let len = v_len as usize;
            if start.checked_add(len).is_none_or(|end| end > data.len()) {
                return Err(LivmoError::MissingVideo(input.to_path_buf()));
            }
            std::borrow::Cow::Borrowed(&data[start..start + len])
        } else if let Some(pair) = find_live_photo_video_pair(input) {
            std::borrow::Cow::Owned(fs::read(pair)?)
        } else {
            return Err(LivmoError::MissingVideo(input.to_path_buf()));
        }
    } else {
        return Err(LivmoError::MissingVideo(input.to_path_buf()));
    };

    if let Some(parent) = output_mp4.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    atomic_write_file(output_mp4, |writer| {
        mov_to_motion_mp4_writer(&raw_slice, writer)
    })
}

fn prepare_mp4_for_live_mov<'a>(
    mp4_slice: &'a [u8],
    mode: ConvertMode,
    transcoder: Option<&dyn MediaTranscoder>,
) -> std::borrow::Cow<'a, [u8]> {
    if mode == ConvertMode::Compat && has_non_live_photo_audio(mp4_slice) {
        if let Some(tc) = transcoder
            && let Ok(transcoded) = tc.transcode_audio_to_aac(mp4_slice)
        {
            return std::borrow::Cow::Owned(transcoded);
        }
        if let Ok(video_only) = strip_audio_tracks(mp4_slice) {
            return std::borrow::Cow::Owned(video_only);
        }
    }
    std::borrow::Cow::Borrowed(mp4_slice)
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
    transcoder: Option<&dyn MediaTranscoder>,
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

        return build_and_write_live_pair(
            input,
            &data,
            None,
            mp4_slice,
            pts_us,
            asset_id,
            output_dir,
            opts,
            transcoder,
        );
    }

    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(LivmoError::UnsupportedFormat(format!(
            "unsupported Motion Photo input: {}",
            input.display()
        )));
    }

    let layout = scan_jpeg_layout(&data)?;
    let (video_start, video_len, _version, pts_us) =
        locate_motion_video_slices(&data, layout.xmp, layout.trailing_data)
            .ok_or_else(|| LivmoError::MissingVideo(input.to_path_buf()))?;
    let mp4_slice = &data[video_start..video_start + video_len];

    build_and_write_live_pair(
        input,
        &data,
        Some(video_start),
        mp4_slice,
        pts_us,
        asset_id,
        output_dir,
        opts,
        transcoder,
    )
}

/// Pair a still image (`JPEG`/`HEIC`) and a video (`MP4`/`MOV`) into an Apple Live Photo pair.
pub fn pair_to_live(
    image_path: &Path,
    video_path: &Path,
    output_dir: &Path,
    opts: &ConvertOptions,
) -> Result<LivePhotoOutput, LivmoError> {
    pair_to_live_with_transcoder(image_path, video_path, output_dir, opts, None)
}

/// Pair a still image (`JPEG`/`HEIC`) and a video (`MP4`/`MOV`) into an Apple Live Photo pair,
/// using `transcoder` if `opts.mode == ConvertMode::Compat` and audio transcoding is needed.
pub fn pair_to_live_with_transcoder(
    image_path: &Path,
    video_path: &Path,
    output_dir: &Path,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<LivePhotoOutput, LivmoError> {
    let img_data = fs::read(image_path)?;
    let mov_data = fs::read(video_path)?;
    let mov_info = inspect_mov(&mov_data)?;

    let asset_id = opts
        .asset_id
        .clone()
        .or_else(|| mov_info.content_identifier.clone())
        .unwrap_or_else(|| Uuid::new_v4().to_string().to_uppercase());
    let pts_us = mov_info.still_image_time_us.unwrap_or(0);

    build_and_write_live_pair(
        image_path,
        &img_data,
        None,
        &mov_data,
        pts_us,
        asset_id,
        output_dir,
        opts,
        transcoder,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_and_write_live_pair(
    image_path: &Path,
    img_data: &[u8],
    video_start: Option<usize>,
    mp4_slice: &[u8],
    pts_us: i64,
    asset_id: String,
    output_dir: &Path,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<LivePhotoOutput, LivmoError> {
    let ext = if is_heic(img_data) {
        image_path
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.eq_ignore_ascii_case("heic") || e.eq_ignore_ascii_case("heif"))
            .unwrap_or("heic")
    } else if img_data.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else {
        return Err(LivmoError::UnsupportedFormat(format!(
            "unsupported still image format for Live Photo: {}",
            image_path.display()
        )));
    };

    fs::create_dir_all(output_dir)?;
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
    let image_path_out = output_dir.join(format!("{stem}.{ext}"));
    let video_path_out = output_dir.join(format!("{stem}.mov"));

    ensure_writable(&image_path_out, opts.overwrite)?;
    ensure_writable(&video_path_out, opts.overwrite)?;

    // Write both files to same-directory temp files first; only rename into place once both succeed.
    let mut tmp_img_guard = TempFileGuard::new(temp_sibling_path(&image_path_out));
    if is_heic(img_data) {
        let still_bytes = strip_motion_video_and_set_asset_id(img_data, &asset_id)?;
        let img_file = fs::File::create(&tmp_img_guard.path)?;
        let mut img_writer = BufWriter::new(img_file);
        img_writer.write_all(&still_bytes)?;
        img_writer.flush()?;
    } else {
        let mut jpeg = parse_jpeg(img_data)?;
        let gainmap = extract_gainmap_jpeg(img_data, &jpeg, video_start);
        jpeg.trailing_data = Vec::new();

        // Update EXIF with Apple MakerNote Tag 17 and strip Motion Photo XMP (preserving Ultra HDR GainMap if present).
        let updated_exif = write_apple_content_identifier(jpeg.find_exif(), &asset_id)?;
        jpeg.set_exif(updated_exif)?;
        let next_xmp = if let Some(gm) = &gainmap {
            Some(merge_gainmap_only_xmp(jpeg.find_xmp(), gm.len() as u64))
        } else {
            jpeg.find_xmp().and_then(strip_motion_photo_xmp)
        };
        jpeg.set_xmp(next_xmp.as_deref())?;
        if let Some(gm) = &gainmap {
            jpeg.patch_mpf_offsets(gm.len());
        }
        let img_file = fs::File::create(&tmp_img_guard.path)?;
        let mut img_writer = BufWriter::new(img_file);
        jpeg.write_to(&mut img_writer, &[gainmap.as_deref().unwrap_or(&[])])?;
        img_writer.flush()?;
    }

    let prepared_mp4 = prepare_mp4_for_live_mov(mp4_slice, opts.mode, transcoder);
    let mut tmp_mov_guard = TempFileGuard::new(temp_sibling_path(&video_path_out));
    {
        let mov_file = fs::File::create(&tmp_mov_guard.path)?;
        let mut mov_writer = BufWriter::new(mov_file);
        mp4_to_live_mov_writer(&prepared_mp4, &asset_id, pts_us, &mut mov_writer)?;
        mov_writer.flush()?;
    }

    fs::rename(&tmp_img_guard.path, &image_path_out)?;
    tmp_img_guard.defuse();
    fs::rename(&tmp_mov_guard.path, &video_path_out)?;
    tmp_mov_guard.defuse();

    Ok(LivePhotoOutput {
        image_path: image_path_out,
        video_path: video_path_out,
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
    let ExtractedMedia {
        mut jpeg,
        gainmap,
        raw_video,
        pts_us,
        has_lpcm_audio,
    } = extract_still_and_video(image_path, video_path, opts, transcoder)?;

    let mut mp4_bytes = mov_to_motion_mp4(&raw_video)?;
    drop(raw_video);
    if opts.mode == ConvertMode::Compat
        && has_lpcm_audio
        && let Some(tc) = transcoder
    {
        mp4_bytes = tc.transcode_audio_to_aac(&mp4_bytes)?;
    }

    let xmp_xml = merge_motion_photo_xmp(
        jpeg.find_xmp(),
        "image/jpeg",
        mp4_bytes.len() as u64,
        pts_us,
        gainmap.as_ref().map(|g| g.len() as u64),
    );
    jpeg.set_xmp(Some(&xmp_xml))?;
    finalize_motion_photo_output(
        &mut jpeg,
        gainmap.as_deref(),
        &mp4_bytes,
        mp4_bytes.len() as u64,
        pts_us,
        image_path,
        output_dir,
        opts.overwrite,
    )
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
    let ExtractedMedia {
        mut jpeg,
        gainmap,
        raw_video,
        pts_us,
        has_lpcm_audio,
    } = extract_still_and_video(image_path, video_path, opts, transcoder)?;

    let mut mp4_bytes = mov_to_huawei_mp4(&raw_video, pts_us)?;
    drop(raw_video);
    if opts.mode == ConvertMode::Compat
        && has_lpcm_audio
        && let Some(tc) = transcoder
    {
        let transcoded = tc.transcode_audio_to_aac(&mp4_bytes)?;
        mp4_bytes = mov_to_huawei_mp4(&transcoded, pts_us)?;
    }

    // Strip any Google Motion Photo XMP so Huawei / HarmonyOS gallery reads the `LIVE_` footer cleanly,
    // while preserving GainMap XMP if present.
    let next_xmp = if let Some(gm) = &gainmap {
        Some(merge_gainmap_only_xmp(jpeg.find_xmp(), gm.len() as u64))
    } else {
        jpeg.find_xmp().and_then(strip_motion_photo_xmp)
    };
    jpeg.set_xmp(next_xmp.as_deref())?;

    let video_size = mp4_bytes.len() as u64;
    let trailer = build_huawei_live_trailer(mp4_bytes.len(), pts_us);
    mp4_bytes.extend_from_slice(&trailer);

    finalize_motion_photo_output(
        &mut jpeg,
        gainmap.as_deref(),
        &mp4_bytes,
        video_size,
        pts_us,
        image_path,
        output_dir,
        opts.overwrite,
    )
}

/// Convert an Apple Live Photo pair or any Motion Photo into a vivo-compatible Motion Photo (`.jpg`).
pub fn to_vivo_live(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
) -> Result<MotionPhotoOutput, LivmoError> {
    to_vivo_live_with_transcoder(image_path, video_path, output_dir, opts, None)
}

/// Convert an Apple Live Photo pair or any Motion Photo into a vivo-compatible Motion Photo (`.jpg`),
/// adding `VCamera` XMP tags and the trailing `vivoMediaExtInfo` `uuid` box so OriginOS / Funtouch OS
/// galleries recognize the file as a Live Photo while remaining compatible with Google Motion Photo.
pub fn to_vivo_live_with_transcoder(
    image_path: &Path,
    video_path: Option<&Path>,
    output_dir: &Path,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<MotionPhotoOutput, LivmoError> {
    let ExtractedMedia {
        mut jpeg,
        gainmap,
        raw_video,
        pts_us,
        has_lpcm_audio,
    } = extract_still_and_video(image_path, video_path, opts, transcoder)?;

    let mut mp4_bytes = mov_to_motion_mp4(&raw_video)?;
    drop(raw_video);
    if opts.mode == ConvertMode::Compat
        && has_lpcm_audio
        && let Some(tc) = transcoder
    {
        mp4_bytes = tc.transcode_audio_to_aac(&mp4_bytes)?;
    }

    let vivo_box = build_vivo_ext_info_box(pts_us);
    mp4_bytes.extend_from_slice(&vivo_box);

    let xmp_xml = merge_vivo_motion_photo_xmp(
        jpeg.find_xmp(),
        "image/jpeg",
        mp4_bytes.len() as u64,
        pts_us,
        gainmap.as_ref().map(|g| g.len() as u64),
    );
    jpeg.set_xmp(Some(&xmp_xml))?;

    finalize_motion_photo_output(
        &mut jpeg,
        gainmap.as_deref(),
        &mp4_bytes,
        mp4_bytes.len() as u64,
        pts_us,
        image_path,
        output_dir,
        opts.overwrite,
    )
}

#[allow(clippy::too_many_arguments)]
fn finalize_motion_photo_output(
    jpeg: &mut ParsedJpeg,
    gainmap: Option<&[u8]>,
    trailing_payload: &[u8],
    video_size: u64,
    pts_us: i64,
    image_path: &Path,
    output_dir: &Path,
    overwrite: bool,
) -> Result<MotionPhotoOutput, LivmoError> {
    if let Some(gm) = gainmap {
        jpeg.patch_mpf_offsets(gm.len());
    }

    fs::create_dir_all(output_dir)?;
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| LivmoError::UnsupportedFormat("invalid input filename".into()))?;
    let output_path = output_dir.join(format!("{stem}.jpg"));
    ensure_writable(&output_path, overwrite)?;

    atomic_write_file(&output_path, |writer| {
        jpeg.write_to(writer, &[gainmap.unwrap_or(&[]), trailing_payload])?;
        Ok(())
    })?;

    Ok(MotionPhotoOutput {
        output_path,
        video_size,
        presentation_timestamp_us: pts_us,
    })
}

struct ExtractedMedia {
    jpeg: ParsedJpeg,
    gainmap: Option<Vec<u8>>,
    raw_video: Vec<u8>,
    pts_us: i64,
    has_lpcm_audio: bool,
}

/// Extract a clean still JPEG, optional Ultra HDR GainMap JPEG, raw embedded/paired video bytes,
/// cover timestamp (us), and LPCM flag from either an embedded Motion Photo or an Apple Live Photo pair.
fn extract_still_and_video(
    image_path: &Path,
    video_path: Option<&Path>,
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<ExtractedMedia, LivmoError> {
    let img_data = fs::read(image_path)?;

    // 1. Single-file embedded Motion Photo / HuaweiLive input (when no explicit paired video is passed)
    if video_path.is_none() {
        if img_data.starts_with(&[0xFF, 0xD8]) {
            let mut parsed = parse_jpeg(&img_data)?;
            if let Some((v_start, v_len, _version, pts_us)) =
                locate_motion_video(&img_data, &parsed)
            {
                let gainmap = extract_gainmap_jpeg(&img_data, &parsed, Some(v_start));
                parsed.trailing_data = Vec::new();
                let mp4_slice = &img_data[v_start..v_start + v_len];
                let has_lpcm = inspect_mov(mp4_slice)
                    .map(|m| m.has_lpcm_audio)
                    .unwrap_or(false);
                return Ok(ExtractedMedia {
                    jpeg: parsed,
                    gainmap,
                    raw_video: mp4_slice.to_vec(),
                    pts_us,
                    has_lpcm_audio: has_lpcm,
                });
            }
        } else if is_heic(&img_data) {
            let heic = inspect_heic(&img_data)?;
            if let (Some(v_off), Some(v_len)) =
                (heic.trailing_video_offset, heic.trailing_video_length)
            {
                let v_off = v_off as usize;
                let v_len = v_len as usize;
                if v_off + v_len <= img_data.len() {
                    let (jpeg, gainmap) =
                        transcode_heic_still_to_jpeg(image_path, &img_data, opts, transcoder)?;
                    let mp4_slice = &img_data[v_off..v_off + v_len];
                    let has_lpcm = inspect_mov(mp4_slice)
                        .map(|m| m.has_lpcm_audio)
                        .unwrap_or(false);
                    let pts_us = heic
                        .presentation_timestamp_us
                        .or_else(|| heic.motion_xmp.map(|m| m.presentation_timestamp_us))
                        .unwrap_or(0);
                    return Ok(ExtractedMedia {
                        jpeg,
                        gainmap,
                        raw_video: mp4_slice.to_vec(),
                        pts_us,
                        has_lpcm_audio: has_lpcm,
                    });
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

    let (jpeg, gainmap, img_asset_id) = if is_heic(&img_data) {
        let heic_info = inspect_heic(&img_data)?;
        let (parsed, gm) = transcode_heic_still_to_jpeg(image_path, &img_data, opts, transcoder)?;
        (parsed, gm, heic_info.asset_id)
    } else if img_data.starts_with(&[0xFF, 0xD8]) {
        let parsed = parse_jpeg(&img_data)?;
        let gm = extract_gainmap_jpeg(&img_data, &parsed, None);
        let id = parsed.find_exif().and_then(read_apple_content_identifier);
        (parsed, gm, id)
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
    Ok(ExtractedMedia {
        jpeg,
        gainmap,
        raw_video: mov_data,
        pts_us,
        has_lpcm_audio: mov_meta.has_lpcm_audio,
    })
}

fn transcode_heic_still_to_jpeg(
    image_path: &Path,
    img_data: &[u8],
    opts: &ConvertOptions,
    transcoder: Option<&dyn MediaTranscoder>,
) -> Result<(ParsedJpeg, Option<Vec<u8>>), LivmoError> {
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
    let gainmap = extract_gainmap_jpeg(&jpg_bytes, &parsed, None);
    if parsed.find_exif().is_none()
        && let Some(ex) = orig_exif
    {
        // Transcoders that emit bare JPEGs without EXIF (Android ImageDecoder, ffmpeg) already
        // bake rotation into the decoded pixels, so reset Orientation to 1 to prevent double rotation.
        let normalized = normalize_exif_orientation_to_1(&ex).unwrap_or(ex);
        let _ = parsed.set_exif(normalized);
    }
    Ok((parsed, gainmap))
}

/// Find a paired `.mov` / `.MOV` file for `image_path` by same stem, or by matching EXIF/QuickTime `AssetIdentifier`.
pub fn find_live_photo_video_pair(image_path: &Path) -> Option<PathBuf> {
    let parent = match image_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let stem = image_path.file_stem()?.to_str()?;

    for ext in ["mov", "MOV", "Mov"] {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // Fallback: case-insensitive scan of directory entries matching `<stem>.mov` (or old vivo `<stem>.mp4`).
    let mut sibling_movs = Vec::new();
    let mut sibling_mp4s = Vec::new();
    let mut sibling_mp4_match: Option<PathBuf> = None;
    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if ext.eq_ignore_ascii_case("mov") {
                if p.file_stem().and_then(|s| s.to_str()) == Some(stem) {
                    return Some(p);
                }
                sibling_movs.push(p);
            } else if ext.eq_ignore_ascii_case("mp4") {
                if p.file_stem().and_then(|s| s.to_str()) == Some(stem)
                    && sibling_mp4_match.is_none()
                {
                    sibling_mp4_match = Some(p.clone());
                }
                sibling_mp4s.push(p);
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

    // Older vivo two-file Live Photo pair: `<stem>.jpg` + `<stem>.mp4` carrying `vivoMediaExtInfo` live_photo metadata.
    for ext in ["mp4", "MP4", "Mp4"] {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.is_file()
            && let Ok(bytes) = fs::read(&candidate)
            && has_vivo_live_photo_mp4_pair(&bytes)
        {
            return Some(candidate);
        }
    }
    if let Some(mp4) = sibling_mp4_match
        && let Ok(bytes) = fs::read(&mp4)
        && has_vivo_live_photo_mp4_pair(&bytes)
    {
        return Some(mp4);
    }

    // Fallback for renamed legacy vivo pairs: match by `com.android.camera.livephoto` ID.
    if !sibling_mp4s.is_empty()
        && let Ok(img_bytes) = fs::read(image_path)
        && let Some(img_vivo_id) = extract_vivo_live_photo_id(&img_bytes)
    {
        sibling_mp4s.sort();
        for mp4 in sibling_mp4s {
            if let Ok(bytes) = fs::read(&mp4)
                && extract_vivo_live_photo_id(&bytes).as_deref() == Some(img_vivo_id.as_str())
            {
                return Some(mp4);
            }
        }
    }

    None
}

fn read_image_asset_id(image_path: &Path) -> Option<String> {
    let data = fs::read(image_path).ok()?;
    if data.starts_with(&[0xFF, 0xD8]) {
        scan_jpeg_layout(&data)
            .ok()?
            .exif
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
    locate_motion_video_slices(data, jpeg.find_xmp(), &jpeg.trailing_data)
}

fn locate_motion_video_slices(
    data: &[u8],
    xmp: Option<&str>,
    trailing_data: &[u8],
) -> Option<(usize, usize, MotionPhotoVersion, i64)> {
    let trailing_offset = data.len().saturating_sub(trailing_data.len());

    // 1. Google Motion Photo v1 / vivo / Legacy MicroVideo XMP
    if let Some(mp) = xmp.and_then(parse_motion_photo_xmp) {
        if let Ok(len) = usize::try_from(mp.video_length)
            && len >= 12
            && data.len() >= len
        {
            let start = data.len() - len;
            if is_valid_mp4_start(&data[start..]) {
                let version = if mp.version == MotionPhotoVersion::V1
                    && has_vivo_ext_info_box(&data[start..start + len])
                {
                    MotionPhotoVersion::VivoLive
                } else {
                    mp.version
                };
                return Some((start, len, version, mp.presentation_timestamp_us));
            }
        }
        // Liberal fallback if XMP length was padded slightly: search trailing_data for `ftyp`.
        if let Some(rel) = find_valid_mp4_in_slice(trailing_data) {
            let start = trailing_offset + rel;
            let version = if mp.version == MotionPhotoVersion::V1
                && has_vivo_ext_info_box(&data[start..])
            {
                MotionPhotoVersion::VivoLive
            } else {
                mp.version
            };
            return Some((
                start,
                data.len() - start,
                version,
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
    if let Some(pos) = trailing_data
        .windows(SAMSUNG_MARKER.len())
        .position(|w| w == SAMSUNG_MARKER)
    {
        let mp4_rel = pos + SAMSUNG_MARKER.len();
        if mp4_rel < trailing_data.len() && is_valid_mp4_start(&trailing_data[mp4_rel..]) {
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
    if let Some(rel) = find_valid_mp4_in_slice(trailing_data) {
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

static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

fn temp_sibling_path(dest: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let tmp_name = format!(".livmo_tmp_{}_{}_{}", std::process::id(), seq, file_name);
    match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

struct TempFileGuard {
    path: PathBuf,
    active: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, active: true }
    }

    fn defuse(&mut self) {
        self.active = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn atomic_write_file<T, F>(dest: &Path, write_fn: F) -> Result<T, LivmoError>
where
    F: FnOnce(&mut BufWriter<fs::File>) -> Result<T, LivmoError>,
{
    let mut guard = TempFileGuard::new(temp_sibling_path(dest));
    let result = {
        let file = fs::File::create(&guard.path)?;
        let mut writer = BufWriter::new(file);
        let res = write_fn(&mut writer)?;
        writer.flush()?;
        res
    };
    fs::rename(&guard.path, dest)?;
    guard.defuse();
    Ok(result)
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
