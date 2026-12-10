//! Pure frame evaluation: `evaluate(scene, fps, registry, frame, subframe)`.

use crate::camera::{evaluate_camera, ResolvedCamera};
use crate::easing::Easing;
use crate::keyframes::{evaluate_keyframe_track, AnimError};
use crate::time::{seconds_to_frames, FrameRange, TimeError};
use indexmap::IndexMap;
use serde_json::{json, Value};
use sesmotion_core::{
    Anchor, Animation, Color, Item, ItemRegistry, MarkerStub, PropError, PropValue, Scene,
    SceneTree, TimingOffset, Unit,
};

/// Result of evaluating a [`Scene`] at a specific `(frame, subframe)`.
#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedScene {
    /// Scene identifier.
    pub scene_id: String,
    /// Integer frame index.
    pub frame: u64,
    /// Sub-frame fraction in `0.0..1.0`.
    pub subframe: f64,
    /// Evaluated item tree with animated `props` applied.
    pub tree: SceneTree,
    /// Resolved typed properties per item ID.
    pub props_by_id: IndexMap<String, IndexMap<String, PropValue>>,
    /// Resolved per-scene 2.5D camera (`P13-T1`).
    pub camera: Option<ResolvedCamera>,
}

/// Purely evaluates `scene` at `(frame, subframe)` using `fps` and `registry`.
///
/// # Errors
/// Returns [`AnimError`] on invalid `fps`/`subframe`, out-of-scene animation timing,
/// invalid properties, or unknown presets/easings.
pub fn evaluate(
    scene: &Scene,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
) -> Result<EvaluatedScene, AnimError> {
    evaluate_with_markers(scene, fps, registry, frame, subframe, &[], 0.0)
}

/// Purely evaluates `scene` at `(frame, subframe)` with timeline `markers` and `scene_offset_s`.
///
/// # Errors
/// Returns [`AnimError`] on invalid `fps`/`subframe`, out-of-scene animation timing,
/// invalid properties, or unknown presets/easings.
pub fn evaluate_with_markers(
    scene: &Scene,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
) -> Result<EvaluatedScene, AnimError> {
    if fps == 0 {
        return Err(AnimError::Time(TimeError::InvalidFps(fps)));
    }
    if !subframe.is_finite() || !(0.0..1.0).contains(&subframe) {
        return Err(AnimError::Time(TimeError::InvalidSubframe(subframe)));
    }

    let mut props_by_id = IndexMap::new();
    let evaluated_items = evaluate_items_slice(
        &scene.items,
        scene.duration,
        fps,
        registry,
        frame,
        subframe,
        0.0,
        markers,
        scene_offset_s,
        &mut props_by_id,
    )?;

    let tree = SceneTree::from_items(&evaluated_items).map_err(|e| {
        AnimError::IncompatibleInterpolation {
            prop: "scene".to_owned(),
            detail: e.to_string(),
        }
    })?;

    let total_frames = seconds_to_frames(scene.duration, fps)?.max(1);
    let progress = (((frame as f64) + subframe) / (total_frames as f64)).clamp(0.0, 1.0);
    let camera = evaluate_camera(scene.camera.as_ref(), progress);

    Ok(EvaluatedScene {
        scene_id: scene.id.clone(),
        frame,
        subframe,
        tree,
        props_by_id,
        camera,
    })
}

#[allow(clippy::too_many_arguments)]
fn evaluate_items_slice(
    items: &[Item],
    scene_duration: f64,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    stagger_step_s: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) -> Result<Vec<Item>, AnimError> {
    let mut evaluated_items = Vec::with_capacity(items.len());
    let mut prev_start_s = 0.0_f64;
    let mut prev_end_s = 0.0_f64;

    for (idx, item) in items.iter().enumerate() {
        let extra_offset_s = (idx as f64) * stagger_step_s;
        let (eval_item, next_start, next_end) = evaluate_item_recursive(
            item,
            scene_duration,
            fps,
            registry,
            frame,
            subframe,
            extra_offset_s,
            prev_start_s,
            prev_end_s,
            markers,
            scene_offset_s,
            props_by_id,
        )?;
        prev_start_s = next_start;
        prev_end_s = next_end;
        evaluated_items.push(eval_item);
    }

    Ok(evaluated_items)
}

#[allow(clippy::too_many_arguments)]
fn evaluate_item_recursive(
    item: &Item,
    scene_duration: f64,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    extra_offset_s: f64,
    initial_prev_start_s: f64,
    initial_prev_end_s: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) -> Result<(Item, f64, f64), AnimError> {
    let mut resolved = registry.resolve_props(item.item_type, &item.props)?;
    let mut raw_props = item.props.clone();
    let specs = registry.props_for(item.item_type);

    let mut prev_start_s = initial_prev_start_s;
    let mut prev_end_s = initial_prev_end_s;
    let mut child_stagger_s = 0.0_f64;
    let follow_delay_s = match resolved.get("follow") {
        Some(PropValue::Number(v)) if *v > 0.0 => *v,
        _ => 0.0,
    };

    for anim in &item.anims {
        if let Some(stagger) = anim.stagger {
            if stagger > 0.0 {
                child_stagger_s = stagger;
            }
        }
        let (base_start_s, dur_s) =
            resolve_anim_timing(anim, prev_start_s, prev_end_s, markers, scene_offset_s)?;
        let start_s = base_start_s + extra_offset_s + follow_delay_s;
        let end_s = start_s + dur_s;
        if end_s > scene_duration + 1e-9 || start_s < -1e-9 {
            return Err(AnimError::TimeOutOfScene {
                item_id: item.id.clone(),
                end_seconds: end_s,
                scene_duration,
            });
        }
        prev_start_s = start_s;
        prev_end_s = end_s;

        if let Some(track) = &anim.track {
            let spec = specs
                .iter()
                .find(|s| s.name == track.prop.as_str())
                .ok_or_else(|| PropError::UnknownProp {
                    item_type: item.item_type,
                    prop: track.prop.clone(),
                })?;
            let start_frame = seconds_to_frames(start_s, fps)?;
            let val = evaluate_keyframe_track(track, spec.kind, fps, start_frame, frame, subframe)?;
            raw_props.insert(track.prop.clone(), prop_value_to_json(&val));
            resolved.insert(track.prop.clone(), val);
        } else if let Some(preset_name) = &anim.preset {
            let range = FrameRange::from_seconds(start_s, dur_s, fps)?;
            let raw_t = range.progress(frame, subframe)?;
            let ease = match &anim.ease {
                Some(name) => Easing::parse(name)?,
                None => Easing::OutCubic,
            };
            let eased_t = ease.sample(raw_t);
            crate::presets::apply_preset(preset_name, eased_t, &mut resolved, &mut raw_props)?;
        }
    }

    props_by_id.insert(item.id.clone(), resolved);

    let children = evaluate_items_slice(
        &item.children,
        scene_duration,
        fps,
        registry,
        frame,
        subframe,
        child_stagger_s,
        markers,
        scene_offset_s,
        props_by_id,
    )?;

    Ok((
        Item {
            id: item.id.clone(),
            item_type: item.item_type,
            props: raw_props,
            z: item.z,
            pivot: item.pivot,
            anims: Vec::new(),
            children,
        },
        prev_start_s,
        prev_end_s,
    ))
}

fn resolve_anim_timing(
    anim: &Animation,
    prev_start_s: f64,
    prev_end_s: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
) -> Result<(f64, f64), AnimError> {
    let dur_s = anim.dur.unwrap_or(0.5);
    if !dur_s.is_finite() || dur_s < 0.0 {
        return Err(AnimError::Time(TimeError::NegativeOrNonFiniteSeconds(
            dur_s,
        )));
    }
    let start_s = match &anim.at {
        None => 0.0,
        Some(TimingOffset::Seconds(s)) => *s,
        Some(TimingOffset::Relative(kw)) => {
            let trimmed = kw.trim();
            match trimmed {
                "after_previous" => prev_end_s,
                "with_previous" => prev_start_s,
                other => {
                    if let Some(marker_name) = other.strip_prefix('@') {
                        markers
                            .iter()
                            .find(|m| m.name == marker_name)
                            .map_or(0.0, |m| (m.at - scene_offset_s).max(0.0))
                    } else {
                        0.0
                    }
                }
            }
        }
    };
    if !start_s.is_finite() || start_s < 0.0 {
        return Err(AnimError::Time(TimeError::NegativeOrNonFiniteSeconds(
            start_s,
        )));
    }
    Ok((start_s, dur_s))
}

/// Converts a [`PropValue`] back into a JSON [`Value`].
#[must_use]
pub fn prop_value_to_json(val: &PropValue) -> Value {
    match val {
        PropValue::Unit(Unit::Px(px)) => json!(px),
        PropValue::Unit(Unit::Percent(pct)) => json!(format!("{pct}%")),
        PropValue::Color(Color::Rgba { r, g, b, a }) => {
            if *a == 255 {
                json!(format!("#{r:02x}{g:02x}{b:02x}"))
            } else {
                json!(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
            }
        }
        PropValue::Color(Color::Token(t)) => json!(format!("${t}")),
        PropValue::Anchor(a) => json!(anchor_to_str(*a)),
        PropValue::Number(n) => json!(n),
        PropValue::Integer(i) => json!(i),
        PropValue::Text(s) => json!(s),
        PropValue::Bool(b) => json!(b),
    }
}

fn anchor_to_str(anchor: Anchor) -> &'static str {
    match anchor {
        Anchor::TopLeft => "top_left",
        Anchor::Top => "top",
        Anchor::TopRight => "top_right",
        Anchor::Left => "left",
        Anchor::Center => "center",
        Anchor::Right => "right",
        Anchor::BottomLeft => "bottom_left",
        Anchor::Bottom => "bottom",
        Anchor::BottomRight => "bottom_right",
    }
}
