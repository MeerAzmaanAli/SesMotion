//! Keyframes, easing, springs, presets, stagger, and pure frame evaluation for SesMotion.

pub mod camera;
pub mod captions;
pub mod easing;
pub mod eval;
pub mod expressions;
pub mod keyframes;
pub mod library;
pub mod paths;
pub mod presets;
pub mod rigging;
pub mod time;
pub mod timeline;
pub mod tracking;

pub use camera::{
    evaluate_camera, evaluate_camera_with_paths, project_depth_25d, ResolvedCamera,
    CAMERA_PRESET_NAMES,
};
pub use captions::{
    build_caption_items, parse_srt_word_timings, parse_word_timings_json, CaptionStyle,
    WordTimestamp,
};
pub use easing::{Easing, EasingError, SpringParams};
pub use eval::{
    evaluate, evaluate_with_markers, evaluate_with_paths, evaluate_with_paths_and_feel,
    prop_value_to_json, EvaluatedScene,
};
pub use expressions::{
    bezier_spatial_eval, eval_expr, evaluate_time_remap, expr_clamp, expr_ease, expr_linear,
    expr_loop, expr_wiggle, hermite_temporal_eval, resolve_parent_transform, seeded_noise,
    ExprContext, ExprError, Precomp, PropertyLinkGraph, TimeRemapKey, Transform2D,
};
pub use keyframes::{
    evaluate_keyframe_track, interpolate_color, interpolate_number, interpolate_prop_value,
    interpolate_unit, AnimError,
};
pub use library::{
    apply_library_motion, choreo_cascade, choreo_hold, choreo_on_beat, choreo_sequence,
    choreo_stagger, feel_easing, lookup_motion_vocabulary, MotionCategory, MotionEntry,
    MotionLibrary, MotionParamSpec, MotionVocabularyEntry,
};
pub use paths::{apply_loop, CompiledPath, LoopMode, MotionPath};
pub use presets::{apply_preset, KINETIC_PRESET_NAMES, PRESET_NAMES};
pub use rigging::{
    boil_offset, build_cutout_character_items, mouth_shape_for_word, quantize_frame_hold,
    solve_skeleton_fk, solve_two_bone_ik, Bone, Skeleton, SolvedBone,
};
pub use time::{frames_to_seconds, seconds_to_frames, FrameRange, TimeError};
pub use timeline::{evaluate_project, total_project_frames, TimelineSample};
