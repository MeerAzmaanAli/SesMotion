//! Skeletons, two-bone inverse kinematics, frame holds, boil, and cut-out character rigging (`P15-T2`..`P15-T5`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sesmotion_core::{Animation, Item, ItemType, TimingOffset};

use crate::captions::WordTimestamp;

/// A single bone in a [`Skeleton`] hierarchy (`P15-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    /// Unique bone identifier.
    pub id: String,
    /// Optional parent bone ID (`None` = attached to skeleton root).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Bone length in pixels.
    pub length: f64,
    /// Local rotation angle in degrees.
    pub angle_deg: f64,
}

/// Hierarchical skeleton item (`P15-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skeleton {
    /// Root X position in pixels.
    pub root_x: f64,
    /// Root Y position in pixels.
    pub root_y: f64,
    /// Ordered bones (parents before children).
    pub bones: Vec<Bone>,
}

/// World-space `(start_x, start_y, end_x, end_y, world_angle_deg)` for a solved bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolvedBone {
    /// World X of bone start.
    pub start_x: f64,
    /// World Y of bone start.
    pub start_y: f64,
    /// World X of bone tip.
    pub end_x: f64,
    /// World Y of bone tip.
    pub end_y: f64,
    /// Cumulative world angle in degrees.
    pub world_angle_deg: f64,
}

/// Solves forward kinematics for `skeleton`, returning world positions per bone ID (`P15-T2`).
#[must_use]
pub fn solve_skeleton_fk(skeleton: &Skeleton) -> IndexMap<String, SolvedBone> {
    let mut out: IndexMap<String, SolvedBone> = IndexMap::new();
    for bone in &skeleton.bones {
        let (sx, sy, parent_angle) = match bone.parent.as_deref().and_then(|pid| out.get(pid)) {
            Some(pb) => (pb.end_x, pb.end_y, pb.world_angle_deg),
            None => (skeleton.root_x, skeleton.root_y, 0.0),
        };
        let world_angle_deg = parent_angle + bone.angle_deg;
        let rad = world_angle_deg.to_radians();
        let ex = sx + rad.cos() * bone.length;
        let ey = sy + rad.sin() * bone.length;
        out.insert(
            bone.id.clone(),
            SolvedBone {
                start_x: sx,
                start_y: sy,
                end_x: ex,
                end_y: ey,
                world_angle_deg,
            },
        );
    }
    out
}

/// Solves two-bone inverse kinematics (`P15-T3`), clamping target distance within `[|l1 - l2|, l1 + l2]`.
///
/// Returns `(angle1_deg, angle2_deg, end_x, end_y)` where `end` is guaranteed to lie within `l1 + l2` of root.
#[must_use]
pub fn solve_two_bone_ik(
    root_x: f64,
    root_y: f64,
    l1: f64,
    l2: f64,
    target_x: f64,
    target_y: f64,
    bend_sign: f64,
) -> (f64, f64, f64, f64) {
    let l1 = l1.abs().max(1e-3);
    let l2 = l2.abs().max(1e-3);
    let dx = target_x - root_x;
    let dy = target_y - root_y;
    let raw_dist = (dx * dx + dy * dy).sqrt();

    let min_reach = (l1 - l2).abs() + 1e-4;
    let max_reach = (l1 + l2) - 1e-4;
    let d = raw_dist.clamp(min_reach, max_reach.max(min_reach));

    let base_angle = dy.atan2(dx);
    let cos_a1 = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let a1_offset = cos_a1.acos() * if bend_sign >= 0.0 { 1.0 } else { -1.0 };
    let angle1 = base_angle + a1_offset;

    let cos_a2 = ((l1 * l1 + l2 * l2 - d * d) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    let interior = cos_a2.acos();
    let angle2 = (std::f64::consts::PI - interior) * if bend_sign >= 0.0 { -1.0 } else { 1.0 };

    let end_x = root_x + d * base_angle.cos();
    let end_y = root_y + d * base_angle.sin();
    (angle1.to_degrees(), angle2.to_degrees(), end_x, end_y)
}

/// Quantizes `frame` to `hold`-frame steps (e.g., `hold = 2` for animate-on-twos) (`P15-T4`).
#[must_use]
pub fn quantize_frame_hold(frame: u64, hold: u64) -> u64 {
    let h = hold.max(1);
    (frame / h) * h
}

/// Computes deterministic stop-motion boil `(dx, dy)` jitter quantized by `hold` (`P15-T4`).
#[must_use]
pub fn boil_offset(item_id: &str, frame: u64, hold: u64, amplitude: f64) -> (f64, f64) {
    if amplitude <= 0.0 {
        return (0.0, 0.0);
    }
    let q_frame = quantize_frame_hold(frame, hold);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ q_frame;
    for &b in item_id.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    let rx = (((h & 0xFFFF) as f64) / 65535.0) * 2.0 - 1.0;
    let ry = ((((h >> 16) & 0xFFFF) as f64) / 65535.0) * 2.0 - 1.0;
    (rx * amplitude, ry * amplitude)
}

/// Maps a spoken word to a cut-out mouth shape (`"open"`, `"wide"`, `"round"`, `"closed"`) (`P15-T5`).
#[must_use]
pub fn mouth_shape_for_word(word: &str) -> &'static str {
    let lower = word.to_ascii_lowercase();
    if lower.contains('o') || lower.contains('u') {
        "round"
    } else if lower.contains('a') || lower.contains('e') {
        "open"
    } else if lower.contains('i') {
        "wide"
    } else {
        "closed"
    }
}

/// Builds a cut-out character with torso, head, and swappable mouth-shape items driven by `words` (`P15-T5`).
#[must_use]
pub fn build_cutout_character_items(id_prefix: &str, words: &[WordTimestamp]) -> Vec<Item> {
    let mut items = Vec::new();

    let mut torso_props = IndexMap::new();
    torso_props.insert("x".to_owned(), json!("50%"));
    torso_props.insert("y".to_owned(), json!("62%"));
    torso_props.insert("width".to_owned(), json!(140));
    torso_props.insert("height".to_owned(), json!(220));
    torso_props.insert("fill".to_owned(), json!("$surface"));
    torso_props.insert("corner_radius".to_owned(), json!(24));
    items.push(Item {
        id: format!("{id_prefix}_torso"),
        item_type: ItemType::Rect,
        props: torso_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    });

    let mut head_props = IndexMap::new();
    head_props.insert("x".to_owned(), json!("50%"));
    head_props.insert("y".to_owned(), json!("38%"));
    head_props.insert("width".to_owned(), json!(130));
    head_props.insert("height".to_owned(), json!(130));
    head_props.insert("fill".to_owned(), json!("$fg"));
    items.push(Item {
        id: format!("{id_prefix}_head"),
        item_type: ItemType::Ellipse,
        props: head_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    });

    for (idx, w) in words.iter().enumerate() {
        let shape = mouth_shape_for_word(&w.word);
        let (mw, mh) = match shape {
            "round" => (26.0, 26.0),
            "open" => (38.0, 24.0),
            "wide" => (44.0, 14.0),
            _ => (30.0, 6.0),
        };
        let mut mp = IndexMap::new();
        mp.insert("x".to_owned(), json!("50%"));
        mp.insert("y".to_owned(), json!("41%"));
        mp.insert("width".to_owned(), json!(mw));
        mp.insert("height".to_owned(), json!(mh));
        mp.insert("fill".to_owned(), json!("$accent"));
        items.push(Item {
            id: format!("{id_prefix}_mouth_{idx}"),
            item_type: ItemType::Ellipse,
            props: mp,
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: Some("word_highlight".to_owned()),
                track: None,
                at: Some(TimingOffset::Seconds(w.start)),
                dur: Some((w.end - w.start).max(0.05)),
                ease: None,
                stagger: None,
                follow_path: None,
                motion: None,
            }],
            children: Vec::new(),
        });
    }

    items
}
