//! Core types, IDs, units, colors, time, property model, and scene schema for SesMotion.

pub mod error;
pub mod props;
pub mod schema;
pub mod tree;

pub use error::StructuredError;
pub use props::{
    parse_anchor, Color, ItemRegistry, PropError, PropKind, PropSpec, PropValue, Unit,
};
pub use schema::{
    scene_schema_v1, Anchor, Animation, AspectRatio, AudioTrackStub, CameraStub, Canvas, Item,
    ItemType, Keyframe, KeyframeTrack, MarkerStub, Project, Scene, TimingOffset, Transition,
    TransitionKind, SCHEMA_VERSION_V1,
};
pub use tree::{is_valid_snake_case, ItemIndex, ItemNode, SceneTree, TreeError};
