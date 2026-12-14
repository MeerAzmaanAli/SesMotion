//! PNG image sequence and animated GIF export sinks.

use crate::{export_png_file, EncodeError, FrameSink};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, ImageBuffer, Rgba};
use sesmotion_render::FrameBuffer;
use std::fs::File;
use std::path::PathBuf;

/// [`FrameSink`] that writes frames as `frame_000001.png`, `frame_000002.png`, ...
#[derive(Debug, Clone)]
pub struct PngSequenceSink {
    dir: PathBuf,
    counter: u64,
}

impl PngSequenceSink {
    /// Creates a [`PngSequenceSink`] targeting `dir` (created on first write).
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, counter: 0 }
    }

    /// Returns the number of frames written so far.
    #[must_use]
    pub const fn frames_written(&self) -> u64 {
        self.counter
    }
}

impl FrameSink for PngSequenceSink {
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError> {
        if self.counter == 0 {
            std::fs::create_dir_all(&self.dir).map_err(|e| {
                EncodeError::Io(format!("failed to create '{}': {e}", self.dir.display()))
            })?;
        }
        self.counter += 1;
        let filename = format!("frame_{:06}.png", self.counter);
        export_png_file(frame, &self.dir.join(filename))
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        if self.counter == 0 {
            return Err(EncodeError::InvalidFrame(
                "no frames written to PngSequenceSink".to_owned(),
            ));
        }
        Ok(())
    }
}

/// [`FrameSink`] that writes an animated GIF using `image::codecs::gif::GifEncoder`.
pub struct GifSink {
    encoder: Option<GifEncoder<File>>,
    fps: u32,
    delay_acc_ms: f64,
    frames_written: u64,
}

impl GifSink {
    /// Creates a new [`GifSink`] writing to `output_path` at `fps` (looping infinitely if `loop_forever`).
    ///
    /// # Errors
    /// Returns [`EncodeError::Io`] or [`EncodeError::Encode`] if the file cannot be created or configured.
    pub fn create(
        output_path: &std::path::Path,
        fps: u32,
        loop_forever: bool,
    ) -> Result<Self, EncodeError> {
        let file = File::create(output_path).map_err(|e| {
            EncodeError::Io(format!("failed to create '{}': {e}", output_path.display()))
        })?;
        let mut encoder = GifEncoder::new(file);
        if loop_forever {
            encoder
                .set_repeat(Repeat::Infinite)
                .map_err(|e| EncodeError::Encode(format!("GIF repeat failed: {e}")))?;
        }
        Ok(Self {
            encoder: Some(encoder),
            fps: fps.max(1),
            delay_acc_ms: 0.0,
            frames_written: 0,
        })
    }
}

impl FrameSink for GifSink {
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError> {
        let mut rgba = frame.rgba.clone();
        crate::watermark::stamp_bottom_right_watermark(frame.width, frame.height, &mut rgba);
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(frame.width, frame.height, rgba).ok_or_else(|| {
                EncodeError::InvalidFrame("invalid RGBA buffer for GIF frame".to_owned())
            })?;
        self.delay_acc_ms += 1000.0 / f64::from(self.fps);
        let cs = (self.delay_acc_ms / 10.0).round().max(1.0) as u32;
        let delay_ms = cs * 10;
        self.delay_acc_ms -= f64::from(delay_ms);
        let gif_frame = Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(delay_ms, 1));
        let enc = self
            .encoder
            .as_mut()
            .ok_or_else(|| EncodeError::Encode("GIF encoder already finished".to_owned()))?;
        enc.encode_frame(gif_frame)
            .map_err(|e| EncodeError::Encode(format!("GIF frame encode failed: {e}")))?;
        self.frames_written += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        drop(self.encoder.take());
        if self.frames_written == 0 {
            return Err(EncodeError::InvalidFrame(
                "no frames written to GifSink".to_owned(),
            ));
        }
        Ok(())
    }
}
