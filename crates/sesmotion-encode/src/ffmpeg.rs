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
    stderr_thread: Option<std::thread::JoinHandle<String>>,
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
                "-v",
                "error",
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
                "-metadata",
                "encoder=SesMotion",
                "-metadata",
                "comment=Made with SesMotion",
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
        let stderr_thread = child.stderr.take().map(|mut stderr| {
            std::thread::spawn(move || {
                let mut buf = String::new();
                let _ = std::io::Read::read_to_string(&mut stderr, &mut buf);
                buf
            })
        });

        Ok(Self {
            child,
            stdin: Some(stdin),
            stderr_thread,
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
        let mut watermarked = frame.rgba.clone();
        crate::watermark::stamp_bottom_right_watermark(self.width, self.height, &mut watermarked);
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| EncodeError::Encode("ffmpeg pipe already closed".to_owned()))?;
        if let Err(e) = stdin.write_all(&watermarked) {
            drop(self.stdin.take());
            let _ = self.child.wait();
            let stderr = self
                .stderr_thread
                .take()
                .and_then(|h| h.join().ok())
                .unwrap_or_default();
            let detail = if stderr.trim().is_empty() {
                e.to_string()
            } else {
                format!("{e} (ffmpeg stderr: {})", stderr.trim())
            };
            return Err(EncodeError::Io(format!(
                "failed writing frame to ffmpeg: {detail}"
            )));
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        drop(self.stdin.take());
        let status = self
            .child
            .wait()
            .map_err(|e| EncodeError::Io(format!("failed waiting for ffmpeg: {e}")))?;
        let stderr = self
            .stderr_thread
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        if !status.success() {
            let detail = if stderr.trim().is_empty() {
                format!("ffmpeg exited with status {status}")
            } else {
                format!("ffmpeg exited with status {status}: {}", stderr.trim())
            };
            return Err(EncodeError::Encode(detail));
        }
        Ok(())
    }
}
