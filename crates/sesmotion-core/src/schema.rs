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
#[serde(deny_unknown_fields)]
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
    /// Reusable named vector path assets (`P20-T1`).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub paths: IndexMap<String, PathAsset>,
    /// Project-wide motion feel setting (`P21-T6`: `snappy`, `bouncy`, `smooth`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feel: Option<Feel>,
    /// Active style pack id (`P22-T6`, e.g. `"pack:paper_collage"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
}

/// Project-wide motion feel setting (`P21-T6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Feel {
    /// Crisp, fast deceleration (`out_cubic` / `in_cubic`).
    Snappy,
    /// Playful overshoot (`out_back` / `in_back`).
    Bouncy,
    /// Gentle symmetric easing (`in_out_cubic`).
    Smooth,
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

/// Sub-frame motion blur configuration (`P14-T1`, off by default).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MotionBlurConfig {
    /// Whether motion blur is enabled (off by default).
    #[serde(default)]
    pub enabled: bool,
    /// Shutter angle in degrees (e.g. `180.0` = half-frame exposure).
    #[serde(default = "default_shutter_angle")]
    pub shutter_angle: f64,
    /// Number of sub-frame samples per frame (e.g. `4`).
    #[serde(default = "default_mb_samples")]
    pub samples: u32,
}

fn default_shutter_angle() -> f64 {
    180.0
}

fn default_mb_samples() -> u32 {
    4
}

/// Canvas configuration for a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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
    /// Optional sub-frame motion blur settings (`P14-T1`, off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_blur: Option<MotionBlurConfig>,
}

/// A single scene within a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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

/// Supported scene transitions (v1 + v3 `P21-T4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    /// Instant cut.
    Cut,
    /// Cross-fade.
    Fade,
    /// Slide transition.
    Slide,
    /// Auto-matches same-ID items across scenes and morphs them (`P21-T4`).
    #[serde(alias = "morph")]
    MatchCut,
    /// Paper layer swiping over the previous scene with a subtle edge shadow.
    PaperSwipe,
    /// Zooms through the outgoing scene into the incoming scene.
    ZoomThrough,
    /// Fast horizontal whip pan with directional motion blur.
    WhipPan,
    /// Jagged torn-paper edge reveal.
    TearReveal,
    /// Expanding geometric shape iris wipe.
    ShapeWipe,
    /// Page turn curl with crease highlight.
    PageTurn,
    /// Both scenes push together horizontally.
    Push,
    /// Brief white/cream flash cut at the midpoint.
    FlashCut,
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
    /// Keyframable vector path item (`P50`).
    Path,
    /// Raster image item.
    Image,
    /// Vector SVG item.
    Svg,
    /// Container group with child items.
    Group,
    /// Data-driven chart item (`bar`, `line`, `pie`, `donut`, `counter`, `progress_ring`) (`P12-T2`).
    Chart,
    /// GeoJSON or SVG region map item (`P12-T4`).
    Map,
    /// Video clip item (`P16-T1`).
    Video,
    /// Nested scene precomp item (`P56`).
    Precomp,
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
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
    /// Optional path-following specification (`P20-T3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_path: Option<FollowPathSpec>,
    /// Optional motion-library entry specification (`P21-T1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionSpec>,
}

/// Motion-library animation reference on an [`Animation`] (`P21-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MotionSpec {
    /// Name of the motion entry (e.g. `"pop"`, `"slide"`, `"pull_off"`).
    pub name: String,
    /// Optional parameter overrides (e.g. `{"side": "left", "distance": 200}`).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub params: IndexMap<String, serde_json::Value>,
}

/// Orientation mode when following a path (`P20-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PathOrient {
    /// Keep item's own rotation unchanged.
    #[default]
    None,
    /// Rotate item to align with the path tangent (`angle_deg + orient_offset_deg`).
    Tangent,
}

/// Loop mode for `follow_path` (`P20-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PathLoop {
    /// Play once (`0.0..=1.0`).
    #[default]
    Once,
    /// Wrap around (`0..1`, `0..1`, ...).
    Loop,
    /// Alternate forward and backward.
    PingPong,
}

/// Path-following specification on an [`Animation`] (`P20-T3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FollowPathSpec {
    /// Name of the path in `Project.paths`.
    pub path: String,
    /// Orientation mode (`none` or `tangent`).
    #[serde(default)]
    pub orient: PathOrient,
    /// Optional tangent angle offset in degrees (added when `orient == tangent`).
    #[serde(default)]
    pub orient_offset_deg: f64,
    /// Normalized arc-length offset in `0.0..=1.0`.
    #[serde(default)]
    pub offset: f64,
    /// Loop behavior (`once`, `loop`, `ping_pong`).
    #[serde(default, rename = "loop")]
    pub loop_mode: PathLoop,
    /// Number of cycles over `dur` (default `1.0`).
    #[serde(default = "default_one")]
    pub cycles: f64,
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

fn default_one() -> f64 {
    1.0
}

/// An audio clip placed on an [`AudioTrackStub`] (`P11-T1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AudioClip {
    /// Path to the source audio file (e.g. `.wav`).
    pub src: String,
    /// Timeline start time in seconds.
    #[serde(default)]
    pub start: f64,
    /// Source file offset in seconds.
    #[serde(default)]
    pub offset: f64,
    /// Optional clip duration in seconds (defaults to full source length).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
    /// Linear clip gain (`1.0` = 0 dB).
    #[serde(default = "default_one")]
    pub volume: f64,
    /// Fade-in duration in seconds.
    #[serde(default)]
    pub fade_in: f64,
    /// Fade-out duration in seconds.
    #[serde(default)]
    pub fade_out: f64,
}

/// Audio track in a [`Project`] (`P11-T1`, `P11-T5`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AudioTrackStub {
    /// Audio track identifier.
    pub id: String,
    /// Optional track role (e.g., `"music"`, `"voiceover"`, `"sfx"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Linear track volume (`1.0` = 0 dB).
    #[serde(default = "default_one")]
    pub volume: f64,
    /// Optional track ID or role under which this track ducks (`P11-T5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck_under: Option<String>,
    /// Ducking attenuation in dB (defaults to `-12.0` dB when `duck_under` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck_db: Option<f64>,
    /// Ordered audio clips on this track.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<AudioClip>,
}

/// Alias for [`AudioTrackStub`].
pub type AudioTrack = AudioTrackStub;

/// Timeline marker (`beat`, `manual`, or `word`) (`P11-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MarkerStub {
    /// Marker name (referenced via `at: "@<name>"`).
    pub name: String,
    /// Time in seconds.
    pub at: f64,
    /// Optional marker kind (`"beat"`, `"manual"`, `"word"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// Alias for [`MarkerStub`].
pub type Marker = MarkerStub;

/// Per-scene 2.5D camera (`P13-T1`, `P13-T3`, `P13-T4`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraStub {
    /// Optional zoom factor (default `1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    /// Horizontal pan in pixels (default `0.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan_x: Option<f64>,
    /// Vertical pan in pixels (default `0.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan_y: Option<f64>,
    /// Camera rotation in degrees (default `0.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
    /// Depth-of-field focus `z` plane (default `0.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_z: Option<f64>,
    /// Depth-of-field blur strength in pixels per unit `|z - focus_z|` (default `0.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dof_strength: Option<f64>,
    /// Optional camera preset (`"slow_push"`, `"drift"`, `"shake"`, `"whip_pan"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Optional path name in `Project.paths` driving camera pan (`P20-T4`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Optional easing curve for camera `path` (default `"in_out_cubic"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_ease: Option<String>,
    /// Keyframe animations attached to the camera (`pan_x`/`x`, `pan_y`/`y`, `zoom`, `rotate`, `focus_z`, `dof_strength`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anims: Vec<Animation>,
}

/// Alias for [`CameraStub`].
pub type Camera = CameraStub;

fn default_origin() -> [f64; 2] {
    [0.0, 0.0]
}

fn default_shape_size() -> f64 {
    200.0
}

fn default_cycles() -> f64 {
    3.0
}

/// A single cubic Bezier segment `(p0, p1, p2, p3)` in canvas pixels (`P20-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BezierSegment {
    /// Start point `[x, y]`.
    pub p0: [f64; 2],
    /// First control point `[x, y]`.
    pub p1: [f64; 2],
    /// Second control point `[x, y]`.
    pub p2: [f64; 2],
    /// End point `[x, y]`.
    pub p3: [f64; 2],
}

/// Built-in procedural path shapes (`P20-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NamedPathShape {
    /// Smooth single arc.
    Arc,
    /// S-shaped cubic curve.
    SCurve,
    /// Closed or figure-loop path.
    Loop,
    /// Elliptical orbit around `origin`.
    Orbit,
    /// Sharp-cornered alternating zigzag.
    Zigzag,
    /// Expanding/contracting Archimedean spiral.
    Spiral,
    /// Sinusoidal wave.
    Wave,
}

/// Reusable 2D vector path asset (`P20-T1`, `P20-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PathAsset {
    /// Multi-segment cubic Bezier path.
    Bezier {
        /// Ordered cubic Bezier segments.
        segments: Vec<BezierSegment>,
        /// Whether the path is closed back to the first point.
        #[serde(default)]
        closed: bool,
    },
    /// Piecewise-linear polyline.
    Polyline {
        /// Ordered `[x, y]` vertices in canvas pixels.
        points: Vec<[f64; 2]>,
        /// Whether the polyline is closed back to the first point.
        #[serde(default)]
        closed: bool,
    },
    /// Circular or elliptical arc.
    Arc {
        /// Center `[x, y]` in canvas pixels.
        center: [f64; 2],
        /// Horizontal (or uniform) radius in pixels.
        radius: f64,
        /// Optional vertical radius in pixels (defaults to `radius`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius_y: Option<f64>,
        /// Start angle in degrees (`0` = +X right, `90` = +Y down).
        start_deg: f64,
        /// End angle in degrees.
        end_deg: f64,
    },
    /// SVG path `d` string (`M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T`, `A`, `Z`).
    Svg {
        /// SVG path data string.
        d: String,
    },
    /// Named procedural path shape (`P20-T2`).
    Shape {
        /// Procedural shape kind.
        shape: NamedPathShape,
        /// Origin/center `[x, y]` in canvas pixels.
        #[serde(default = "default_origin")]
        origin: [f64; 2],
        /// Primary width / span in pixels.
        #[serde(default = "default_shape_size")]
        width: f64,
        /// Primary height / amplitude in pixels.
        #[serde(default = "default_shape_size")]
        height: f64,
        /// Direction (`1.0` = forward/clockwise, `-1.0` = reverse/counter-clockwise).
        #[serde(default = "default_one")]
        direction: f64,
        /// Number of cycles/turns/teeth for `zigzag`, `spiral`, `wave`, `loop`.
        #[serde(default = "default_cycles")]
        cycles: f64,
        /// Optional rotation in degrees around `origin`.
        #[serde(default)]
        rotation_deg: f64,
    },
}

/// Generate the JSON Schema for Scene schema v1 (`Project`).
#[must_use]
pub fn scene_schema_v1() -> RootSchema {
    schema_for!(Project)
}
