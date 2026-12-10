//! Core types, IDs, units, colors, time, property model, and scene schema for SesMotion.

pub mod schema;
pub mod tree;

pub use schema::{
    scene_schema_v1, Anchor, Animation, AspectRatio, AudioTrackStub, CameraStub, Canvas, Item,
    ItemType, Keyframe, KeyframeTrack, MarkerStub, Project, Scene, TimingOffset, Transition,
    TransitionKind, SCHEMA_VERSION_V1,
};
pub use tree::{is_valid_snake_case, ItemIndex, ItemNode, SceneTree, TreeError};
