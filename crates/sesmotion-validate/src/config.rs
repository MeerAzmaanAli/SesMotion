//! Validation configuration, severities, and per-platform safe-zone profiles (`P6-T1`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sesmotion_core::AspectRatio;

/// Severity of a [`crate::ValidationIssue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    /// Blocking issue.
    Error,
    /// Non-blocking warning.
    Warn,
    /// Informational note.
    Info,
}

/// Configurable severity level for a rule, including disabling it (`Off`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleSeverity {
    /// Report as an error.
    Error,
    /// Report as a warning.
    Warn,
    /// Report as informational.
    Info,
    /// Disable the rule completely.
    Off,
}

impl RuleSeverity {
    /// Converts to `Some(ValidationSeverity)` unless `Off`.
    #[must_use]
    pub const fn to_validation_severity(self) -> Option<ValidationSeverity> {
        match self {
            Self::Error => Some(ValidationSeverity::Error),
            Self::Warn => Some(ValidationSeverity::Warn),
            Self::Info => Some(ValidationSeverity::Info),
            Self::Off => None,
        }
    }
}

/// Identifiers for all built-in validation rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleId {
    /// Item extends outside or completely off the canvas.
    OffCanvas,
    /// Foreground item enters platform UI safe-zone margins.
    SafeZone,
    /// Sibling text items overlap significantly.
    Overlap,
    /// Text foreground/background contrast ratio is below WCAG threshold.
    Contrast,
    /// Text or shape size is below minimum readability threshold.
    MinSize,
    /// Text overflows its bounding box or canvas width.
    Overflow,
    /// Animation timing falls outside its scene duration.
    TimeOutOfScene,
    /// Scene has invalid duration, transition overlap, or dead-air timeline gap.
    TimelineGap,
    /// Image or SVG asset path does not exist on disk.
    MissingAsset,
    /// Path asset geometry or reference lint (`P20-T6`).
    PathGeometry,
    /// Motion variety, rhythm, and choreography lint (`P21-T7`, `P21-T8`).
    MotionRhythm,
    /// Style pack consistency lint (`P22-T6`: `W_PACK_*`).
    PackConsistency,
}

/// Target platform profile controlling safe zones and readability thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlatformProfile {
    /// Generic canvas margins (4% on all sides).
    #[default]
    Default,
    /// Vertical 9:16 social reels (Reels/TikTok/Shorts) with top/bottom UI safe zones.
    Reels,
    /// 16:9 widescreen YouTube/desktop video.
    YouTube,
    /// 1:1 square feed post.
    Square,
    /// 4:5 portrait feed post.
    InstagramFeed,
}

impl PlatformProfile {
    /// Chooses the default platform profile for a given [`AspectRatio`].
    #[must_use]
    pub const fn for_aspect_ratio(ratio: AspectRatio) -> Self {
        match ratio {
            AspectRatio::R9x16 => Self::Reels,
            AspectRatio::R16x9 => Self::YouTube,
            AspectRatio::R1x1 => Self::Square,
            AspectRatio::R4x5 => Self::InstagramFeed,
        }
    }

    /// Returns safe-zone margins as fractions of canvas width/height.
    #[must_use]
    pub const fn safe_zone(self) -> SafeZoneMargins {
        match self {
            Self::Default => SafeZoneMargins {
                top_frac: 0.04,
                bottom_frac: 0.04,
                left_frac: 0.04,
                right_frac: 0.04,
            },
            Self::Reels => SafeZoneMargins {
                top_frac: 0.12,
                bottom_frac: 0.18,
                left_frac: 0.05,
                right_frac: 0.08,
            },
            Self::YouTube => SafeZoneMargins {
                top_frac: 0.05,
                bottom_frac: 0.05,
                left_frac: 0.05,
                right_frac: 0.05,
            },
            Self::Square | Self::InstagramFeed => SafeZoneMargins {
                top_frac: 0.05,
                bottom_frac: 0.06,
                left_frac: 0.05,
                right_frac: 0.05,
            },
        }
    }
}

/// Safe-zone inset fractions (`0.0..0.5`) from each canvas edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SafeZoneMargins {
    /// Top margin fraction of canvas height.
    pub top_frac: f64,
    /// Bottom margin fraction of canvas height.
    pub bottom_frac: f64,
    /// Left margin fraction of canvas width.
    pub left_frac: f64,
    /// Right margin fraction of canvas width.
    pub right_frac: f64,
}

/// Complete configuration for running [`crate::validate_project`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// Active platform profile.
    pub platform: PlatformProfile,
    /// Safe-zone margins.
    pub safe_zone: SafeZoneMargins,
    /// Minimum readable text size in pixels.
    pub min_text_size_px: f64,
    /// Minimum visible shape dimension in pixels.
    pub min_shape_size_px: f64,
    /// Minimum WCAG contrast ratio for normal text (`< 24px`).
    pub min_contrast_normal: f64,
    /// Minimum WCAG contrast ratio for large text (`>= 24px`).
    pub min_contrast_large: f64,
    /// Maximum tolerated dead-air gap in seconds when a scene has animations but no static items.
    pub max_timeline_gap_s: f64,
    /// Per-rule severity overrides.
    pub rule_overrides: IndexMap<RuleId, RuleSeverity>,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self::for_platform(PlatformProfile::Default)
    }
}

impl ValidationConfig {
    /// Builds a [`ValidationConfig`] tuned for `platform`.
    #[must_use]
    pub fn for_platform(platform: PlatformProfile) -> Self {
        let min_text_size_px = match platform {
            PlatformProfile::Reels => 20.0,
            PlatformProfile::Default
            | PlatformProfile::YouTube
            | PlatformProfile::Square
            | PlatformProfile::InstagramFeed => 16.0,
        };
        Self {
            platform,
            safe_zone: platform.safe_zone(),
            min_text_size_px,
            min_shape_size_px: 2.0,
            min_contrast_normal: 4.5,
            min_contrast_large: 3.0,
            max_timeline_gap_s: 2.0,
            rule_overrides: IndexMap::new(),
        }
    }

    /// Returns the effective severity for `rule`, or `None` if disabled via `RuleSeverity::Off`.
    #[must_use]
    pub fn severity_for(
        &self,
        rule: RuleId,
        default: ValidationSeverity,
    ) -> Option<ValidationSeverity> {
        match self.rule_overrides.get(&rule) {
            Some(override_sev) => override_sev.to_validation_severity(),
            None => Some(default),
        }
    }
}
