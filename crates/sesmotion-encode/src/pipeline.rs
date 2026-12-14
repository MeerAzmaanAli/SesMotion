//! Parallel frame rendering loop with ordered delivery to a [`FrameSink`].

use crate::{EncodeError, FrameSink};
use indexmap::IndexMap;
use rayon::prelude::*;
use sesmotion_anim::{evaluate_project, total_project_frames, EvaluatedScene, TimelineSample};
use sesmotion_core::{Color, ItemRegistry, PathAsset, Project};
use sesmotion_render::{
    blend_transition_frames, build_display_list_with_paths, FrameBuffer, Renderer, Rgba8,
};

/// Progress update emitted during export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportProgress {
    /// 1-based frame index just delivered.
    pub frame: u64,
    /// Total frames in the export.
    pub total_frames: u64,
}

/// Summary statistics returned after a completed export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportStats {
    /// Total frames delivered to the sink.
    pub total_frames: u64,
    /// Number of frames freshly rasterized.
    pub rendered_frames: u64,
    /// Number of frames served from cache.
    pub cache_hits: u64,
    /// Deterministic 64-bit FNV-1a hash of each delivered frame's RGBA buffer.
    pub frame_hashes: Vec<u64>,
}

/// Computes a deterministic 64-bit FNV-1a hash of `bytes`.
#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Resolves the project's canvas background color.
#[must_use]
pub fn resolve_background(project: &Project, theme: &IndexMap<String, Rgba8>) -> Rgba8 {
    match &project.canvas.background {
        Some(raw) => match Color::parse_str("background", raw) {
            Ok(c) => Rgba8::from_color(&c, theme),
            Err(_) => Rgba8::BLACK,
        },
        None => Rgba8::BLACK,
    }
}

/// Renders a single global `frame` of `project` at `resolution_scale` (e.g. `1.0` or `0.5`).
///
/// # Errors
/// Returns [`EncodeError`] if evaluation, display-list construction, or rasterization fails.
pub fn render_project_frame(
    project: &Project,
    registry: &ItemRegistry,
    renderer: &dyn Renderer,
    theme: &IndexMap<String, Rgba8>,
    frame: u64,
    resolution_scale: f64,
) -> Result<FrameBuffer, EncodeError> {
    let scale = resolution_scale.clamp(0.1, 4.0);
    let canvas_w = project.canvas.width.max(1);
    let canvas_h = project.canvas.height.max(1);
    let target_w = ((f64::from(canvas_w) * scale).round() as u32).max(1);
    let target_h = ((f64::from(canvas_h) * scale).round() as u32).max(1);
    let bg = resolve_background(project, theme);

    if let Some(mb) = project.canvas.motion_blur {
        if mb.enabled && mb.samples > 1 {
            let n = mb.samples.clamp(2, 16);
            let shutter = (mb.shutter_angle / 360.0).clamp(0.05, 1.0);
            let mut accum = vec![0.0f32; (target_w * target_h * 4) as usize];
            for s in 0..n {
                let subframe = ((f64::from(s) / f64::from(n)) * shutter).clamp(0.0, 0.999);
                let sample = evaluate_project(project, registry, frame, subframe)
                    .map_err(|e| EncodeError::Encode(e.to_string()))?;
                let fb = render_sample_scaled(
                    &sample,
                    registry,
                    renderer,
                    canvas_w,
                    canvas_h,
                    target_w,
                    target_h,
                    bg,
                    theme,
                    &project.paths,
                )?;
                for (i, &b) in fb.rgba.iter().enumerate() {
                    let norm = f32::from(b) / 255.0;
                    // Linear-light accumulation
                    let lin = if i % 4 == 3 { norm } else { norm * norm };
                    accum[i] += lin;
                }
            }
            let inv_n = 1.0 / (n as f32);
            let rgba: Vec<u8> = accum
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    let avg = (v * inv_n).clamp(0.0, 1.0);
                    let srgb = if i % 4 == 3 { avg } else { avg.sqrt() };
                    (srgb * 255.0).round() as u8
                })
                .collect();
            return Ok(FrameBuffer {
                width: target_w,
                height: target_h,
                rgba,
            });
        }
    }

    let sample = evaluate_project(project, registry, frame, 0.0)
        .map_err(|e| EncodeError::Encode(e.to_string()))?;

    render_sample_scaled(
        &sample,
        registry,
        renderer,
        canvas_w,
        canvas_h,
        target_w,
        target_h,
        bg,
        theme,
        &project.paths,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_sample_scaled(
    sample: &TimelineSample,
    registry: &ItemRegistry,
    renderer: &dyn Renderer,
    canvas_w: u32,
    canvas_h: u32,
    target_w: u32,
    target_h: u32,
    bg: Rgba8,
    theme: &IndexMap<String, Rgba8>,
    paths: &IndexMap<String, PathAsset>,
) -> Result<FrameBuffer, EncodeError> {
    let fb = match sample {
        TimelineSample::Single(eval) => render_evaluated_scene(
            eval, registry, renderer, canvas_w, canvas_h, bg, theme, paths,
        )?,
        TimelineSample::Transition {
            kind,
            from,
            to,
            progress,
        } => {
            let fb_from = render_evaluated_scene(
                from, registry, renderer, canvas_w, canvas_h, bg, theme, paths,
            )?;
            let fb_to = render_evaluated_scene(
                to, registry, renderer, canvas_w, canvas_h, bg, theme, paths,
            )?;
            blend_transition_frames(&fb_from, &fb_to, *kind, *progress)
        }
    };
    if target_w == fb.width && target_h == fb.height {
        return Ok(fb);
    }
    let img = image::RgbaImage::from_raw(fb.width, fb.height, fb.rgba).ok_or_else(|| {
        EncodeError::Encode("failed to construct RGBA image buffer for scaling".to_owned())
    })?;
    let resized = image::imageops::resize(
        &img,
        target_w,
        target_h,
        image::imageops::FilterType::Triangle,
    );
    Ok(FrameBuffer {
        width: target_w,
        height: target_h,
        rgba: resized.into_raw(),
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_evaluated_scene(
    eval: &EvaluatedScene,
    registry: &ItemRegistry,
    renderer: &dyn Renderer,
    width: u32,
    height: u32,
    bg: Rgba8,
    theme: &IndexMap<String, Rgba8>,
    paths: &IndexMap<String, PathAsset>,
) -> Result<FrameBuffer, EncodeError> {
    let mut list =
        build_display_list_with_paths(&eval.tree, registry, width, height, bg, theme, paths)
            .map_err(|e| EncodeError::Encode(e.to_string()))?;
    if let Some(cam) = &eval.camera {
        let cx = f64::from(width) * 0.5;
        let cy = f64::from(height) * 0.5;
        for op in &mut list.ops {
            let node_opt = eval
                .tree
                .get(&op.item_id)
                .and_then(|idx| eval.tree.node(idx));
            let item_z = node_opt.and_then(|n| n.z);
            let item_parallax = node_opt
                .and_then(|n| n.props.get("parallax"))
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let z = item_z.unwrap_or(0.0);
            let depth_scale = (1.0 / (1.0 + z * 0.002)).clamp(0.1, 4.0);
            let eff_parallax = item_parallax * depth_scale;
            let dx = -cam.pan_x * eff_parallax;
            let dy = -cam.pan_y * eff_parallax;
            let cam_scale = cam.zoom * depth_scale;
            transform_op_by_camera(op, cx, cy, dx, dy, cam_scale, cam.rotate_deg);
            op.effects.blur_radius += (z - cam.focus_z).abs() * cam.dof_strength;
        }
    }
    renderer
        .render(&list)
        .map_err(|e| EncodeError::Encode(e.to_string()))
}

fn transform_op_by_camera(
    op: &mut sesmotion_render::DrawOp,
    cx: f64,
    cy: f64,
    dx: f64,
    dy: f64,
    cam_scale: f64,
    cam_rotate_deg: f64,
) {
    let rad = cam_rotate_deg.to_radians();
    let cos_r = rad.cos();
    let sin_r = rad.sin();
    let map_pt = |px: f64, py: f64| -> (f64, f64) {
        let rx = (px + dx - cx) * cam_scale;
        let ry = (py + dy - cy) * cam_scale;
        (
            cx + (rx * cos_r - ry * sin_r),
            cy + (rx * sin_r + ry * cos_r),
        )
    };

    let (nx, ny) = map_pt(op.transform.x, op.transform.y);
    op.transform.x = nx;
    op.transform.y = ny;
    op.transform.scale *= cam_scale;
    op.transform.rotation_deg += cam_rotate_deg;

    match &mut op.shape {
        sesmotion_render::DrawShape::Rect { rect, .. }
        | sesmotion_render::DrawShape::Ellipse { rect, .. }
        | sesmotion_render::DrawShape::Text { rect, .. }
        | sesmotion_render::DrawShape::Image { rect, .. } => {
            let rcx = rect.x + rect.width * 0.5;
            let rcy = rect.y + rect.height * 0.5;
            let (ncx, ncy) = map_pt(rcx, rcy);
            rect.x = ncx - rect.width * 0.5;
            rect.y = ncy - rect.height * 0.5;
        }
        sesmotion_render::DrawShape::Line { x1, y1, x2, y2, .. } => {
            let (nx1, ny1) = map_pt(*x1, *y1);
            let (nx2, ny2) = map_pt(*x2, *y2);
            *x1 = nx1;
            *y1 = ny1;
            *x2 = nx2;
            *y2 = ny2;
        }
        sesmotion_render::DrawShape::Polygon { subpaths, .. } => {
            for sp in subpaths {
                for pt in sp {
                    let (npx, npy) = map_pt(pt[0], pt[1]);
                    pt[0] = npx;
                    pt[1] = npy;
                }
            }
        }
        sesmotion_render::DrawShape::Group { ops, clip_rect } => {
            for child in ops {
                transform_op_by_camera(child, cx, cy, dx, dy, cam_scale, cam_rotate_deg);
            }
            if let Some(rect) = clip_rect {
                let rcx = rect.x + rect.width * 0.5;
                let rcy = rect.y + rect.height * 0.5;
                let (ncx, ncy) = map_pt(rcx, rcy);
                rect.x = ncx - rect.width * 0.5;
                rect.y = ncy - rect.height * 0.5;
            }
        }
    }
}

/// Renders all frames of `project` in parallel chunks and delivers them in order to `sink`.
///
/// # Errors
/// Returns [`EncodeError`] if rendering or writing any frame fails.
pub fn export_project(
    project: &Project,
    registry: &ItemRegistry,
    renderer: &(dyn Renderer + Sync),
    theme: &IndexMap<String, Rgba8>,
    sink: &mut dyn FrameSink,
    resolution_scale: f64,
    mut progress_cb: Option<&mut dyn FnMut(ExportProgress)>,
) -> Result<ExportStats, EncodeError> {
    let total_frames =
        total_project_frames(project).map_err(|e| EncodeError::Encode(e.to_string()))?;
    let chunk_size = (rayon::current_num_threads().max(1) * 4) as u64;
    let mut frame_hashes = Vec::with_capacity(total_frames as usize);

    let mut start = 0_u64;
    while start < total_frames {
        let end = (start + chunk_size).min(total_frames);
        let indices: Vec<u64> = (start..end).collect();
        let rendered: Vec<Result<FrameBuffer, EncodeError>> = indices
            .par_iter()
            .map(|&f| render_project_frame(project, registry, renderer, theme, f, resolution_scale))
            .collect();

        for (offset, res) in rendered.into_iter().enumerate() {
            let fb = res?;
            frame_hashes.push(fnv1a_64(&fb.rgba));
            sink.write_frame(&fb)?;
            if let Some(cb) = progress_cb.as_deref_mut() {
                cb(ExportProgress {
                    frame: start + offset as u64 + 1,
                    total_frames,
                });
            }
        }
        start = end;
    }

    sink.finish()?;
    Ok(ExportStats {
        total_frames,
        rendered_frames: total_frames,
        cache_hits: 0,
        frame_hashes,
    })
}
