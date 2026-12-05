use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use livmo_core::{LivmoError, MediaTranscoder};

use crate::i18n::{self, Lang};

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// CLI transcoder backed by `ffmpeg` in `PATH`.
///
/// Invoked only when `--compat` (`-c`) encounters an HEIC still image or LPCM audio.
pub struct FfmpegTranscoder {
    pub lang: Lang,
}

impl MediaTranscoder for FfmpegTranscoder {
    fn heic_to_jpeg(&self, heic_path: &Path) -> Result<Vec<u8>, LivmoError> {
        if has_heic_gainmap_marker(heic_path) {
            match self.lang {
                Lang::Zh => eprintln!(
                    "警告: {} 包含 HDR 高动态光影信息，通过 ffmpeg 转码后将退回普通亮度（SDR）",
                    heic_path.display()
                ),
                Lang::En => eprintln!(
                    "warning: {} contains HDR brightness data, which falls back to standard brightness (SDR) when transcoded via ffmpeg",
                    heic_path.display()
                ),
            }
        }
        let out_jpg = TempFile(unique_temp_path("heic2jpg", "jpg"));
        let status = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(heic_path)
            .args(["-frames:v", "1", "-q:v", "2", "-f", "image2", "-vcodec", "mjpeg"])
            .arg(&out_jpg.0)
            .output()
            .map_err(|e| map_spawn_err(e, self.lang))?;

        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr);
            return Err(LivmoError::UnsupportedFormat(format!(
                "ffmpeg HEIC->JPEG transcode failed: {}",
                stderr.trim()
            )));
        }

        Ok(fs::read(&out_jpg.0)?)
    }

    fn transcode_audio_to_aac(&self, mp4_bytes: &[u8]) -> Result<Vec<u8>, LivmoError> {
        let in_mp4 = TempFile(unique_temp_path("lpcm_in", "mp4"));
        let out_mp4 = TempFile(unique_temp_path("aac_out", "mp4"));
        fs::write(&in_mp4.0, mp4_bytes)?;

        let status = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(&in_mp4.0)
            .args([
                "-map",
                "0:v",
                "-map",
                "0:a?",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-movflags",
                "+faststart",
            ])
            .arg(&out_mp4.0)
            .output()
            .map_err(|e| map_spawn_err(e, self.lang))?;

        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr);
            return Err(LivmoError::UnsupportedFormat(format!(
                "ffmpeg audio->AAC transcode failed: {}",
                stderr.trim()
            )));
        }

        Ok(fs::read(&out_mp4.0)?)
    }
}

fn map_spawn_err(err: std::io::Error, lang: Lang) -> LivmoError {
    if err.kind() == std::io::ErrorKind::NotFound {
        LivmoError::UnsupportedFormat(i18n::msg_ffmpeg_not_found(lang).into())
    } else {
        LivmoError::Io(err)
    }
}

fn unique_temp_path(tag: &str, ext: &str) -> PathBuf {
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "livmo_{tag}_{}_{}_{seq}.{ext}",
        std::process::id(),
        nanos
    ))
}

fn has_heic_gainmap_marker(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut buf = vec![0u8; 256 * 1024];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    let slice = &buf[..n];
    slice.windows(10).any(|w| w == b"hdrgainmap") || slice.windows(4).any(|w| w == b"tmap")
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
