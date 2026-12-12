//! Multi-scene timeline resolution and transitions (`cut`, `fade`, `slide`).

use crate::easing::Easing;
use crate::eval::{evaluate_with_paths, EvaluatedScene};
use crate::keyframes::AnimError;
use crate::time::{seconds_to_frames, TimeError};
use sesmotion_core::{ItemRegistry, Project, TransitionKind};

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
                        let progress = Easing::OutCubic.sample(raw_p.clamp(0.0, 1.0));
                        let from = evaluate_with_paths(
                            scene,
                            fps,
                            registry,
                            local_frame,
                            subframe,
                            &project.markers,
                            time_offset_s,
                            &project.paths,
                        )?;
                        let to_local = local_frame - trans_start;
                        let next_offset = time_offset_s + scene.duration;
                        let to = evaluate_with_paths(
                            &project.scenes[idx + 1],
                            fps,
                            registry,
                            to_local,
                            subframe,
                            &project.markers,
                            next_offset,
                            &project.paths,
                        )?;
                        return Ok(TimelineSample::Transition {
                            kind: trans.kind,
                            from: Box::new(from),
                            to: Box::new(to),
                            progress,
                        });
                    }
                }
            }

            let eval = evaluate_with_paths(
                scene,
                fps,
                registry,
                local_frame,
                subframe,
                &project.markers,
                time_offset_s,
                &project.paths,
            )?;
            return Ok(TimelineSample::Single(Box::new(eval)));
        }
        cursor = scene_end;
        time_offset_s += scene.duration;
    }

    unreachable!("last scene branch always returns")
}
