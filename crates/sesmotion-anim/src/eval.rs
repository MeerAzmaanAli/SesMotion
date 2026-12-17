//! Pure frame evaluation: `evaluate(scene, fps, registry, frame, subframe)`.

use crate::camera::{evaluate_camera_animated, ResolvedCamera};
use crate::easing::Easing;
use crate::keyframes::{evaluate_keyframe_track, AnimError};
use crate::library::{feel_easing, lookup_motion_vocabulary, MotionCategory, MotionLibrary};
use crate::paths::{apply_loop, CompiledPath, LoopMode};
use crate::time::{seconds_to_frames, FrameRange, TimeError};
use indexmap::IndexMap;
use serde_json::{json, Value};
use sesmotion_core::{
    Anchor, Animation, Color, Feel, Item, ItemRegistry, MarkerStub, PathAsset, PathLoop,
    PathOrient, PropError, PropValue, Scene, SceneTree, TimingOffset, Unit,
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
    let empty_paths = IndexMap::new();
    evaluate_with_paths(
        scene,
        fps,
        registry,
        frame,
        subframe,
        markers,
        scene_offset_s,
        &empty_paths,
    )
}

/// Purely evaluates `scene` at `(frame, subframe)` with timeline `markers`, `scene_offset_s`, and `paths`.
///
/// # Errors
/// Returns [`AnimError`] on invalid `fps`/`subframe`, out-of-scene animation timing,
/// invalid properties, or unknown presets/easings/paths.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_with_paths(
    scene: &Scene,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
    paths: &IndexMap<String, PathAsset>,
) -> Result<EvaluatedScene, AnimError> {
    evaluate_with_paths_and_feel(
        scene,
        fps,
        registry,
        frame,
        subframe,
        markers,
        scene_offset_s,
        paths,
        None,
    )
}

/// Purely evaluates `scene` at `(frame, subframe)` with `markers`, `paths`, and optional project [`Feel`] (`P21-T6`).
///
/// # Errors
/// Returns [`AnimError`] on invalid `fps`/`subframe`, out-of-scene animation timing,
/// invalid properties, or unknown presets/easings/paths.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_with_paths_and_feel(
    scene: &Scene,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
    paths: &IndexMap<String, PathAsset>,
    feel: Option<Feel>,
) -> Result<EvaluatedScene, AnimError> {
    evaluate_with_paths_feel_and_canvas(
        scene,
        fps,
        registry,
        frame,
        subframe,
        markers,
        scene_offset_s,
        paths,
        feel,
        1080.0,
        1920.0,
    )
}

/// Evaluates `scene` with paths, feel, and explicit canvas dimensions (`P47`).
///
/// # Errors
/// Returns [`AnimError`] on invalid `fps`/`subframe`, out-of-scene animation timing,
/// invalid properties, or unknown presets/easings/paths.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_with_paths_feel_and_canvas(
    scene: &Scene,
    fps: u32,
    registry: &ItemRegistry,
    frame: u64,
    subframe: f64,
    markers: &[MarkerStub],
    scene_offset_s: f64,
    paths: &IndexMap<String, PathAsset>,
    feel: Option<Feel>,
    canvas_w: f64,
    canvas_h: f64,
) -> Result<EvaluatedScene, AnimError> {
    if fps == 0 {
        return Err(AnimError::Time(TimeError::InvalidFps(fps)));
    }
    if !subframe.is_finite() || !(0.0..1.0).contains(&subframe) {
        return Err(AnimError::Time(TimeError::InvalidSubframe(subframe)));
    }

    let mut props_by_id = IndexMap::new();
    let mut compiled_paths: IndexMap<String, CompiledPath> = IndexMap::new();
    let mut evaluated_items = evaluate_items_slice(
        &scene.items,
        scene.duration,
        fps,
        registry,
        frame,
        subframe,
        0.0,
        markers,
        scene_offset_s,
        paths,
        feel,
        (canvas_w, canvas_h),
        &mut compiled_paths,
        &mut props_by_id,
    )?;

    apply_two_bone_ik_to_items(&mut evaluated_items, &mut props_by_id);

    let tree = SceneTree::from_items(&evaluated_items).map_err(|e| {
        AnimError::IncompatibleInterpolation {
            prop: "scene".to_owned(),
            detail: e.to_string(),
        }
    })?;

    let camera = evaluate_camera_animated(
        scene.camera.as_ref(),
        scene.duration,
        fps,
        frame,
        subframe,
        paths,
    )?;

    Ok(EvaluatedScene {
        scene_id: scene.id.clone(),
        frame,
        subframe,
        tree,
        props_by_id,
        camera,
    })
}

fn apply_two_bone_ik_to_items(
    items: &mut [Item],
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) {
    for item in items.iter_mut() {
        apply_two_bone_ik_to_items(&mut item.children, props_by_id);

        let Some(tx) = item.props.get("ik_target_x").and_then(Value::as_f64) else {
            continue;
        };
        let Some(ty) = item.props.get("ik_target_y").and_then(Value::as_f64) else {
            continue;
        };
        let l1 = item
            .props
            .get("ik_l1")
            .and_then(Value::as_f64)
            .unwrap_or(80.0);
        let l2 = item
            .props
            .get("ik_l2")
            .and_then(Value::as_f64)
            .unwrap_or(80.0);
        let bend = item
            .props
            .get("ik_bend")
            .and_then(Value::as_f64)
            .unwrap_or(1.0);
        let (a1_deg, a2_deg, _ex, _ey) =
            crate::rigging::solve_two_bone_ik(0.0, 0.0, l1, l2, tx, ty, bend);

        let upper_id = item
            .props
            .get("ik_upper")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let lower_id = item
            .props
            .get("ik_lower")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let upper_idx = if let Some(ref uid) = upper_id {
            item.children.iter().position(|c| &c.id == uid)
        } else if !item.children.is_empty() {
            Some(0)
        } else {
            None
        };

        let Some(u_idx) = upper_idx else {
            continue;
        };

        // Case A: Nested FK chain (group -> upper -> lower) when `ik_lower` names a child of `upper`,
        // or when the IK group has a single nested child chain (no ambiguity with artwork).
        let nested_lower_idx = if let Some(ref lid) = lower_id {
            item.children[u_idx]
                .children
                .iter()
                .position(|c| &c.id == lid)
        } else if item.children.len() == 1 && item.children[u_idx].children.len() == 1 {
            Some(0)
        } else {
            None
        };

        if let Some(l_idx) = nested_lower_idx {
            set_item_number_prop(&mut item.children[u_idx], "rotation", a1_deg, props_by_id);
            set_item_number_prop(
                &mut item.children[u_idx].children[l_idx],
                "rotation",
                a2_deg,
                props_by_id,
            );
            continue;
        }

        // Case B: Sibling limbs under group (group -> [upper, lower])
        let sibling_lower_idx = if let Some(ref lid) = lower_id {
            item.children.iter().position(|c| &c.id == lid)
        } else if item.children.len() >= 2 && u_idx == 0 {
            Some(1)
        } else {
            None
        };
        if let Some(l_idx) = sibling_lower_idx {
            if l_idx != u_idx {
                set_item_number_prop(&mut item.children[u_idx], "rotation", a1_deg, props_by_id);
                let elbow_x = l1 * a1_deg.to_radians().cos();
                let elbow_y = l1 * a1_deg.to_radians().sin();
                set_item_number_prop(
                    &mut item.children[l_idx],
                    "rotation",
                    a1_deg + a2_deg,
                    props_by_id,
                );
                set_item_number_prop(&mut item.children[l_idx], "x", elbow_x, props_by_id);
                set_item_number_prop(&mut item.children[l_idx], "y", elbow_y, props_by_id);
            }
        }
    }
}

fn set_item_number_prop(
    item: &mut Item,
    prop: &str,
    val: f64,
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) {
    item.props.insert(prop.to_owned(), serde_json::json!(val));
    props_by_id
        .entry(item.id.clone())
        .or_default()
        .insert(prop.to_owned(), PropValue::Number(val));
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
    paths: &IndexMap<String, PathAsset>,
    feel: Option<Feel>,
    canvas: (f64, f64),
    compiled_paths: &mut IndexMap<String, CompiledPath>,
    props_by_id: &mut IndexMap<String, IndexMap<String, PropValue>>,
) -> Result<Vec<Item>, AnimError> {
    let any_expr_or_link = items.iter().any(|item| {
        item.props.iter().any(|(k, v)| {
            (k.starts_with("expr_") || k == "link")
                && v.as_str().is_some_and(|s| !s.trim().is_empty())
        })
    });
    if any_expr_or_link {
        let mut graph = crate::expressions::PropertyLinkGraph::new();
        for item in items {
            for (pk, pv) in &item.props {
                if let Some(target_prop) = pk.strip_prefix("expr_") {
                    if let Some(expr_str) = pv.as_str() {
                        let node_key = format!("{}.{target_prop}", item.id);
                        for tok in expr_str
                            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                        {
                            if tok.contains('.')
                                && !tok.chars().all(|c| c.is_ascii_digit() || c == '.')
                            {
                                graph.add_link(node_key.clone(), tok);
                            }
                        }
                    }
                }
            }
            if let Some(link_spec) = item.props.get("link").and_then(serde_json::Value::as_str) {
                let link_spec = link_spec.trim();
                if !link_spec.is_empty() {
                    let (dst_prop, src_ref) = link_spec.split_once('=').map_or_else(
                        || (link_spec.rsplit('.').next().unwrap_or("x"), link_spec),
                        |(d, s)| (d.trim(), s.trim()),
                    );
                    let node_key = format!("{}.{dst_prop}", item.id);
                    graph.add_link(node_key, src_ref);
                }
            }
        }
        if let Err(err) = graph.topological_order() {
            return Err(AnimError::IncompatibleInterpolation {
                prop: "E_EXPR_CYCLE".to_owned(),
                detail: err.to_string(),
            });
        }
    }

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
            paths,
            feel,
            canvas,
            compiled_paths,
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
    paths: &IndexMap<String, PathAsset>,
    feel: Option<Feel>,
    canvas: (f64, f64),
    compiled_paths: &mut IndexMap<String, CompiledPath>,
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
        } else if let Some(fp) = &anim.follow_path {
            if !compiled_paths.contains_key(&fp.path) {
                let asset =
                    paths
                        .get(&fp.path)
                        .ok_or_else(|| AnimError::IncompatibleInterpolation {
                            prop: "follow_path".to_owned(),
                            detail: format!("E_PATH_NOT_FOUND: unknown path '{}'", fp.path),
                        })?;
                let compiled = CompiledPath::compile(asset).map_err(|detail| {
                    AnimError::IncompatibleInterpolation {
                        prop: "follow_path".to_owned(),
                        detail,
                    }
                })?;
                compiled_paths.insert(fp.path.clone(), compiled);
            }
            if let Some(compiled) = compiled_paths.get(&fp.path) {
                let range = FrameRange::from_seconds(start_s, dur_s, fps)?;
                let raw_t = range.progress(frame, subframe)?;
                let ease = match &anim.ease {
                    Some(name) => Easing::parse(name)?,
                    None => Easing::Linear,
                };
                let eased_t = ease.sample(raw_t);
                let mode = match fp.loop_mode {
                    PathLoop::Once => LoopMode::Once,
                    PathLoop::Loop => LoopMode::Loop,
                    PathLoop::PingPong => LoopMode::PingPong,
                };
                let u = apply_loop(fp.offset + eased_t * fp.cycles, mode);
                let ((px, py), (tx, ty)) = compiled.sample_with_tangent(u);
                let x_val = PropValue::Unit(Unit::Px(px));
                let y_val = PropValue::Unit(Unit::Px(py));
                raw_props.insert("x".to_owned(), prop_value_to_json(&x_val));
                raw_props.insert("y".to_owned(), prop_value_to_json(&y_val));
                resolved.insert("x".to_owned(), x_val);
                resolved.insert("y".to_owned(), y_val);
                if fp.orient == PathOrient::Tangent {
                    let angle_deg = ty.atan2(tx).to_degrees() + fp.orient_offset_deg;
                    let rot_val = PropValue::Number(angle_deg);
                    raw_props.insert("rotation".to_owned(), prop_value_to_json(&rot_val));
                    resolved.insert("rotation".to_owned(), rot_val);
                }
            }
        } else if let Some(m) = &anim.motion {
            let range = FrameRange::from_seconds(start_s, dur_s, fps)?;
            let raw_t = range.progress(frame, subframe)?;
            let lib = MotionLibrary::builtin();
            let entry = lib.get(&m.name);
            let default_ease_name = match (feel, entry) {
                (Some(f), Some(e)) => feel_easing(f, e.category),
                (Some(f), None) => feel_easing(f, MotionCategory::Entrance),
                (None, Some(e)) => e.easing.as_str(),
                (None, None) => "out_cubic",
            };
            let ease = match &anim.ease {
                Some(name) => {
                    if let Some(vocab) = lookup_motion_vocabulary(name) {
                        Easing::parse(vocab.easing)?
                    } else {
                        Easing::parse(name)?
                    }
                }
                None => Easing::parse(default_ease_name)?,
            };
            let eased_t = ease.sample(raw_t);
            crate::library::apply_library_motion_with_canvas_context(
                &m.name,
                raw_t,
                eased_t,
                &m.params,
                &mut resolved,
                &mut raw_props,
                &item.id,
                dur_s,
                canvas.0,
                canvas.1,
            )?;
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
        paths,
        feel,
        canvas,
        compiled_paths,
        props_by_id,
    )?;

    // Evaluate any `expr_<prop>` expressions (e.g. `expr_x`, `expr_rotation`, `expr_opacity`).
    let time_s = (frame as f64 + subframe) / f64::from(fps.max(1));
    if item.item_type == sesmotion_core::ItemType::Video && !raw_props.contains_key("time") {
        let pv = PropValue::Number(time_s);
        raw_props.insert("time".to_owned(), prop_value_to_json(&pv));
        if let Some(m) = props_by_id.get_mut(&item.id) {
            m.insert("time".to_owned(), pv);
        }
    }
    if item.item_type == sesmotion_core::ItemType::Group
        && raw_props
            .get("particle_count")
            .and_then(Value::as_f64)
            .is_some_and(|c| c > 0.0)
        && !raw_props.contains_key("particle_time")
    {
        let pv = PropValue::Number(time_s);
        raw_props.insert("particle_time".to_owned(), prop_value_to_json(&pv));
        if let Some(m) = props_by_id.get_mut(&item.id) {
            m.insert("particle_time".to_owned(), pv);
        }
    }
    let item_seed = item.id.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u64::from(b))
    });
    let expr_keys: Vec<(String, String)> = props_by_id
        .get(&item.id)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix("expr_").and_then(|target| match v {
                        PropValue::Text(expr_str) if !expr_str.trim().is_empty() => {
                            Some((target.to_owned(), expr_str.clone()))
                        }
                        _ => None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let link_spec_opt = match props_by_id.get(&item.id).and_then(|m| m.get("link")) {
        Some(PropValue::Text(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        _ => None,
    };
    let mut linked_values = std::collections::HashMap::new();
    if !expr_keys.is_empty() || link_spec_opt.is_some() {
        for (other_id, other_props) in props_by_id.iter() {
            for (pk, pv) in other_props {
                let num = match pv {
                    PropValue::Number(n) => Some(*n),
                    PropValue::Integer(i) => Some(*i as f64),
                    PropValue::Unit(Unit::Px(n)) => Some(*n),
                    PropValue::Unit(Unit::Percent(pct)) => {
                        let dim = if pk == "y" || pk == "height" {
                            canvas.1
                        } else {
                            canvas.0
                        };
                        Some(pct * dim / 100.0)
                    }
                    _ => None,
                };
                if let Some(v) = num {
                    linked_values.insert(format!("{other_id}.{pk}"), v);
                }
            }
        }

        let mut beat_pulse = 0.0_f64;
        for m in markers {
            if m.kind.as_deref() == Some("beat") {
                let global_t = scene_offset_s + time_s;
                let dt = global_t - m.at;
                if dt >= 0.0 {
                    beat_pulse = beat_pulse.max((-dt * 8.0).exp());
                }
            }
        }
        linked_values.insert("beat".to_owned(), beat_pulse);
    }

    if let Some(link_spec) = link_spec_opt {
        let (dst_prop, src_ref) = link_spec.split_once('=').map_or_else(
            || {
                let p = link_spec.rsplit('.').next().unwrap_or("x");
                (p, link_spec.as_str())
            },
            |(d, s)| (d.trim(), s.trim()),
        );
        if let Some(&src_val) = linked_values.get(src_ref) {
            let offset = match props_by_id.get(&item.id).and_then(|m| m.get("link_offset")) {
                Some(PropValue::Number(n)) => *n,
                _ => 0.0,
            };
            let scale = match props_by_id.get(&item.id).and_then(|m| m.get("link_scale")) {
                Some(PropValue::Number(n)) => *n,
                _ => 1.0,
            };
            let linked_v = src_val * scale + offset;
            let pv = if matches!(dst_prop, "x" | "y" | "width" | "height") {
                PropValue::Unit(Unit::Px(linked_v))
            } else {
                PropValue::Number(linked_v)
            };
            raw_props.insert(dst_prop.to_owned(), prop_value_to_json(&pv));
            if let Some(m) = props_by_id.get_mut(&item.id) {
                m.insert(dst_prop.to_owned(), pv);
            }
        }
    }

    for (target_prop, expr_str) in expr_keys {
        let existing = props_by_id
            .get(&item.id)
            .and_then(|m| m.get(&target_prop))
            .cloned();
        let (base_val, is_unit) = match existing {
            Some(PropValue::Number(n)) => (n, false),
            Some(PropValue::Unit(Unit::Px(n))) => (n, true),
            Some(PropValue::Unit(Unit::Percent(pct))) => {
                let dim = if target_prop == "y" || target_prop == "height" {
                    canvas.1
                } else {
                    canvas.0
                };
                (pct * dim / 100.0, true)
            }
            _ => (0.0, false),
        };
        let ctx = crate::expressions::ExprContext {
            time: time_s,
            frame: frame as u32,
            value: base_val,
            index: 0,
            seed: item_seed,
        };
        let val = crate::expressions::eval_expr(&expr_str, &ctx, &linked_values).map_err(|e| {
            AnimError::IncompatibleInterpolation {
                prop: format!("expr_{target_prop}"),
                detail: e.to_string(),
            }
        })?;
        let pv = if is_unit {
            PropValue::Unit(Unit::Px(val))
        } else {
            PropValue::Number(val)
        };
        raw_props.insert(target_prop.clone(), prop_value_to_json(&pv));
        if let Some(m) = props_by_id.get_mut(&item.id) {
            m.insert(target_prop, pv);
        }
    }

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
    let dur_s = match anim.dur {
        Some(d) => d,
        None => {
            if let Some(m) = &anim.motion {
                MotionLibrary::builtin()
                    .get(&m.name)
                    .map_or(0.5, |e| e.default_dur)
            } else {
                0.5
            }
        }
    };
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
