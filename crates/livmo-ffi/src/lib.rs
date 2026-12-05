use std::path::Path;

use livmo_core::{
    ConvertMode, ConvertOptions, ImageFormat, LivmoError, MediaKind, MediaTranscoder,
    MotionPhotoOutput, MotionPhotoVersion, extract_motion_video as core_extract_motion_video,
    find_live_photo_video_pair, inspect_path, live_to_motion_with_transcoder,
    motion_to_live_with_transcoder, to_huawei_live_with_transcoder, to_vivo_live_with_transcoder,
};

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FfiError {
    #[error("{0}")]
    Message(String),
}

impl From<LivmoError> for FfiError {
    fn from(err: LivmoError) -> Self {
        Self::Message(err.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMediaKind {
    MotionPhoto,
    LivePhotoImage,
    LivePhotoVideo,
    StillImage,
    Video,
    Unknown,
}

impl From<MediaKind> for FfiMediaKind {
    fn from(k: MediaKind) -> Self {
        match k {
            MediaKind::MotionPhoto => Self::MotionPhoto,
            MediaKind::LivePhotoImage => Self::LivePhotoImage,
            MediaKind::LivePhotoVideo => Self::LivePhotoVideo,
            MediaKind::StillImage => Self::StillImage,
            MediaKind::Video => Self::Video,
            MediaKind::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiConvertMode {
    Lossless,
    Compat,
}

impl From<FfiConvertMode> for ConvertMode {
    fn from(m: FfiConvertMode) -> Self {
        match m {
            FfiConvertMode::Lossless => Self::Lossless,
            FfiConvertMode::Compat => Self::Compat,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiInspectReport {
    pub path: String,
    pub kind: FfiMediaKind,
    pub image_format: Option<String>,
    pub motion_version: Option<String>,
    pub asset_id: Option<String>,
    pub video_offset: Option<u64>,
    pub video_length: Option<u64>,
    pub presentation_timestamp_us: Option<i64>,
    pub has_still_image_time: bool,
    pub file_size: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLivePhotoOutput {
    pub image_path: String,
    pub video_path: String,
    pub asset_id: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMotionPhotoOutput {
    pub output_path: String,
    pub video_size: u64,
    pub presentation_timestamp_us: i64,
}

/// Platform transcoder callback implemented by Kotlin (Android) or Swift (iOS).
///
/// Only called in `FfiConvertMode::Compat` when an HEIC still image or LPCM audio track
/// needs selective transcoding (video stream is copied bit-exact).
#[uniffi::export(callback_interface)]
pub trait FfiTranscoder: Send + Sync {
    fn heic_to_jpeg(&self, heic_path: String) -> Result<Vec<u8>, FfiError>;
    fn transcode_audio_to_aac(&self, mp4_bytes: Vec<u8>) -> Result<Vec<u8>, FfiError>;
}

struct TranscoderAdapter(Box<dyn FfiTranscoder>);

impl MediaTranscoder for TranscoderAdapter {
    fn heic_to_jpeg(&self, heic_path: &Path) -> Result<Vec<u8>, LivmoError> {
        self.0
            .heic_to_jpeg(heic_path.display().to_string())
            .map_err(|e| LivmoError::UnsupportedFormat(e.to_string()))
    }

    fn transcode_audio_to_aac(&self, mp4_bytes: &[u8]) -> Result<Vec<u8>, LivmoError> {
        self.0
            .transcode_audio_to_aac(mp4_bytes.to_vec())
            .map_err(|e| LivmoError::UnsupportedFormat(e.to_string()))
    }
}

#[uniffi::export]
pub fn inspect_file(path: String) -> Result<FfiInspectReport, FfiError> {
    let r = inspect_path(Path::new(&path))?;
    Ok(FfiInspectReport {
        path: r.path.display().to_string(),
        kind: r.kind.into(),
        image_format: r.image_format.map(|f: ImageFormat| f.as_str().to_string()),
        motion_version: r
            .motion_version
            .map(|v: MotionPhotoVersion| v.as_str().to_string()),
        asset_id: r.asset_id,
        video_offset: r.video_offset,
        video_length: r.video_length,
        presentation_timestamp_us: r.presentation_timestamp_us,
        has_still_image_time: r.has_still_image_time,
        file_size: r.file_size,
    })
}

#[uniffi::export]
pub fn find_live_photo_pair(image_path: String) -> Option<String> {
    find_live_photo_video_pair(Path::new(&image_path)).map(|p| p.display().to_string())
}

#[uniffi::export]
pub fn extract_motion_video(input_path: String, output_path: String) -> Result<u64, FfiError> {
    Ok(core_extract_motion_video(
        Path::new(&input_path),
        Path::new(&output_path),
    )?)
}

#[uniffi::export]
pub fn convert_motion_to_live(
    input_path: String,
    output_dir: String,
    overwrite: bool,
    asset_id: Option<String>,
    mode: FfiConvertMode,
    transcoder: Option<Box<dyn FfiTranscoder>>,
) -> Result<FfiLivePhotoOutput, FfiError> {
    let opts = ConvertOptions {
        overwrite,
        asset_id,
        mode: mode.into(),
    };
    let adapter = transcoder.map(TranscoderAdapter);
    let tc_ref = adapter.as_ref().map(|a| a as &dyn MediaTranscoder);
    let out = motion_to_live_with_transcoder(Path::new(&input_path), Path::new(&output_dir), &opts, tc_ref)?;
    Ok(FfiLivePhotoOutput {
        image_path: out.image_path.display().to_string(),
        video_path: out.video_path.display().to_string(),
        asset_id: out.asset_id,
    })
}

type MotionConverter = fn(
    &Path,
    Option<&Path>,
    &Path,
    &ConvertOptions,
    Option<&dyn MediaTranscoder>,
) -> Result<MotionPhotoOutput, LivmoError>;

fn convert_motion_target(
    image_path: String,
    video_path: Option<String>,
    output_dir: String,
    overwrite: bool,
    mode: FfiConvertMode,
    transcoder: Option<Box<dyn FfiTranscoder>>,
    converter: MotionConverter,
) -> Result<FfiMotionPhotoOutput, FfiError> {
    let opts = ConvertOptions {
        overwrite,
        asset_id: None,
        mode: mode.into(),
    };
    let adapter = transcoder.map(TranscoderAdapter);
    let tc_ref = adapter.as_ref().map(|a| a as &dyn MediaTranscoder);
    let out = converter(
        Path::new(&image_path),
        video_path.as_deref().map(Path::new),
        Path::new(&output_dir),
        &opts,
        tc_ref,
    )?;
    Ok(FfiMotionPhotoOutput {
        output_path: out.output_path.display().to_string(),
        video_size: out.video_size,
        presentation_timestamp_us: out.presentation_timestamp_us,
    })
}

#[uniffi::export]
pub fn convert_live_to_motion(
    image_path: String,
    video_path: Option<String>,
    output_dir: String,
    overwrite: bool,
    mode: FfiConvertMode,
    transcoder: Option<Box<dyn FfiTranscoder>>,
) -> Result<FfiMotionPhotoOutput, FfiError> {
    convert_motion_target(
        image_path,
        video_path,
        output_dir,
        overwrite,
        mode,
        transcoder,
        live_to_motion_with_transcoder,
    )
}

#[uniffi::export]
pub fn convert_to_huawei_live(
    image_path: String,
    video_path: Option<String>,
    output_dir: String,
    overwrite: bool,
    mode: FfiConvertMode,
    transcoder: Option<Box<dyn FfiTranscoder>>,
) -> Result<FfiMotionPhotoOutput, FfiError> {
    convert_motion_target(
        image_path,
        video_path,
        output_dir,
        overwrite,
        mode,
        transcoder,
        to_huawei_live_with_transcoder,
    )
}

#[uniffi::export]
pub fn convert_to_vivo_live(
    image_path: String,
    video_path: Option<String>,
    output_dir: String,
    overwrite: bool,
    mode: FfiConvertMode,
    transcoder: Option<Box<dyn FfiTranscoder>>,
) -> Result<FfiMotionPhotoOutput, FfiError> {
    convert_motion_target(
        image_path,
        video_path,
        output_dir,
        overwrite,
        mode,
        transcoder,
        to_vivo_live_with_transcoder,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use livmo_core::isobmff::{make_box, make_full_box};
    use livmo_core::xmp::build_motion_photo_xmp;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_sample_motion_jpg() -> Vec<u8> {
        let mut ftyp_p = b"isom".to_vec();
        ftyp_p.extend_from_slice(&512u32.to_be_bytes());
        ftyp_p.extend_from_slice(b"isommp41");
        let ftyp = make_box(*b"ftyp", &ftyp_p);
        let sample = b"FFI_TEST_VIDEO_PAYLOAD_123456789";
        let mdat = make_box(*b"mdat", sample);
        let off = (ftyp.len() + 8) as u32;

        let mut mvhd_p = vec![0u8; 100];
        mvhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
        mvhd_p[96..100].copy_from_slice(&2u32.to_be_bytes());
        let mvhd = make_box(*b"mvhd", &mvhd_p);

        let mut tkhd_p = vec![0u8; 80];
        tkhd_p[8..12].copy_from_slice(&1u32.to_be_bytes());
        tkhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
        let tkhd = make_full_box(*b"tkhd", 0, 0x0F, &tkhd_p);

        let mut mdhd_p = vec![0u8; 20];
        mdhd_p[8..12].copy_from_slice(&1000u32.to_be_bytes());
        mdhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
        let mdhd = make_full_box(*b"mdhd", 0, 0, &mdhd_p);

        let mut hdlr_p = vec![0u8; 21];
        hdlr_p[4..8].copy_from_slice(b"vide");
        let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_p);

        let mut stsd_p = vec![0u8; 4];
        stsd_p[0..4].copy_from_slice(&1u32.to_be_bytes());
        stsd_p.extend_from_slice(&make_box(*b"avc1", &[0u8; 78]));
        let stsd = make_full_box(*b"stsd", 0, 0, &stsd_p);

        let stts = make_full_box(*b"stts", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 3, 0xE8]);
        let stsc = make_full_box(*b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
        let mut stsz_p = Vec::new();
        stsz_p.extend_from_slice(&(sample.len() as u32).to_be_bytes());
        stsz_p.extend_from_slice(&1u32.to_be_bytes());
        let stsz = make_full_box(*b"stsz", 0, 0, &stsz_p);
        let mut stco_p = vec![0, 0, 0, 1];
        stco_p.extend_from_slice(&off.to_be_bytes());
        let stco = make_full_box(*b"stco", 0, 0, &stco_p);

        let stbl = make_box(*b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
        let vmhd = make_full_box(*b"vmhd", 0, 1, &[0u8; 8]);
        let minf = make_box(*b"minf", &[vmhd, stbl].concat());
        let mdia = make_box(*b"mdia", &[mdhd, hdlr, minf].concat());
        let trak = make_box(*b"trak", &[tkhd, mdia].concat());
        let moov = make_box(*b"moov", &[mvhd, trak].concat());
        let mp4 = [ftyp, mdat, moov].concat();

        let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 200_000);
        let mut xmp_seg = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        xmp_seg.extend_from_slice(xmp.as_bytes());
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpg.extend_from_slice(&((xmp_seg.len() + 2) as u16).to_be_bytes());
        jpg.extend_from_slice(&xmp_seg);
        jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x11, 0xFF, 0xD9]);
        jpg.extend_from_slice(&mp4);
        jpg
    }

    #[test]
    fn ffi_inspect_and_roundtrip_work() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("livmo_ffi_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("sample.jpg");
        fs::write(&input, make_sample_motion_jpg()).unwrap();

        let rep = inspect_file(input.display().to_string()).unwrap();
        assert_eq!(rep.kind, FfiMediaKind::MotionPhoto);

        let live_dir = dir.join("live");
        let live = convert_motion_to_live(
            input.display().to_string(),
            live_dir.display().to_string(),
            true,
            None,
            FfiConvertMode::Lossless,
            None,
        )
        .unwrap();

        let pair = find_live_photo_pair(live.image_path.clone()).unwrap();
        assert_eq!(pair, live.video_path);

        let motion_dir = dir.join("motion");
        let motion = convert_live_to_motion(
            live.image_path,
            None,
            motion_dir.display().to_string(),
            true,
            FfiConvertMode::Lossless,
            None,
        )
        .unwrap();
        assert_eq!(
            inspect_file(motion.output_path).unwrap().kind,
            FfiMediaKind::MotionPhoto
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
