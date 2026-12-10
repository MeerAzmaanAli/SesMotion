//! Scene schema v1 types, serde serialization, and JSON Schema generation.

use indexmap::IndexMap;
use schemars::{schema::RootSchema, schema_for, JsonSchema};
use serde::{Deserialize, Serialize};

/// Current scene schema version.
pub const SCHEMA_VERSION_V1: u32 = 1;

fn default_version() -> u32 {
    SCHEMA_VERSION_V1
}

fn default_theme() -> String {
    "default_dark".to_owned()
}

/// Top-level SesMotion project document (schema v1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Project {
    /// Schema version (must be `1` for v1).
    #[serde(default = "default_version")]
    pub version: u32,
    /// Canvas dimensions, aspect ratio, frame rate, and background.
    pub canvas: Canvas,
    /// Active theme name.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Ordered list of scenes in the project.
    #[serde(default)]
    pub scenes: Vec<Scene>,
    /// Reserved for post-v1 audio tracks (Phase 11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_tracks: Vec<AudioTrackStub>,
    /// Reserved for post-v1 timeline markers (Phase 11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<MarkerStub>,
    /// Recorded custom tool versions (`tool_name` -> `version`) used in this project.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub tools: IndexMap<String, String>,
}

/// Supported v1 canvas aspect ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AspectRatio {
    /// 16:9 widescreen.
    #[serde(rename = "16:9")]
    R16x9,
    /// 9:16 vertical reel.
    #[serde(rename = "9:16")]
    R9x16,
    /// 1:1 square.
    #[serde(rename = "1:1")]
    R1x1,
    /// 4:5 portrait.
    #[serde(rename = "4:5")]
    R4x5,
}

/// Canvas configuration for a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Canvas {
    /// Target aspect ratio.
    pub ratio: AspectRatio,
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Frames per second.
    pub fps: u32,
    /// Optional background color (`#RRGGBB`, `#RRGGBBAA`, or theme token like `$bg`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

/// A single scene within a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Scene {
    /// Unique `snake_case` scene identifier.
    pub id: String,
    /// Scene duration in seconds.
    pub duration: f64,
    /// Optional transition into the next scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
    /// Reserved for post-v1 per-scene camera (Phase 13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraStub>,
    /// Ordered list of top-level items in this scene.
    #[serde(default)]
    pub items: Vec<Item>,
}

/// Transition into the next scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Transition {
    /// Transition kind (`cut`, `fade`, `slide`).
    pub kind: TransitionKind,
    /// Transition duration in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
}

/// Supported v1 scene transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    /// Instant cut.
    Cut,
    /// Cross-fade.
    Fade,
    /// Slide transition.
    Slide,
}

/// Built-in v1 item types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ItemType {
    /// Text item.
    Text,
    /// Rectangle / rounded rectangle item.
    Rect,
    /// Ellipse / circle item.
    Ellipse,
    /// Line segment item.
    Line,
    /// Raster image item.
    Image,
    /// Vector SVG item.
    Svg,
    /// Container group with child items.
    Group,
}

/// Anchor point for item positioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    /// Top-left corner.
    TopLeft,
    /// Top edge center.
    Top,
    /// Top-right corner.
    TopRight,
    /// Left edge center.
    Left,
    /// Exact center.
    Center,
    /// Right edge center.
    Right,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge center.
    Bottom,
    /// Bottom-right corner.
    BottomRight,
}

/// A scene item (leaf or group).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Item {
    /// Unique `snake_case` item identifier.
    pub id: String,
    /// Item type.
    #[serde(rename = "type")]
    pub item_type: ItemType,
    /// Item properties (ordered map for determinism).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub props: IndexMap<String, serde_json::Value>,
    /// Reserved depth coordinate for post-v1 2.5D parallax (Phase 13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    /// Reserved pivot anchor for post-v1 transform/rigging (Phase 15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Anchor>,
    /// Animations attached to this item.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anims: Vec<Animation>,
    /// Child items (for `group` items).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Item>,
}

/// Timing offset for an animation (`at` field).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum TimingOffset {
    /// Absolute offset in seconds from scene start.
    Seconds(f64),
    /// Relative timing keyword (e.g., `"after_previous"`, `"with_previous"`).
    Relative(String),
}

/// An animation entry on an item (preset or explicit keyframe track).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Animation {
    /// Preset name (e.g., `"fade_in"`, `"slide_up"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Explicit keyframe track (when not using a preset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<KeyframeTrack>,
    /// Start offset in seconds or relative keyword.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<TimingOffset>,
    /// Duration in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
    /// Easing name or `cubic_bezier(...)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ease: Option<String>,
    /// Stagger offset in seconds across siblings/children.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stagger: Option<f64>,
}

/// Explicit keyframe track targeting a single property.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeyframeTrack {
    /// Target property name (e.g., `"opacity"`, `"x"`).
    pub prop: String,
    /// Ordered keyframes.
    pub keyframes: Vec<Keyframe>,
}

/// Single keyframe in a track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Keyframe {
    /// Time in seconds relative to animation start.
    pub t: f64,
    /// Property value at this keyframe.
    pub value: serde_json::Value,
    /// Optional easing to the next keyframe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ease: Option<String>,
}

/// Reserved stub for post-v1 audio tracks (Phase 11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AudioTrackStub {
    /// Audio track identifier.
    pub id: String,
}

/// Reserved stub for post-v1 timeline markers (Phase 11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MarkerStub {
    /// Marker name.
    pub name: String,
    /// Time in seconds.
    pub at: f64,
}

/// Reserved stub for post-v1 per-scene camera (Phase 13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CameraStub {
    /// Optional zoom factor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
}

/// Generate the JSON Schema for Scene schema v1 (`Project`).
#[must_use]
pub fn scene_schema_v1() -> RootSchema {
    schema_for!(Project)
}
