//! Draft/final quality presets and platform canvas presets for export.

use sesmotion_core::{AspectRatio, Canvas};

/// Export quality preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPreset {
    /// Fast preview quality (`0.5x` resolution, CRF 28, `ultrafast`).
    Draft,
    /// Production quality (`1.0x` resolution, CRF 18, `medium`).
    Final,
}

/// Resolved encoding parameters for a [`QualityPreset`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualitySettings {
    /// Resolution scale multiplier.
    pub resolution_scale: f64,
    /// H.264 Constant Rate Factor.
    pub crf: u8,
    /// FFmpeg x264 preset name.
    pub ffmpeg_preset: &'static str,
}

impl QualityPreset {
    /// Returns the encoding settings for this quality preset.
    #[must_use]
    pub const fn settings(self) -> QualitySettings {
        match self {
            Self::Draft => QualitySettings {
                resolution_scale: 0.5,
                crf: 28,
                ffmpeg_preset: "ultrafast",
            },
            Self::Final => QualitySettings {
                resolution_scale: 1.0,
                crf: 18,
                ffmpeg_preset: "medium",
            },
        }
    }

    /// Parses `"draft"` or `"final"`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "draft" => Some(Self::Draft),
            "final" => Some(Self::Final),
            _ => None,
        }
    }
}

/// Target social/video platform presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformPreset {
    /// Vertical 9:16 (`1080x1920` @ 30fps) — Reels, Shorts, TikTok.
    Reels,
    /// Widescreen 16:9 (`1920x1080` @ 30fps) — YouTube / Desktop.
    YouTube,
    /// Square 1:1 (`1080x1080` @ 30fps).
    Square,
    /// Portrait 4:5 (`1080x1350` @ 30fps) — Instagram Feed.
    InstagramFeed,
}

impl PlatformPreset {
    /// Builds a [`Canvas`] matching this platform preset.
    #[must_use]
    pub fn to_canvas(self, background: Option<String>) -> Canvas {
        match self {
            Self::Reels => Canvas {
                ratio: AspectRatio::R9x16,
                width: 1080,
                height: 1920,
                fps: 30,
                background,
                motion_blur: None,
            },
            Self::YouTube => Canvas {
                ratio: AspectRatio::R16x9,
                width: 1920,
                height: 1080,
                fps: 30,
                background,
                motion_blur: None,
            },
            Self::Square => Canvas {
                ratio: AspectRatio::R1x1,
                width: 1080,
                height: 1080,
                fps: 30,
                background,
                motion_blur: None,
            },
            Self::InstagramFeed => Canvas {
                ratio: AspectRatio::R4x5,
                width: 1080,
                height: 1350,
                fps: 30,
                background,
                motion_blur: None,
            },
        }
    }

    /// Parses a platform preset name (`reels`, `youtube`, `square`, `instagram_feed`).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "reels" | "shorts" | "tiktok" | "9:16" => Some(Self::Reels),
            "youtube" | "16:9" => Some(Self::YouTube),
            "square" | "1:1" => Some(Self::Square),
            "instagram_feed" | "feed" | "4:5" => Some(Self::InstagramFeed),
            _ => None,
        }
    }
}
