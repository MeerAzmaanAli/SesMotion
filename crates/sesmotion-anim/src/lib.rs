//! Keyframes, easing, springs, presets, stagger, and pure frame evaluation for SesMotion.

pub mod easing;
pub mod keyframes;
pub mod time;

pub use easing::{Easing, EasingError, SpringParams};
pub use keyframes::{
    evaluate_keyframe_track, interpolate_color, interpolate_number, interpolate_prop_value,
    interpolate_unit, AnimError,
};
pub use time::{frames_to_seconds, seconds_to_frames, FrameRange, TimeError};
