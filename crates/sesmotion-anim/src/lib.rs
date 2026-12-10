//! Keyframes, easing, springs, presets, stagger, and pure frame evaluation for SesMotion.

pub mod easing;
pub mod eval;
pub mod keyframes;
pub mod presets;
pub mod time;
pub mod timeline;

pub use easing::{Easing, EasingError, SpringParams};
pub use eval::{evaluate, prop_value_to_json, EvaluatedScene};
pub use keyframes::{
    evaluate_keyframe_track, interpolate_color, interpolate_number, interpolate_prop_value,
    interpolate_unit, AnimError,
};
pub use presets::{apply_preset, PRESET_NAMES};
pub use time::{frames_to_seconds, seconds_to_frames, FrameRange, TimeError};
pub use timeline::{evaluate_project, total_project_frames, TimelineSample};
