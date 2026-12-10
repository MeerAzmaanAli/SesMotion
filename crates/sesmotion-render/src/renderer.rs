//! Renderer trait and RGBA framebuffer output.

use crate::display_list::DisplayList;
use std::fmt;

/// Rendered RGBA8 frame buffer (row-major, 4 bytes per pixel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuffer {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Straight RGBA8 pixel bytes (`width * height * 4`).
    pub rgba: Vec<u8>,
}

/// Errors returned by a [`Renderer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    /// Canvas dimensions are zero or overflow buffer size.
    InvalidDimensions {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
    },
    /// Renderer does not support a requested feature.
    Unsupported(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(f, "invalid frame dimensions {width}x{height}")
            }
            Self::Unsupported(msg) => write!(f, "unsupported render operation: {msg}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Backend-agnostic rasterizer interface.
pub trait Renderer {
    /// Rasterizes a [`DisplayList`] into a [`FrameBuffer`].
    ///
    /// # Errors
    /// Returns [`RenderError`] if dimensions are invalid or rasterization fails.
    fn render(&self, list: &DisplayList) -> Result<FrameBuffer, RenderError>;
}
