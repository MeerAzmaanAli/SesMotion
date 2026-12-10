//! FFmpeg pipe encoder (H.264, `yuv420p`) and `sesmotion doctor` diagnostics.

use crate::{EncodeError, FrameSink};
use sesmotion_render::FrameBuffer;
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

/// Result of checking local FFmpeg availability (`sesmotion doctor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// Whether `ffmpeg` is executable on `PATH`.
    pub ffmpeg_found: bool,
    /// First line of `ffmpeg -version`, if found.
    pub version_line: Option<String>,
    /// Install guidance when `ffmpeg` is missing.
    pub guidance: Option<String>,
}

/// Checks whether `ffmpeg` is installed and runnable on `PATH`.
#[must_use]
pub fn check_ffmpeg() -> DoctorReport {
    match Command::new("ffmpeg").arg("-version").output() {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let version_line = stdout.lines().next().map(str::to_owned);
            DoctorReport {
                ffmpeg_found: true,
                version_line,
                guidance: None,
            }
        }
        _ => DoctorReport {
            ffmpeg_found: false,
            version_line: None,
            guidance: Some(
                "FFmpeg was not found on PATH. Install FFmpeg (e.g. `winget install Gyan.FFmpeg`, `brew install ffmpeg`, or `apt install ffmpeg`) and retry."
                    .to_owned(),
            ),
        },
    }
}

/// [`FrameSink`] that pipes raw RGBA frames to `ffmpeg` for H.264 MP4 encoding.
pub struct FfmpegPipeSink {
    child: Child,
    stdin: Option<ChildStdin>,
    width: u32,
    height: u32,
}

impl FfmpegPipeSink {
    /// Spawns `ffmpeg` configured to encode `width`x`height` at `fps` to `output_path`.
    ///
    /// # Errors
    /// Returns [`EncodeError::Io`] if `ffmpeg` cannot be spawned or stdin cannot be opened.
    pub fn spawn(
        output_path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        crf: u8,
        preset: &str,
    ) -> Result<Self, EncodeError> {
        let size_arg = format!("{width}x{height}");
        let fps_arg = fps.to_string();
        let crf_arg = crf.to_string();

        let mut child = Command::new("ffmpeg")
            .args([
                "-y",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
                "-video_size",
                &size_arg,
                "-framerate",
                &fps_arg,
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                &crf_arg,
                "-preset",
                preset,
                "-movflags",
                "+faststart",
            ])
            .arg(output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| EncodeError::Io(format!("failed to spawn ffmpeg: {e}")))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| EncodeError::Io("failed to open ffmpeg stdin".to_owned()))?;

        Ok(Self {
            child,
            stdin: Some(stdin),
            width,
            height,
        })
    }
}

impl FrameSink for FfmpegPipeSink {
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError> {
        if frame.width != self.width || frame.height != self.height {
            return Err(EncodeError::InvalidFrame(format!(
                "expected {}x{} frame, got {}x{}",
                self.width, self.height, frame.width, frame.height
            )));
        }
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| EncodeError::Encode("ffmpeg pipe already closed".to_owned()))?;
        stdin
            .write_all(&frame.rgba)
            .map_err(|e| EncodeError::Io(format!("failed writing frame to ffmpeg: {e}")))
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        drop(self.stdin.take());
        let status = self
            .child
            .wait()
            .map_err(|e| EncodeError::Io(format!("failed waiting for ffmpeg: {e}")))?;
        if !status.success() {
            return Err(EncodeError::Encode(format!(
                "ffmpeg exited with status {status}"
            )));
        }
        Ok(())
    }
}
