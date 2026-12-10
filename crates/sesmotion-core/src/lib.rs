//! Core types, IDs, units, colors, time, property model, and scene schema for SesMotion.

pub mod schema;

pub use schema::{
    scene_schema_v1, Anchor, Animation, AspectRatio, AudioTrackStub, CameraStub, Canvas, Item,
    ItemType, Keyframe, KeyframeTrack, MarkerStub, Project, Scene, TimingOffset, Transition,
    TransitionKind, SCHEMA_VERSION_V1,
};
