//! Keyframes, easing, springs, presets, stagger, and pure frame evaluation for SesMotion.

pub mod camera;
pub mod captions;
pub mod easing;
pub mod eval;
pub mod keyframes;
pub mod paths;
pub mod presets;
pub mod time;
pub mod timeline;

pub use camera::{evaluate_camera, project_depth_25d, ResolvedCamera, CAMERA_PRESET_NAMES};
pub use captions::{
    build_caption_items, parse_srt_word_timings, parse_word_timings_json, CaptionStyle,
    WordTimestamp,
};
pub use easing::{Easing, EasingError, SpringParams};
pub use eval::{evaluate, evaluate_with_markers, prop_value_to_json, EvaluatedScene};
pub use keyframes::{
    evaluate_keyframe_track, interpolate_color, interpolate_number, interpolate_prop_value,
    interpolate_unit, AnimError,
};
pub use paths::{apply_loop, LoopMode, MotionPath};
pub use presets::{apply_preset, KINETIC_PRESET_NAMES, PRESET_NAMES};
pub use time::{frames_to_seconds, seconds_to_frames, FrameRange, TimeError};
pub use timeline::{evaluate_project, total_project_frames, TimelineSample};
