use std::path::PathBuf;

/// Detected media classification for an input file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    MotionPhoto,
    LivePhotoImage,
    LivePhotoVideo,
    StillImage,
    Video,
    Unknown,
}

impl MediaKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MotionPhoto => "motion_photo",
            Self::LivePhotoImage => "live_photo_image",
            Self::LivePhotoVideo => "live_photo_video",
            Self::StillImage => "still_image",
            Self::Video => "video",
            Self::Unknown => "unknown",
        }
    }
}

/// Motion Photo / embedded-video photo metadata flavor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionPhotoVersion {
    V1,
    LegacyMicroVideo,
    SamsungMotionPhotoData,
    HuaweiLive,
    VivoLive,
    TrailingMp4Fallback,
}

impl MotionPhotoVersion {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::V1 => "v1",
            Self::LegacyMicroVideo => "legacy_micro_video",
            Self::SamsungMotionPhotoData => "samsung_motion_photo_data",
            Self::HuaweiLive => "huawei_live",
            Self::VivoLive => "vivo_live",
            Self::TrailingMp4Fallback => "trailing_mp4_fallback",
        }
    }
}

/// Image container format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Heic,
}

impl ImageFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Heic => "heic",
        }
    }
}

/// Structured inspection metadata for a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectReport {
    pub path: PathBuf,
    pub kind: MediaKind,
    pub image_format: Option<ImageFormat>,
    pub motion_version: Option<MotionPhotoVersion>,
    pub asset_id: Option<String>,
    pub video_offset: Option<u64>,
    pub video_length: Option<u64>,
    pub presentation_timestamp_us: Option<i64>,
    pub has_still_image_time: bool,
    pub file_size: u64,
}

/// Conversion mode controlling whether transcoding is permitted for incompatible formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConvertMode {
    /// Zero re-encoding; remux containers and rewrite metadata only.
    #[default]
    Lossless,
    /// Transcode only incompatible components (HEIC -> JPEG, LPCM -> AAC) while copying video streams bit-exact.
    Compat,
}

/// Options controlling conversion behavior.
#[derive(Debug, Clone, Default)]
pub struct ConvertOptions {
    pub overwrite: bool,
    pub asset_id: Option<String>,
    pub mode: ConvertMode,
}

/// Pluggable transcoder used when `ConvertMode::Compat` encounters HEIC still images or LPCM audio.
pub trait MediaTranscoder: Send + Sync {
    /// Decode an HEIC/HEIF still image at `heic_path` and encode it as a clean JPEG byte buffer.
    fn heic_to_jpeg(&self, heic_path: &std::path::Path) -> Result<Vec<u8>, crate::error::LivmoError>;

    /// Remux an MP4 buffer copying video bit-exact and transcoding incompatible audio (e.g. LPCM) to AAC.
    fn transcode_audio_to_aac(&self, mp4_bytes: &[u8]) -> Result<Vec<u8>, crate::error::LivmoError>;
}

/// Result of converting a Motion Photo to an Apple Live Photo pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LivePhotoOutput {
    pub image_path: PathBuf,
    pub video_path: PathBuf,
    pub asset_id: String,
}

/// Result of converting an Apple Live Photo pair to a Google Motion Photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionPhotoOutput {
    pub output_path: PathBuf,
    pub video_size: u64,
    pub presentation_timestamp_us: i64,
}
