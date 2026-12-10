//! Frame-by-frame video decoding via FFmpeg (`P16-T1`).

use std::path::Path;
use std::process::Command;

use crate::RenderError;

/// Computes the source media timestamp in seconds for a video item at `local_time`.
#[must_use]
pub fn compute_video_source_time(
    local_time: f64,
    trim_start: f64,
    trim_end: f64,
    speed: f64,
) -> f64 {
    let safe_speed = if speed.is_finite() && speed > 0.0 {
        speed
    } else {
        1.0
    };
    let start = trim_start.max(0.0);
    let t = start + local_time.max(0.0) * safe_speed;
    if trim_end > start {
        t.min(trim_end)
    } else {
        t
    }
}

/// Decodes a single RGBA frame from `src` at `time_secs` scaled to `width x height` using FFmpeg.
pub fn decode_video_frame_ffmpeg(
    src: &Path,
    time_secs: f64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let w = width.max(1);
    let h = height.max(1);
    let expected_len = (w as usize) * (h as usize) * 4;
    let output = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-ss",
            &format!("{:.6}", time_secs.max(0.0)),
            "-i",
        ])
        .arg(src)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={w}:{h}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .map_err(|err| RenderError::Unsupported(format!("failed to spawn ffmpeg: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(RenderError::Unsupported(format!(
            "ffmpeg video decode failed: {stderr}"
        )));
    }
    if output.stdout.len() < expected_len {
        return Err(RenderError::Unsupported(format!(
            "ffmpeg returned {} bytes, expected {expected_len}",
            output.stdout.len()
        )));
    }
    Ok(output.stdout[..expected_len].to_vec())
}
