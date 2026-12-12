//! 2.5D camera, perspective parallax, camera presets, and depth-of-field (`P13-T1`..`P13-T4`).

use crate::easing::Easing;
use crate::paths::CompiledPath;
use indexmap::IndexMap;
use sesmotion_core::{CameraStub, PathAsset};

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
