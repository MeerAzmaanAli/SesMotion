//! Frame sink trait, FFmpeg pipe encoder, PNG sequence, and GIF export for SesMotion.

pub mod audio;
pub mod cache;
pub mod ffmpeg;
pub mod hardening;
pub mod pipeline;
pub mod presets;
pub mod sequences;
pub mod watermark;

pub use audio::{
    compute_beat_markers_from_wav, detect_beat_markers, media_has_audio_stream, mix_audio_tracks,
    mux_audio_into_mp4, read_audio_mono, read_wav_mono, write_wav_mono, DEFAULT_SAMPLE_RATE,
};
pub use cache::{export_project_cached, scene_content_hash, FrameCache, SceneCacheKey};
pub use ffmpeg::{check_ffmpeg, DoctorReport, FfmpegPipeSink};
pub use hardening::{
    compute_cache_fingerprint, ffmpeg_color_tags_bt709, normalize_even_dimensions,
    resample_linear_mono, validate_image_bytes, validate_resource_limits, CacheKeyInput,
    ImageFormatKind, ResourceLimits,
};
pub use pipeline::{
    export_project, fnv1a_64, render_project_frame, resolve_background, ExportProgress, ExportStats,
};
pub use presets::{PlatformPreset, QualityPreset, QualitySettings};
pub use sequences::{GifSink, PngSequenceSink};

use image::{ImageBuffer, ImageFormat, Rgba};
use sesmotion_render::FrameBuffer;
use std::fmt;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// Errors returned by frame encoders and sinks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    /// Frame dimensions or byte length are invalid.
    InvalidFrame(String),
    /// Filesystem I/O failure.
    Io(String),
    /// Image or video encoding failure.
    Encode(String),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrame(msg) => write!(f, "invalid frame: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::Encode(msg) => write!(f, "encode error: {msg}"),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Destination sink that receives rendered frames in order.
pub trait FrameSink {
    /// Writes a single rendered [`FrameBuffer`] to the sink.
    ///
    /// # Errors
    /// Returns [`EncodeError`] if encoding or writing fails.
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError>;

    /// Finalizes the sink and flushes any buffered output.
    ///
    /// # Errors
    /// Returns [`EncodeError`] if finalization fails.
    fn finish(&mut self) -> Result<(), EncodeError>;
}

/// Encodes a [`FrameBuffer`] into PNG bytes.
///
/// # Errors
/// Returns [`EncodeError`] if the frame buffer size mismatches or PNG encoding fails.
pub fn encode_png_bytes(frame: &FrameBuffer) -> Result<Vec<u8>, EncodeError> {
    let expected_len = (frame.width as usize)
        .checked_mul(frame.height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| EncodeError::InvalidFrame("frame dimensions overflow".to_owned()))?;
    if frame.rgba.len() != expected_len || frame.width == 0 || frame.height == 0 {
        return Err(EncodeError::InvalidFrame(format!(
            "expected {expected_len} RGBA bytes for {}x{}, got {}",
            frame.width,
            frame.height,
            frame.rgba.len()
        )));
    }

    let img: ImageBuffer<Rgba<u8>, _> =
        ImageBuffer::from_raw(frame.width, frame.height, frame.rgba.as_slice()).ok_or_else(
            || EncodeError::InvalidFrame("failed to construct RGBA image buffer".to_owned()),
        )?;
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| EncodeError::Encode(format!("PNG encode failed: {e}")))?;
    Ok(out)
}

/// Exports a single [`FrameBuffer`] to a PNG file on disk.
///
/// # Errors
/// Returns [`EncodeError`] if encoding or file writing fails.
pub fn export_png_file(frame: &FrameBuffer, path: &Path) -> Result<(), EncodeError> {
    let bytes = encode_png_bytes(frame)?;
    std::fs::write(path, bytes)
        .map_err(|e| EncodeError::Io(format!("failed to write '{}': {e}", path.display())))
}

/// [`FrameSink`] that writes a single frame to a PNG file.
#[derive(Debug, Clone)]
pub struct SinglePngSink {
    path: PathBuf,
    written: bool,
}

impl SinglePngSink {
    /// Creates a new [`SinglePngSink`] writing to `path`.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            written: false,
        }
    }
}

impl FrameSink for SinglePngSink {
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError> {
        export_png_file(frame, &self.path)?;
        self.written = true;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        if !self.written {
            return Err(EncodeError::InvalidFrame(
                "no frame written to SinglePngSink".to_owned(),
            ));
        }
        Ok(())
    }
}
