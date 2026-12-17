//! 2.5D camera, perspective parallax, camera presets, and depth-of-field (`P13-T1`..`P13-T4`).

use crate::easing::Easing;
use crate::keyframes::{evaluate_keyframe_track, AnimError};
use crate::paths::CompiledPath;
use crate::time::seconds_to_frames;
use indexmap::IndexMap;
use sesmotion_core::{CameraStub, PathAsset, PropKind, PropValue, TimingOffset};

/// Supported per-scene camera preset names (`P13-T3`).
pub const CAMERA_PRESET_NAMES: [&str; 4] = ["slow_push", "drift", "shake", "whip_pan"];

/// Resolved per-frame camera state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedCamera {
    /// Horizontal pan in pixels.
    pub pan_x: f64,
    /// Vertical pan in pixels.
    pub pan_y: f64,
    /// Zoom factor (`1.0` = neutral).
    pub zoom: f64,
    /// Camera rotation in degrees.
    pub rotate_deg: f64,
    /// Depth-of-field focus `z` plane.
    pub focus_z: f64,
    /// Depth-of-field blur strength in pixels per unit `|z - focus_z|`.
    pub dof_strength: f64,
}

impl Default for ResolvedCamera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            rotate_deg: 0.0,
            focus_z: 0.0,
            dof_strength: 0.0,
        }
    }
}

/// Evaluates an optional [`CameraStub`] at normalized scene progress `t` (`0.0..=1.0`).
#[must_use]
pub fn evaluate_camera(camera: Option<&CameraStub>, t: f64) -> Option<ResolvedCamera> {
    let empty_paths = IndexMap::new();
    evaluate_camera_with_paths(camera, t, &empty_paths)
}

/// Evaluates an optional [`CameraStub`] at `t` (`0.0..=1.0`), including optional `camera.path` (`P20-T4`).
#[must_use]
pub fn evaluate_camera_with_paths(
    camera: Option<&CameraStub>,
    t: f64,
    paths: &IndexMap<String, PathAsset>,
) -> Option<ResolvedCamera> {
    let cam = camera?;
    let p = t.clamp(0.0, 1.0);
    let mut out = ResolvedCamera {
        pan_x: cam.pan_x.unwrap_or(0.0),
        pan_y: cam.pan_y.unwrap_or(0.0),
        zoom: cam.zoom.unwrap_or(1.0).max(0.05),
        rotate_deg: cam.rotate.unwrap_or(0.0),
        focus_z: cam.focus_z.unwrap_or(0.0),
        dof_strength: cam.dof_strength.unwrap_or(0.0).max(0.0),
    };

    if let Some(preset) = cam.preset.as_deref() {
        match preset {
            "slow_push" => {
                out.zoom *= 1.0 + 0.15 * p;
            }
            "drift" => {
                out.pan_x += -40.0 + 80.0 * p;
                out.pan_y += -15.0 + 30.0 * p;
            }
            "shake" => {
                let phase = p * std::f64::consts::TAU * 6.0;
                out.pan_x += phase.sin() * 14.0 * (1.0 - p * 0.5);
                out.pan_y += (phase * 1.37).cos() * 10.0 * (1.0 - p * 0.5);
            }
            "whip_pan" => {
                let eased = 1.0 - (1.0 - p).powi(3);
                out.pan_x += -360.0 * (1.0 - eased);
            }
            _ => {}
        }
    }

    if let Some(path_name) = cam.path.as_deref() {
        if let Some(asset) = paths.get(path_name) {
            if let Ok(compiled) = CompiledPath::compile(asset) {
                let eased_p = cam
                    .path_ease
                    .as_deref()
                    .and_then(|name| Easing::parse(name).ok())
                    .map_or(p, |e| e.sample(p));
                let p0 = compiled.sample_by_arc_length(0.0);
                let pt = compiled.sample_by_arc_length(eased_p);
                out.pan_x += pt.0 - p0.0;
                out.pan_y += pt.1 - p0.1;
            }
        }
    }

    Some(out)
}

/// Evaluates an optional [`CameraStub`] including keyframe `anims` (`P51`).
///
/// # Errors
/// Returns [`AnimError`] on unsupported camera animation properties, presets, or out-of-scene timing.
pub fn evaluate_camera_animated(
    camera: Option<&CameraStub>,
    scene_duration: f64,
    fps: u32,
    frame: u64,
    subframe: f64,
    paths: &IndexMap<String, PathAsset>,
) -> Result<Option<ResolvedCamera>, AnimError> {
    let Some(cam) = camera else {
        return Ok(None);
    };
    let total_frames = seconds_to_frames(scene_duration, fps)?.max(1);
    let progress = (((frame as f64) + subframe) / (total_frames as f64)).clamp(0.0, 1.0);
    let mut out = evaluate_camera_with_paths(Some(cam), progress, paths).unwrap_or_default();

    for anim in &cam.anims {
        if let Some(ref p) = anim.preset {
            return Err(AnimError::UnknownPreset(format!(
                "camera preset '{p}' must be set via camera.preset, not camera.anims"
            )));
        }
        if let Some(ref m) = anim.motion {
            return Err(AnimError::UnknownPreset(format!(
                "camera motion '{}' is unsupported in camera.anims; use keyframe tracks",
                m.name
            )));
        }
        let Some(track) = &anim.track else {
            continue;
        };
        let at_s = match &anim.at {
            Some(TimingOffset::Seconds(s)) => *s,
            _ => 0.0,
        };
        let start_frame = seconds_to_frames(at_s.max(0.0), fps)?;
        let val =
            evaluate_keyframe_track(track, PropKind::Number, fps, start_frame, frame, subframe)?;
        if let PropValue::Number(n) = val {
            match track.prop.as_str() {
                "pan_x" | "x" => out.pan_x = n,
                "pan_y" | "y" => out.pan_y = n,
                "zoom" => out.zoom = n.max(0.05),
                "rotate" | "rotation" => out.rotate_deg = n,
                "focus_z" => out.focus_z = n,
                "dof_strength" => out.dof_strength = n.max(0.0),
                other => {
                    return Err(AnimError::IncompatibleInterpolation {
                        prop: other.to_owned(),
                        detail: "unsupported camera animation property; expected pan_x, pan_y, x, y, zoom, rotate, rotation, focus_z, or dof_strength".to_owned(),
                    });
                }
            }
        }
    }

    Ok(Some(out))
}

/// Computes `(depth_scale, parallax_shift_x, parallax_shift_y, extra_blur)` for an item at `z`.
#[must_use]
pub fn project_depth_25d(
    item_z: Option<f64>,
    cam: &ResolvedCamera,
    item_x: f64,
    item_y: f64,
    canvas_w: f64,
    canvas_h: f64,
) -> (f64, f64, f64, f64) {
    let z = item_z.unwrap_or(0.0);
    let depth_scale = (1.0 / (1.0 + z * 0.002)).clamp(0.1, 4.0);
    let cx = canvas_w * 0.5;
    let cy = canvas_h * 0.5;
    let total_scale = cam.zoom * depth_scale;
    let new_x = (item_x - cx) * total_scale + cx - cam.pan_x * depth_scale;
    let new_y = (item_y - cy) * total_scale + cy - cam.pan_y * depth_scale;
    let extra_blur = (z - cam.focus_z).abs() * cam.dof_strength;
    (total_scale, new_x, new_y, extra_blur)
}
