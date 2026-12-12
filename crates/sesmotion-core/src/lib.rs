//! Core types, IDs, units, colors, time, property model, and scene schema for SesMotion.

pub mod data;
pub mod error;
pub mod io;
pub mod props;
pub mod schema;
pub mod tree;

pub use data::{fnv1a_64_bytes, load_data_source, parse_csv_str, parse_json_data_str, DataTable};
pub use error::StructuredError;
pub use io::{
    load_project_file, load_project_str, migrate_project_value, save_project_file, save_project_str,
};
pub use props::{
    parse_anchor, Color, ItemRegistry, PropError, PropKind, PropSpec, PropValue, Unit,
};
pub use schema::{
    scene_schema_v1, Anchor, Animation, AspectRatio, AudioClip, AudioTrack, AudioTrackStub,
    BezierSegment, Camera, CameraStub, Canvas, Feel, FollowPathSpec, Item, ItemType, Keyframe,
    KeyframeTrack, Marker, MarkerStub, MotionBlurConfig, MotionSpec, NamedPathShape, PathAsset,
    PathLoop, PathOrient, Project, Scene, TimingOffset, Transition, TransitionKind,
    SCHEMA_VERSION_V1,
};
pub use tree::{is_valid_snake_case, ItemIndex, ItemNode, SceneTree, TreeError};
