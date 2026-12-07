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
        let ffmpeg_res = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(heic_path)
            .args(["-frames:v", "1", "-q:v", "2", "-f", "image2", "-vcodec", "mjpeg"])
            .arg(&out_jpg.0)
            .output();

        match ffmpeg_res {
            Ok(output) if output.status.success() => {
                let bytes = fs::read(&out_jpg.0)?;
                if is_likely_truncated_heif_tile(heic_path, &bytes) {
                    let _ = fs::remove_file(&out_jpg.0);
                    if let Some(fallback_bytes) = try_heic_fallback_transcoders(heic_path, &out_jpg.0) {
                        return Ok(fallback_bytes);
                    }
                    let msg = match self.lang {
                        Lang::Zh => "ffmpeg 版本过旧（< 7.1），解码 HEIC 时仅输出了单个 512x512 分块；请升级 ffmpeg 或安装 heif-convert (libheif)",
                        Lang::En => "ffmpeg (< 7.1) decoded only a single 512x512 HEIC tile; please upgrade ffmpeg (>= 7.1) or install heif-convert",
                    };
                    return Err(LivmoError::UnsupportedFormat(msg.into()));
                }
                Ok(bytes)
            }
            Ok(output) => {
                if let Some(fallback_bytes) = try_heic_fallback_transcoders(heic_path, &out_jpg.0) {
                    return Ok(fallback_bytes);
                }
                let stderr = String::from_utf8_lossy(&output.stderr);
                Err(LivmoError::UnsupportedFormat(format!(
                    "ffmpeg HEIC->JPEG transcode failed: {}",
                    stderr.trim()
                )))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if let Some(fallback_bytes) = try_heic_fallback_transcoders(heic_path, &out_jpg.0) {
                    return Ok(fallback_bytes);
                }
                Err(map_spawn_err(e, self.lang))
            }
            Err(e) => Err(map_spawn_err(e, self.lang)),
        }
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

fn try_heic_fallback_transcoders(heic_path: &Path, out_jpg: &Path) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("sips")
            .args(["-s", "format", "jpeg", "-s", "formatOptions", "95"])
            .arg(heic_path)
            .arg("--out")
            .arg(out_jpg)
            .output()
            && out.status.success()
            && let Ok(bytes) = fs::read(out_jpg)
            && !bytes.is_empty()
        {
            return Some(bytes);
        }
    }

    if let Ok(out) = Command::new("heif-convert")
        .args(["-q", "95"])
        .arg(heic_path)
        .arg(out_jpg)
        .output()
        && out.status.success()
        && let Ok(bytes) = fs::read(out_jpg)
        && !bytes.is_empty()
    {
        return Some(bytes);
    }

    None
}

fn is_likely_truncated_heif_tile(heic_path: &Path, jpeg_bytes: &[u8]) -> bool {
    let Some((jw, jh)) = read_jpeg_dimensions(jpeg_bytes) else {
        return false;
    };
    if jw > 512 || jh > 512 {
        return false;
    }
    let Some((hw, hh)) = read_heic_max_ispe(heic_path) else {
        return false;
    };
    (hw > 512 || hh > 512) && (jw == 512 || jh == 512)
}

fn read_jpeg_dimensions(jpeg: &[u8]) -> Option<(u32, u32)> {
    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2usize;
    while i + 4 <= jpeg.len() {
        if jpeg[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < jpeg.len() && jpeg[i] == 0xFF {
            i += 1;
        }
        if i >= jpeg.len() {
            break;
        }
        let marker = jpeg[i];
        i += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if matches!(marker, 0x01 | 0xD0..=0xD7) {
            continue;
        }
        if i + 2 > jpeg.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([jpeg[i], jpeg[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > jpeg.len() {
            break;
        }
        if matches!(marker, 0xC0..=0xC2) && seg_len >= 7 {
            let h = u16::from_be_bytes([jpeg[i + 3], jpeg[i + 4]]) as u32;
            let w = u16::from_be_bytes([jpeg[i + 5], jpeg[i + 6]]) as u32;
            return Some((w, h));
        }
        i += seg_len;
    }
    None
}

fn read_heic_max_ispe(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).ok()?;
    let data = &buf[..n];
    let mut max_w = 0u32;
    let mut max_h = 0u32;
    let mut pos = 0usize;
    while let Some(rel) = data[pos..].windows(4).position(|w| w == b"ispe") {
        let idx = pos + rel;
        // FullBox `ispe`: 4B type + 1B version + 3B flags + 4B width + 4B height
        if idx + 16 <= data.len() {
            let w = u32::from_be_bytes(data[idx + 8..idx + 12].try_into().ok()?);
            let h = u32::from_be_bytes(data[idx + 12..idx + 16].try_into().ok()?);
            if w <= 32768 && h <= 32768 {
                max_w = max_w.max(w);
                max_h = max_h.max(h);
            }
        }
        pos = idx + 4;
    }
    if max_w > 0 && max_h > 0 {
        Some((max_w, max_h))
    } else {
        None
    }
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
