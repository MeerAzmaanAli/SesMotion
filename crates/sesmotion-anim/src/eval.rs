//! Pure frame evaluation: `evaluate(scene, fps, registry, frame, subframe)`.

use crate::easing::Easing;
use crate::keyframes::{evaluate_keyframe_track, AnimError};
use crate::time::{seconds_to_frames, FrameRange, TimeError};
use indexmap::IndexMap;
use serde_json::{json, Value};
use sesmotion_core::{
    Anchor, Animation, Color, Item, ItemRegistry, PropError, PropValue, Scene, SceneTree,
    TimingOffset, Unit,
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
    if fps == 0 {
        return Err(AnimError::Time(TimeError::InvalidFps(fps)));
    }
    if !subframe.is_finite() || !(0.0..1.0).contains(&subframe) {
        return Err(AnimError::Time(TimeError::InvalidSubframe(subframe)));
    }

    let mut evaluated_items = Vec::with_capacity(scene.items.len());
    let mut props_by_id = IndexMap::new();

    for item in &scene.items {
        let eval_item = evaluate_item_recursive(
            item,
            scene.duration,
            fps,
            registry,
            frame,
            subframe,
            &mut props_by_id,
        )?;
        evaluated_items.push(eval_item);
    }

    let tree = SceneTree::from_items(&evaluated_items).map_err(|e| {
        AnimError::IncompatibleInterpolation {
            prop: "scene".to_owned(),
            detail: e.to_string(),
        }
    })?;

    Ok(EvaluatedScene {
        scene_id: scene.id.clone(),
        frame,
        subframe,
        tree,
        props_by_id,
    })
}

fn evaluate_item_recursive(
    item: &Item,
    scene_duration: f64,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) -> Result<Item, AnimError> {
    let mut resolved = registry.resolve_props(item.item_type, &item.props)?;
    let mut raw_props = item.props.clone();
    let specs = registry.props_for(item.item_type);

    let mut prev_end_s = 0.0_f64;
    let mut prev_start_s = 0.0_f64;

    for anim in &item.anims {
        let (start_s, dur_s) = resolve_anim_timing(anim, prev_start_s, prev_end_s)?;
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

    let mut children = Vec::with_capacity(item.children.len());
    for child in &item.children {
        children.push(evaluate_item_recursive(
            child,
            scene_duration,
            fps,
            registry,
            frame,
            subframe,
            props_by_id,
        )?);
    }

    Ok(Item {
        id: item.id.clone(),
        item_type: item.item_type,
        props: raw_props,
        z: item.z,
        pivot: item.pivot,
        anims: Vec::new(),
        children,
    })
}

fn resolve_anim_timing(
    anim: &Animation,
    prev_start_s: f64,
    prev_end_s: f64,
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
        Some(TimingOffset::Relative(kw)) => match kw.trim() {
            "after_previous" => prev_end_s,
            "with_previous" => prev_start_s,
            _ => 0.0,
        },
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
