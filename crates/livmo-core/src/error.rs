use std::path::PathBuf;
use thiserror::Error;

/// Errors produced by `livmo-core` operations.
#[derive(Debug, Error)]
pub enum LivmoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("invalid JPEG data: {0}")]
    InvalidJpeg(String),

    #[error("invalid HEIC data: {0}")]
    InvalidHeic(String),

    #[error("invalid EXIF data: {0}")]
    InvalidExif(String),

    #[error("invalid XMP metadata: {0}")]
    InvalidXmp(String),

    #[error("invalid MP4/QuickTime container: {0}")]
    InvalidIsobmff(String),

    #[error("no embedded Motion Photo video found in {0}")]
    MissingVideo(PathBuf),

    #[error("no paired .mov Live Photo video found for {0}")]
    MissingPair(PathBuf),

    #[error("Live Photo AssetIdentifier mismatch between image ({image_id}) and video ({video_id})")]
    AssetIdMismatch { image_id: String, video_id: String },
}
