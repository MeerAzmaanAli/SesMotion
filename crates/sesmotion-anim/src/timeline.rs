//! Multi-scene timeline resolution and transitions (`cut`, `fade`, `slide`).

use crate::easing::Easing;
use crate::eval::{evaluate_with_paths_feel_and_canvas, prop_value_to_json, EvaluatedScene};
use crate::keyframes::interpolate_prop_value;
use crate::keyframes::AnimError;
use crate::time::{seconds_to_frames, TimeError};
use sesmotion_core::{Item, ItemRegistry, ItemType, Project, SceneTree, TransitionKind};

/// Result of evaluating a [`Project`] timeline at a global `(frame, subframe)`.
#[derive(Debug, Clone, PartialEq)]
pub enum TimelineSample {
    /// Single active scene.
    Single(Box<EvaluatedScene>),
    /// Active transition blending `from` scene into `to` scene at `progress` (`0.0..=1.0`).
    Transition {
        /// Transition kind (`Fade` or `Slide`).
        kind: TransitionKind,
        /// Outgoing scene evaluation.
        from: Box<EvaluatedScene>,
        /// Incoming scene evaluation.
        to: Box<EvaluatedScene>,
        /// Eased transition progress in `0.0..=1.0`.
        progress: f64,
    },
}

/// Computes the total frame count across all scenes in `project`.
///
/// # Errors
/// Returns [`AnimError`] if `fps == 0` or any scene duration is negative/non-finite.
pub fn total_project_frames(project: &Project) -> Result<u64, AnimError> {
    let mut total = 0_u64;
    for scene in &project.scenes {
        total = total.saturating_add(seconds_to_frames(scene.duration, project.canvas.fps)?);
    }
    Ok(total)
}

/// Evaluates `project` at a global `(frame, subframe)`, resolving scene boundaries and transitions.
///
/// # Errors
/// Returns [`AnimError`] if `project.scenes` is empty, `fps == 0`, or evaluation fails.
pub fn evaluate_project(
    project: &Project,
    registry: &ItemRegistry,
    global_frame: u64,
    subframe: f64,
) -> Result<TimelineSample, AnimError> {
    let fps = project.canvas.fps;
    if fps == 0 {
        return Err(AnimError::Time(TimeError::InvalidFps(fps)));
    }
    if project.scenes.is_empty() {
        return Err(AnimError::TimeOutOfScene {
            item_id: "project".to_owned(),
            end_seconds: 0.0,
            scene_duration: 0.0,
        });
    }

    let mut cursor = 0_u64;
    let mut time_offset_s = 0.0_f64;
    for (idx, scene) in project.scenes.iter().enumerate() {
        let scene_frames = seconds_to_frames(scene.duration, fps)?;
        let scene_end = cursor.saturating_add(scene_frames);

        if global_frame < scene_end || idx + 1 == project.scenes.len() {
            let local_frame = global_frame
                .saturating_sub(cursor)
                .min(scene_frames.saturating_sub(1));

            if let Some(trans) = &scene.transition {
                if trans.kind != TransitionKind::Cut && idx + 1 < project.scenes.len() {
                    let trans_dur = trans.dur.unwrap_or(0.5).max(0.0);
                    let trans_frames = seconds_to_frames(trans_dur, fps)?.min(scene_frames);
                    let trans_start = scene_frames.saturating_sub(trans_frames);
                    if trans_frames > 0 && local_frame >= trans_start {
                        let raw_p = (((local_frame - trans_start) as f64) + subframe)
                            / (trans_frames as f64);
                        let progress = if trans.kind == TransitionKind::FlashCut {
                            raw_p.clamp(0.0, 1.0)
                        } else {
                            Easing::OutCubic.sample(raw_p.clamp(0.0, 1.0))
                        };
                        let cw = f64::from(project.canvas.width);
                        let ch = f64::from(project.canvas.height);
                        let mut from = evaluate_with_paths_feel_and_canvas(
                            scene,
                            fps,
                            registry,
                            local_frame,
                            subframe,
                            &project.markers,
                            time_offset_s,
                            &project.paths,
                            project.feel,
                            cw,
                            ch,
                        )?;
                        let to_local = local_frame - trans_start;
                        let next_offset = time_offset_s + scene.duration;
                        let mut to = evaluate_with_paths_feel_and_canvas(
                            &project.scenes[idx + 1],
                            fps,
                            registry,
                            to_local,
                            subframe,
                            &project.markers,
                            next_offset,
                            &project.paths,
                            project.feel,
                            cw,
                            ch,
                        )?;
                        if trans.kind == TransitionKind::MatchCut {
                            apply_match_cut_morph(&mut from, &mut to, progress);
                        }
                        return Ok(TimelineSample::Transition {
                            kind: trans.kind,
                            from: Box::new(from),
                            to: Box::new(to),
                            progress,
                        });
                    }
                }
            }

            let mut eval = evaluate_with_paths_feel_and_canvas(
                scene,
                fps,
                registry,
                local_frame,
                subframe,
                &project.markers,
                time_offset_s,
                &project.paths,
                project.feel,
                f64::from(project.canvas.width),
                f64::from(project.canvas.height),
            )?;
            let local_time_s = (((local_frame as f64) + subframe) / f64::from(fps.max(1))).max(0.0);
            expand_precomps_in_eval(&mut eval, project, registry, local_time_s, 0)?;
            return Ok(TimelineSample::Single(Box::new(eval)));
        }
        cursor = scene_end;
        time_offset_s += scene.duration;
    }

    unreachable!("last scene branch always returns")
}

/// Auto-matches items with the same ID across `from` and `to` and morphs transform/bounds (`P21-T4`).
fn apply_match_cut_morph(from: &mut EvaluatedScene, to: &mut EvaluatedScene, progress: f64) {
    let p = progress.clamp(0.0, 1.0);
    let mut matched_ids = Vec::new();
    for id in to.props_by_id.keys() {
        if from.props_by_id.contains_key(id) {
            matched_ids.push(id.clone());
        }
    }
    let morph_props = ["x", "y", "width", "height", "scale", "rotation"];
    for id in &matched_ids {
        let mut interpolated = Vec::new();
        if let (Some(fp), Some(tp)) = (from.props_by_id.get(id), to.props_by_id.get(id)) {
            for prop_name in morph_props {
                if let (Some(a), Some(b)) = (fp.get(prop_name), tp.get(prop_name)) {
                    if let Ok(val) = interpolate_prop_value(prop_name, a, b, p) {
                        interpolated.push((prop_name.to_owned(), val));
                    }
                }
            }
        }
        if interpolated.is_empty() {
            continue;
        }
        for map in [from.props_by_id.get_mut(id), to.props_by_id.get_mut(id)]
            .into_iter()
            .flatten()
        {
            for (k, v) in &interpolated {
                map.insert(k.clone(), v.clone());
            }
        }
        for tree in [&mut from.tree, &mut to.tree] {
            if let Some(idx) = tree.get(id) {
                if let Some(node) = tree.node_mut(idx) {
                    for (k, v) in &interpolated {
                        node.props.insert(k.clone(), prop_value_to_json(v));
                    }
                }
            }
        }
    }
}

fn expand_precomps_in_eval(
    eval: &mut EvaluatedScene,
    project: &Project,
    registry: &ItemRegistry,
    parent_time_s: f64,
    depth: usize,
) -> Result<(), AnimError> {
    if depth >= 4
        || !eval.tree.z_order_dfs().iter().any(|&idx| {
            eval.tree
                .node(idx)
                .is_some_and(|n| n.item_type == ItemType::Precomp)
        })
    {
        return Ok(());
    }
    let mut items = eval.tree.to_items();
    let mut changed = false;

    fn visit_items(
        items: &mut [Item],
        project: &Project,
        registry: &ItemRegistry,
        parent_time_s: f64,
        depth: usize,
        props_by_id: &mut indexmap::IndexMap<
            String,
            indexmap::IndexMap<String, sesmotion_core::PropValue>,
        >,
        changed: &mut bool,
    ) -> Result<(), AnimError> {
        for item in items.iter_mut() {
            if item.item_type == ItemType::Precomp {
                let scene_ref = item
                    .props
                    .get("scene_ref")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if let Some(sub_scene) = project.scenes.iter().find(|s| s.id == scene_ref) {
                    let t_off = item
                        .props
                        .get("time_offset")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let t_scale = item
                        .props
                        .get("time_scale")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(1.0);
                    let sub_t =
                        ((parent_time_s - t_off) * t_scale).clamp(0.0, sub_scene.duration.max(0.0));
                    let fps = project.canvas.fps.max(1);
                    let sub_frame = (sub_t * f64::from(fps)).floor() as u64;
                    let sub_frac = (sub_t * f64::from(fps) - (sub_frame as f64)).clamp(0.0, 0.9999);
                    let mut sub_eval = evaluate_with_paths_feel_and_canvas(
                        sub_scene,
                        fps,
                        registry,
                        sub_frame,
                        sub_frac,
                        &project.markers,
                        0.0,
                        &project.paths,
                        project.feel,
                        f64::from(project.canvas.width),
                        f64::from(project.canvas.height),
                    )?;
                    expand_precomps_in_eval(&mut sub_eval, project, registry, sub_t, depth + 1)?;
                    let mut sub_items = sub_eval.tree.to_items();
                    fn prefix_ids(
                        list: &mut [Item],
                        prefix: &str,
                        src_props: &indexmap::IndexMap<
                            String,
                            indexmap::IndexMap<String, sesmotion_core::PropValue>,
                        >,
                        dst_props: &mut indexmap::IndexMap<
                            String,
                            indexmap::IndexMap<String, sesmotion_core::PropValue>,
                        >,
                    ) {
                        for it in list.iter_mut() {
                            let old_id = it.id.clone();
                            let new_id = format!("{prefix}__{old_id}");
                            if let Some(p) = src_props.get(&old_id) {
                                dst_props.insert(new_id.clone(), p.clone());
                            }
                            it.id = new_id;
                            prefix_ids(&mut it.children, prefix, src_props, dst_props);
                        }
                    }
                    prefix_ids(&mut sub_items, &item.id, &sub_eval.props_by_id, props_by_id);
                    let cw = f64::from(project.canvas.width).max(1.0);
                    let ch = f64::from(project.canvas.height).max(1.0);
                    let parse_dim = |key: &str, axis: f64| -> Option<f64> {
                        let v = item.props.get(key)?;
                        if let Some(n) = v.as_f64() {
                            Some(n)
                        } else if let Some(s) = v.as_str() {
                            s.trim()
                                .strip_suffix('%')
                                .and_then(|p| p.trim().parse::<f64>().ok())
                                .map(|p| p * axis / 100.0)
                        } else {
                            None
                        }
                    };
                    let has_w = item.props.contains_key("width");
                    let has_h = item.props.contains_key("height");
                    if has_w || has_h {
                        let tw = parse_dim("width", cw).unwrap_or(cw);
                        let th = parse_dim("height", ch).unwrap_or(ch);
                        let fit_scale = match (has_w, has_h) {
                            (true, true) => (tw / cw).min(th / ch),
                            (true, false) => tw / cw,
                            _ => th / ch,
                        }
                        .max(0.01);
                        let cur_scale = item
                            .props
                            .get("scale")
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(1.0);
                        let new_scale = cur_scale * fit_scale;
                        item.props
                            .insert("scale".to_owned(), serde_json::json!(new_scale));
                        item.props
                            .insert("width".to_owned(), serde_json::json!("100%"));
                        item.props
                            .insert("height".to_owned(), serde_json::json!("100%"));
                        item.props
                            .insert("clip".to_owned(), serde_json::json!(true));
                        if let Some(pm) = props_by_id.get_mut(&item.id) {
                            pm.insert(
                                "scale".to_owned(),
                                sesmotion_core::PropValue::Number(new_scale),
                            );
                            pm.insert(
                                "width".to_owned(),
                                sesmotion_core::PropValue::Unit(sesmotion_core::Unit::Percent(
                                    100.0,
                                )),
                            );
                            pm.insert(
                                "height".to_owned(),
                                sesmotion_core::PropValue::Unit(sesmotion_core::Unit::Percent(
                                    100.0,
                                )),
                            );
                            pm.insert("clip".to_owned(), sesmotion_core::PropValue::Bool(true));
                        }
                    }
                    item.item_type = ItemType::Group;
                    item.props.shift_remove("scene_ref");
                    item.props.shift_remove("time_offset");
                    item.props.shift_remove("time_scale");
                    item.children = sub_items;
                    *changed = true;
                }
            } else if !item.children.is_empty() {
                visit_items(
                    &mut item.children,
                    project,
                    registry,
                    parent_time_s,
                    depth,
                    props_by_id,
                    changed,
                )?;
            }
        }
        Ok(())
    }

    visit_items(
        &mut items,
        project,
        registry,
        parent_time_s,
        depth,
        &mut eval.props_by_id,
        &mut changed,
    )?;
    if changed {
        eval.tree =
            SceneTree::from_items(&items).map_err(|e| AnimError::IncompatibleInterpolation {
                prop: "precomp".to_owned(),
                detail: e.to_string(),
            })?;
    }
    Ok(())
}
