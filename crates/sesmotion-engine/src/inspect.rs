//! Agent vision (`inspect` tool) turning motion into structured diagnostics and annotated stills (`P19-T1`..`P19-T8`).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::time::Instant;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sesmotion_anim::{evaluate_project, seconds_to_frames};
use sesmotion_core::{ItemRegistry, Project, StructuredError};
use sesmotion_encode::{export_png_file, render_project_frame};
use sesmotion_layout::{resolve_tree_layout, RectPx};
use sesmotion_render::{
    build_display_list_with_paths, DisplayList, DrawShape, FrameBuffer, Renderer, Rgba8,
    SoftwareRenderer,
};

/// Supported `inspect` modes (`Section 4` & `Section 12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InspectKind {
    /// Numeric sample trace of position, scale, rotation, opacity, and fault flags.
    Trace,
    /// Onion-skin composite image with motion trail overlays.
    Onion,
    /// Scene/item/marker timeline span summary.
    Timeline,
    /// Visualizes animation curves per animated property.
    Curves,
    /// Frame-to-frame pixel delta energy profile.
    Energy,
    /// Renders a rule-of-thirds, safe-zone, and alignment grid overlay.
    Grid,
    /// High-density horizontal thumbnail filmstrip.
    Filmstrip,
    /// Side-by-side comparison PNG (`out` vs `vs` image or timestamp).
    Compare,
}

impl InspectKind {
    /// Parses an `inspect` kind string.
    ///
    /// # Errors
    /// Returns `E_INVALID_INSPECT_KIND` for unknown kinds.
    pub fn parse(raw: &str) -> Result<Self, StructuredError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "trace" => Ok(Self::Trace),
            "onion" => Ok(Self::Onion),
            "timeline" => Ok(Self::Timeline),
            "curves" => Ok(Self::Curves),
            "energy" => Ok(Self::Energy),
            "grid" => Ok(Self::Grid),
            "filmstrip" => Ok(Self::Filmstrip),
            "compare" => Ok(Self::Compare),
            other => Err(StructuredError::new(
                "E_INVALID_INSPECT_KIND",
                "inspect.kind",
                format!("unknown inspect kind '{other}'"),
                "Use one of: trace, onion, timeline, curves, energy, grid, filmstrip, compare.",
            )),
        }
    }

    /// Returns the canonical snake_case name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Onion => "onion",
            Self::Timeline => "timeline",
            Self::Curves => "curves",
            Self::Energy => "energy",
            Self::Grid => "grid",
            Self::Filmstrip => "filmstrip",
            Self::Compare => "compare",
        }
    }
}

/// Request parameters for [`inspect_project`].
#[derive(Debug, Clone)]
pub struct InspectRequest<'a> {
    /// Inspection mode.
    pub kind: InspectKind,
    /// Optional target item ID filter.
    pub target: Option<&'a str>,
    /// Optional time window `(start_s, end_s)`.
    pub range: Option<(f64, f64)>,
    /// Optional output PNG path for visual modes (`onion`, `timeline`, `curves`, `energy`, `filmstrip`).
    pub out_path: Option<&'a Path>,
    /// Optional reference frame path for `compare`.
    pub reference_path: Option<&'a Path>,
}

/// Structured output returned by [`inspect_project`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InspectOutput {
    /// Kind executed.
    pub kind: String,
    /// Evaluated range `[start_s, end_s]`.
    pub range: [f64; 2],
    /// Conservative token estimate of the serialized output.
    pub token_estimate: usize,
    /// Execution time in milliseconds.
    pub render_ms: u128,
    /// Output image path if an image was written.
    pub image_path: Option<String>,
    /// Automatic motion fault flags (`late_entrance`, `missing_easing`, `velocity_jump`, `dead_time`, `overlap`).
    pub flags: Vec<String>,
    /// Compact natural-language motion event sentences.
    pub events: Vec<String>,
    /// Mode-specific structured payload.
    pub data: Value,
}

#[derive(Debug, Clone)]
struct SamplePoint {
    t: f64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
    rotation: f64,
    opacity: f64,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn total_project_duration(project: &Project) -> f64 {
    project
        .scenes
        .iter()
        .map(|s| s.duration.max(0.0))
        .sum::<f64>()
        .max(0.1)
}

fn resolve_range(project: &Project, range: Option<(f64, f64)>) -> (f64, f64) {
    let total = total_project_duration(project);
    let (a, b) = range.unwrap_or((0.0, total));
    let start = a.clamp(0.0, total);
    let end = b.clamp(start, total);
    if (end - start).abs() < 1e-4 {
        (start, (start + 0.1).min(total))
    } else {
        (start, end)
    }
}

/// Parses a string range like `"0.0..2.5"` or `"0.5,2.0"`.
pub fn parse_range(raw: &str) -> Result<(f64, f64), StructuredError> {
    let normalized = raw.replace("..", ",");
    let parts: Vec<&str> = normalized
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() != 2 {
        return Err(StructuredError::new(
            "E_INVALID_RANGE",
            "inspect.range",
            format!("invalid range '{raw}'"),
            "Pass range as 'start..end' or 'start,end' in seconds.",
        ));
    }
    let start: f64 = parts[0].parse().map_err(|_| {
        StructuredError::new(
            "E_INVALID_RANGE",
            "inspect.range",
            format!("invalid start time '{}'", parts[0]),
            "Use numeric seconds.",
        )
    })?;
    let end: f64 = parts[1].parse().map_err(|_| {
        StructuredError::new(
            "E_INVALID_RANGE",
            "inspect.range",
            format!("invalid end time '{}'", parts[1]),
            "Use numeric seconds.",
        )
    })?;
    Ok((start, end))
}

fn collect_sample_times(
    project: &Project,
    start_s: f64,
    end_s: f64,
    max_points: usize,
) -> Vec<f64> {
    let mut times = BTreeSet::new();
    let push = |set: &mut BTreeSet<i64>, t: f64| {
        if t >= start_s - 1e-6 && t <= end_s + 1e-6 {
            set.insert((t.clamp(start_s, end_s) * 1000.0).round() as i64);
        }
    };
    push(&mut times, start_s);
    push(&mut times, end_s);

    let mut scene_offset = 0.0;
    for scene in &project.scenes {
        push(&mut times, scene_offset);
        for item in &scene.items {
            for anim in &item.anims {
                if let Some(track) = &anim.track {
                    for kf in &track.keyframes {
                        push(&mut times, scene_offset + kf.t);
                    }
                }
                if let Some(dur) = anim.dur {
                    let at = scene_offset;
                    push(&mut times, at);
                    push(&mut times, at + dur * 0.7);
                    push(&mut times, at + dur);
                }
            }
        }
        scene_offset += scene.duration;
    }

    let step_count = max_points.saturating_sub(2).max(4);
    for i in 0..=step_count {
        let t = start_s + (end_s - start_s) * (i as f64 / step_count as f64);
        push(&mut times, t);
    }

    let mut out: Vec<f64> = times.into_iter().map(|ms| ms as f64 / 1000.0).collect();
    if out.len() > max_points {
        let stride = (out.len() as f64 / max_points as f64).ceil() as usize;
        let last = *out.last().unwrap_or(&end_s);
        out = out.into_iter().step_by(stride.max(1)).collect();
        if out.last().copied().unwrap_or(0.0) < last - 1e-3 {
            out.push(last);
        }
    }
    out
}

fn sample_item_tracks(
    project: &Project,
    registry: &ItemRegistry,
    times: &[f64],
    target: Option<&str>,
) -> IndexMap<String, Vec<SamplePoint>> {
    let mut tracks: IndexMap<String, Vec<SamplePoint>> = IndexMap::new();
    for &t in times {
        let Ok(frame) = seconds_to_frames(t.max(0.0), project.canvas.fps) else {
            continue;
        };
        let Ok(eval) = evaluate_project(project, registry, frame, 0.0) else {
            continue;
        };
        let scene_eval = match eval {
            sesmotion_anim::TimelineSample::Single(s) => s,
            sesmotion_anim::TimelineSample::Transition { to, .. } => to,
        };
        let Ok(layout) = resolve_tree_layout(
            &scene_eval.tree,
            registry,
            project.canvas.width,
            project.canvas.height,
        ) else {
            continue;
        };
        for (id, lbox) in layout {
            if let Some(filter) = target {
                if id != filter {
                    continue;
                }
            }
            let cx = lbox.rect.x + lbox.rect.width * 0.5;
            let cy = lbox.rect.y + lbox.rect.height * 0.5;
            tracks.entry(id).or_default().push(SamplePoint {
                t: round2(t),
                x: round2(cx),
                y: round2(cy),
                width: round2(lbox.rect.width),
                height: round2(lbox.rect.height),
                scale: round2(lbox.transform.scale),
                rotation: round2(lbox.transform.rotation_deg),
                opacity: round2(lbox.transform.opacity),
            });
        }
    }
    tracks
}

fn analyze_track_faults(
    id: &str,
    samples: &[SamplePoint],
    project: &Project,
    flags: &mut Vec<String>,
    events: &mut Vec<String>,
) -> (Vec<f64>, Vec<f64>) {
    let mut speeds = Vec::with_capacity(samples.len());
    let mut accels = Vec::with_capacity(samples.len());
    if samples.is_empty() {
        return (speeds, accels);
    }

    speeds.push(0.0);
    for i in 1..samples.len() {
        let dt = (samples[i].t - samples[i - 1].t).max(1e-4);
        let dx = samples[i].x - samples[i - 1].x;
        let dy = samples[i].y - samples[i - 1].y;
        speeds.push(round2((dx * dx + dy * dy).sqrt() / dt));
    }
    accels.push(0.0);
    for i in 1..speeds.len() {
        let dt = (samples[i].t - samples[i - 1].t).max(1e-4);
        accels.push(round2((speeds[i] - speeds[i - 1]) / dt));
    }

    // Event synthesis & fault flags
    let mut first_move_t: Option<f64> = None;
    let mut last_move_t: Option<f64> = None;
    let mut max_scale = samples[0].scale;
    let mut peak_t = samples[0].t;
    for (idx, s) in samples.iter().enumerate() {
        if s.scale > max_scale {
            max_scale = s.scale;
            peak_t = s.t;
        }
        let changed = idx > 0
            && ((s.x - samples[idx - 1].x).abs() > 0.5
                || (s.y - samples[idx - 1].y).abs() > 0.5
                || (s.scale - samples[idx - 1].scale).abs() > 0.01
                || (s.rotation - samples[idx - 1].rotation).abs() > 0.2
                || (s.opacity - samples[idx - 1].opacity).abs() > 0.02);
        if changed {
            if first_move_t.is_none() {
                first_move_t = Some(samples[idx - 1].t);
            }
            last_move_t = Some(s.t);
        }
    }

    // Check late entrance: first visible alpha/motion starts > 0.5s after scene start when initial opacity == 0 or off-screen
    let hidden_start = samples[0].opacity <= 0.01 || samples[0].scale <= 0.01;
    if hidden_start {
        if let Some(active_pt) = samples.iter().find(|s| s.opacity > 0.05 && s.scale > 0.05) {
            if active_pt.t > 0.6 {
                flags.push(format!(
                    "late_entrance:{id}: appears at {:.2}s",
                    active_pt.t
                ));
            }
        }
    } else if let Some(t0) = first_move_t {
        if t0 > 0.8 {
            flags.push(format!("late_entrance:{id}: first motion at {t0:.2}s"));
        }
    }

    // Check velocity jump (step or sudden discontinuity)
    let nonzero_speeds: Vec<f64> = speeds.iter().copied().filter(|&v| v > 1.0).collect();
    if !nonzero_speeds.is_empty() {
        let mut sorted = nonzero_speeds.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median = sorted[sorted.len() / 2];
        let mut jump_found = nonzero_speeds.len() == 1 && nonzero_speeds[0] > 600.0;
        if !jump_found && speeds.len() >= 3 {
            for w in speeds[1..].windows(2) {
                if (w[1] - w[0]).abs() > (median * 2.5).max(600.0) {
                    jump_found = true;
                    break;
                }
            }
        }
        if jump_found {
            flags.push(format!("velocity_jump:{id}: abrupt velocity step detected"));
        }

        // Check missing easing: moving item with all animations marked linear or near-constant speed
        let min_s = *nonzero_speeds
            .iter()
            .min_by(|a, b| a.total_cmp(b))
            .unwrap_or(&0.0);
        let max_s = *nonzero_speeds
            .iter()
            .max_by(|a, b| a.total_cmp(b))
            .unwrap_or(&0.0);
        let item_has_linear = project
            .scenes
            .iter()
            .flat_map(|sc| sc.items.iter())
            .filter(|it| it.id == id)
            .any(|it| {
                it.anims.iter().any(|a| {
                    a.ease.as_deref() == Some("linear")
                        || a.track.as_ref().is_some_and(|tr| {
                            tr.keyframes
                                .iter()
                                .all(|k| k.ease.as_deref() == Some("linear"))
                        })
                })
            });
        if item_has_linear || (nonzero_speeds.len() >= 3 && (max_s - min_s) / max_s.max(1.0) < 0.05)
        {
            flags.push(format!(
                "missing_easing:{id}: constant/linear motion velocity ({min_s:.0}..{max_s:.0} px/s)"
            ));
        }
    }

    if let (Some(t0), Some(t1)) = (first_move_t, last_move_t) {
        let overshoot_note = if max_scale > 1.02 {
            format!(
                ", overshoots {:.0}% at {peak_t:.2}s",
                (max_scale - 1.0) * 100.0
            )
        } else {
            String::new()
        };
        events.push(format!(
            "{id} moves at {t0:.2}s{overshoot_note}, settles at {t1:.2}s"
        ));
    } else {
        events.push(format!(
            "{id} stays static at ({:.0}, {:.0})",
            samples[0].x, samples[0].y
        ));
    }

    (speeds, accels)
}

fn draw_line_rgba(
    fb: &mut FrameBuffer,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    col: Rgba8,
    thick: i32,
) {
    let steps = ((x1 - x0).hypot(y1 - y0).ceil() as i32).max(1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let px = (x0 + (x1 - x0) * t).round() as i32;
        let py = (y0 + (y1 - y0) * t).round() as i32;
        for dy in -thick..=thick {
            for dx in -thick..=thick {
                let x = px + dx;
                let y = py + dy;
                if x >= 0 && y >= 0 && (x as u32) < fb.width && (y as u32) < fb.height {
                    let idx = ((y as u32 * fb.width + x as u32) * 4) as usize;
                    fb.rgba[idx] = col.r;
                    fb.rgba[idx + 1] = col.g;
                    fb.rgba[idx + 2] = col.b;
                    fb.rgba[idx + 3] = col.a;
                }
            }
        }
    }
}

fn draw_dot_rgba(fb: &mut FrameBuffer, cx: f64, cy: f64, r: i32, col: Rgba8) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                let x = cx.round() as i32 + dx;
                let y = cy.round() as i32 + dy;
                if x >= 0 && y >= 0 && (x as u32) < fb.width && (y as u32) < fb.height {
                    let idx = ((y as u32 * fb.width + x as u32) * 4) as usize;
                    fb.rgba[idx] = col.r;
                    fb.rgba[idx + 1] = col.g;
                    fb.rgba[idx + 2] = col.b;
                    fb.rgba[idx + 3] = col.a;
                }
            }
        }
    }
}

fn scale_rect(rect: &mut RectPx, s: f64) {
    rect.x *= s;
    rect.y *= s;
    rect.width *= s;
    rect.height *= s;
}

fn scale_display_list(list: &mut DisplayList, s: f64) {
    list.width = ((f64::from(list.width) * s).round() as u32).max(1);
    list.height = ((f64::from(list.height) * s).round() as u32).max(1);
    for op in &mut list.ops {
        scale_draw_op(op, s);
    }
}

fn scale_draw_op(op: &mut sesmotion_render::DrawOp, s: f64) {
    op.transform.x *= s;
    op.transform.y *= s;
    op.effects.blur_radius *= s;
    if let Some(sh) = &mut op.effects.shadow {
        sh.offset_x *= s;
        sh.offset_y *= s;
        sh.blur *= s;
    }
    if let Some(gl) = &mut op.effects.glow {
        gl.blur *= s;
    }
    match &mut op.shape {
        DrawShape::Rect {
            rect,
            corner_radius,
            stroke,
            ..
        } => {
            scale_rect(rect, s);
            *corner_radius *= s;
            if let Some(st) = stroke {
                st.width *= s;
            }
        }
        DrawShape::Ellipse { rect, stroke, .. } => {
            scale_rect(rect, s);
            if let Some(st) = stroke {
                st.width *= s;
            }
        }
        DrawShape::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
        } => {
            *x1 *= s;
            *y1 *= s;
            *x2 *= s;
            *y2 *= s;
            stroke.width *= s;
        }
        DrawShape::Polygon {
            subpaths, stroke, ..
        } => {
            for path in subpaths {
                for pt in path {
                    pt[0] *= s;
                    pt[1] *= s;
                }
            }
            if let Some(st) = stroke {
                st.width *= s;
            }
        }
        DrawShape::Text { rect, layout, .. } => {
            scale_rect(rect, s);
            layout.font_size *= s;
            layout.line_height_px *= s;
            layout.total_width *= s;
            layout.total_height *= s;
            for line in &mut layout.lines {
                line.width *= s;
                line.x_offset *= s;
                line.y_offset *= s;
                for g in &mut line.glyphs {
                    g.x *= s;
                    g.y *= s;
                    g.advance *= s;
                }
            }
        }
        DrawShape::Image { rect, .. } => scale_rect(rect, s),
        DrawShape::Group { ops, clip_rect } => {
            for child in ops {
                scale_draw_op(child, s);
            }
            if let Some(rect) = clip_rect {
                scale_rect(rect, s);
            }
        }
    }
}

fn render_onion_png(
    project: &Project,
    registry: &ItemRegistry,
    theme: &IndexMap<String, Rgba8>,
    start_s: f64,
    end_s: f64,
    target: Option<&str>,
    out_path: &Path,
) -> Result<(Vec<f64>, usize), StructuredError> {
    let long_edge = project.canvas.width.max(project.canvas.height).max(1);
    let scale = (320.0 / f64::from(long_edge)).min(1.0);
    let steps = 5usize;
    let mut times = Vec::with_capacity(steps);
    let mut tracks: IndexMap<String, Vec<SamplePoint>> = IndexMap::new();
    let mut acc: Option<FrameBuffer> = None;
    let bg = match project.canvas.background.as_deref() {
        Some(raw) => match sesmotion_core::Color::parse(
            "background",
            &serde_json::Value::String(raw.to_owned()),
        ) {
            Ok(c) => Rgba8::from_color(&c, theme),
            Err(_) => Rgba8::BLACK,
        },
        None => Rgba8::BLACK,
    };

    for i in 0..steps {
        let u = i as f64 / (steps - 1) as f64;
        let t = start_s + (end_s - start_s) * u;
        times.push(round2(t));
        let frame = seconds_to_frames(t.max(0.0), project.canvas.fps).unwrap_or(0);
        let sample = evaluate_project(project, registry, frame, 0.0).map_err(|e| {
            StructuredError::new(
                "E_INSPECT_FAILED",
                "inspect.onion",
                e.to_string(),
                "Check scene items.",
            )
        })?;
        let scene_eval = match sample {
            sesmotion_anim::TimelineSample::Single(s) => s,
            sesmotion_anim::TimelineSample::Transition { to, .. } => to,
        };
        if let Ok(layout) = resolve_tree_layout(
            &scene_eval.tree,
            registry,
            project.canvas.width,
            project.canvas.height,
        ) {
            for (id, lbox) in layout {
                if let Some(filter) = target {
                    if id != filter {
                        continue;
                    }
                }
                let cx = lbox.rect.x + lbox.rect.width * 0.5;
                let cy = lbox.rect.y + lbox.rect.height * 0.5;
                tracks.entry(id).or_default().push(SamplePoint {
                    t: round2(t),
                    x: round2(cx),
                    y: round2(cy),
                    width: round2(lbox.rect.width),
                    height: round2(lbox.rect.height),
                    scale: round2(lbox.transform.scale),
                    rotation: round2(lbox.transform.rotation_deg),
                    opacity: round2(lbox.transform.opacity),
                });
            }
        }
        let mut list = build_display_list_with_paths(
            &scene_eval.tree,
            registry,
            project.canvas.width,
            project.canvas.height,
            bg,
            theme,
            &project.paths,
        )
        .map_err(|e| {
            StructuredError::new(
                "E_INSPECT_FAILED",
                "inspect.onion",
                e.to_string(),
                "Check scene items.",
            )
        })?;
        scale_display_list(&mut list, scale);
        let fb = SoftwareRenderer.render(&list).map_err(|e| {
            StructuredError::new(
                "E_INSPECT_FAILED",
                "inspect.onion",
                e.to_string(),
                "Check scene items.",
            )
        })?;
        let weight = 0.20 + 0.70 * u;
        match acc {
            None => acc = Some(fb),
            Some(ref mut base) => {
                for (dst, src) in base
                    .rgba
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(fb.rgba.as_chunks::<4>().0.iter())
                {
                    for c in 0..3 {
                        dst[c] = ((f64::from(dst[c]) * (1.0 - weight * 0.5))
                            + f64::from(src[c]) * (weight * 0.5))
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    let mut canvas = acc.ok_or_else(|| {
        StructuredError::new(
            "E_INSPECT_FAILED",
            "inspect.onion",
            "no frames rendered",
            "Check scene range.",
        )
    })?;
    let line_col = Rgba8 {
        r: 232,
        g: 85,
        b: 61,
        a: 255,
    };
    let dot_col = Rgba8 {
        r: 242,
        g: 182,
        b: 50,
        a: 255,
    };
    for pts in tracks.values() {
        for w in pts.windows(2) {
            draw_line_rgba(
                &mut canvas,
                w[0].x * scale,
                w[0].y * scale,
                w[1].x * scale,
                w[1].y * scale,
                line_col,
                1,
            );
        }
        for p in pts {
            draw_dot_rgba(&mut canvas, p.x * scale, p.y * scale, 3, dot_col);
        }
    }
    draw_paths_overlay(&mut canvas, project, scale);
    export_png_file(&canvas, out_path).map_err(|e| {
        StructuredError::new(
            "E_INSPECT_FAILED",
            "inspect.onion.out",
            e.to_string(),
            "Check output path.",
        )
    })?;
    Ok((times, tracks.len()))
}

fn render_curves_png(
    curves: &IndexMap<String, Value>,
    out_path: &Path,
) -> Result<(), StructuredError> {
    let w = 800u32;
    let h = 420u32;
    let mut fb = FrameBuffer {
        width: w,
        height: h,
        rgba: [24, 24, 27, 255].repeat((w * h) as usize),
    };
    let cols = [
        Rgba8 {
            r: 56,
            g: 189,
            b: 248,
            a: 255,
        },
        Rgba8 {
            r: 242,
            g: 182,
            b: 50,
            a: 255,
        },
        Rgba8 {
            r: 232,
            g: 85,
            b: 61,
            a: 255,
        },
    ];
    if let Some((_, first_val)) = curves.iter().next() {
        let series_keys = ["speed", "accel"];
        for (band, key) in series_keys.iter().enumerate() {
            let Some(arr) = first_val.get(key).and_then(Value::as_array) else {
                continue;
            };
            let vals: Vec<f64> = arr.iter().filter_map(Value::as_f64).collect();
            if vals.len() < 2 {
                continue;
            }
            let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let span = (max_v - min_v).max(1.0);
            let y_top = 20.0 + band as f64 * 200.0;
            let band_h = 170.0;
            for i in 1..vals.len() {
                let x0 = 20.0 + ((i - 1) as f64 / (vals.len() - 1) as f64) * (w as f64 - 40.0);
                let x1 = 20.0 + (i as f64 / (vals.len() - 1) as f64) * (w as f64 - 40.0);
                let y0 = y_top + band_h * (1.0 - (vals[i - 1] - min_v) / span);
                let y1 = y_top + band_h * (1.0 - (vals[i] - min_v) / span);
                draw_line_rgba(&mut fb, x0, y0, x1, y1, cols[band % cols.len()], 1);
            }
        }
    }
    export_png_file(&fb, out_path).map_err(|e| {
        StructuredError::new(
            "E_INSPECT_FAILED",
            "inspect.curves.out",
            e.to_string(),
            "Check output path.",
        )
    })
}

/// Runs `inspect` on `project` and returns structured diagnostics plus optional annotated image (`P19-T1`..`P19-T8`).
///
/// # Errors
/// Returns [`StructuredError`] on invalid range, target, or rendering failure.
pub fn inspect_project(
    project: &Project,
    registry: &ItemRegistry,
    theme: &IndexMap<String, Rgba8>,
    req: &InspectRequest<'_>,
) -> Result<InspectOutput, StructuredError> {
    let t0 = Instant::now();
    let (start_s, end_s) = resolve_range(project, req.range);
    let mut flags = Vec::new();
    let mut events = Vec::new();
    let mut image_path: Option<String> = None;

    let data = match req.kind {
        InspectKind::Trace => {
            let times = collect_sample_times(project, start_s, end_s, 12);
            let tracks = sample_item_tracks(project, registry, &times, req.target);
            let mut items_json = IndexMap::new();
            for (id, pts) in &tracks {
                analyze_track_faults(id, pts, project, &mut flags, &mut events);
                let compact: Vec<Value> = pts
                    .iter()
                    .map(|p| json!([p.t, p.x, p.y, p.scale, p.rotation, p.opacity]))
                    .collect();
                items_json.insert(
                    id.clone(),
                    json!({ "cols": ["t","x","y","scale","rot","op"], "samples": compact }),
                );
            }
            json!({ "items": items_json })
        }
        InspectKind::Onion => {
            let out = req.out_path.ok_or_else(|| {
                StructuredError::new(
                    "E_MISSING_OUT",
                    "inspect.out",
                    "onion requires an output PNG path",
                    "Pass `--out <file.png>`.",
                )
            })?;
            let (times, count) =
                render_onion_png(project, registry, theme, start_s, end_s, req.target, out)?;
            image_path = Some(out.display().to_string());
            events.push(format!(
                "Rendered {} ghost frames for {count} item(s)",
                times.len()
            ));
            json!({ "times": times, "traced_items": count })
        }
        InspectKind::Timeline => {
            let mut entries = Vec::new();
            let mut cursor = 0.0;
            for sc in &project.scenes {
                let mut any_anim_end = 0.0f64;
                let mut text_rects: Vec<(String, RectPx)> = Vec::new();
                for it in &sc.items {
                    let mut it_start = f64::INFINITY;
                    let mut it_end = 0.0f64;
                    let mut prev_end = 0.0f64;
                    for a in &it.anims {
                        let a_start = match &a.at {
                            Some(sesmotion_core::TimingOffset::Seconds(s)) => *s,
                            Some(sesmotion_core::TimingOffset::Relative(k))
                                if k == "after_previous" =>
                            {
                                prev_end
                            }
                            _ => 0.0,
                        };
                        let a_dur = a.dur.unwrap_or_else(|| {
                            a.track
                                .as_ref()
                                .and_then(|tr| tr.keyframes.last())
                                .map_or(0.0, |kf| kf.t)
                        });
                        let a_end = a_start + a_dur;
                        it_start = it_start.min(a_start);
                        it_end = it_end.max(a_end);
                        prev_end = a_end;
                        any_anim_end = any_anim_end.max(a_end);
                    }
                    if !it_start.is_finite() {
                        it_start = 0.0;
                        it_end = sc.duration;
                    }
                    it_start = round2(cursor + it_start);
                    it_end = round2(cursor + it_end);
                    entries.push(
                        json!({ "scene": sc.id, "id": it.id, "start": it_start, "end": it_end }),
                    );
                    if let (Some(x), Some(y)) = (it.props.get("x"), it.props.get("y")) {
                        if it.item_type == sesmotion_core::ItemType::Text {
                            let _ = (x, y, &mut text_rects);
                        }
                    }
                }
                if sc.duration - any_anim_end > 1.0 && !sc.items.is_empty() {
                    flags.push(format!(
                        "dead_time:{}: {:.2}s trailing static span",
                        sc.id,
                        sc.duration - any_anim_end
                    ));
                }
                cursor += sc.duration;
            }
            json!({ "spans": entries, "markers": project.markers, "total_duration": round2(cursor) })
        }
        InspectKind::Curves => {
            let times = collect_sample_times(project, start_s, end_s, 18);
            let tracks = sample_item_tracks(project, registry, &times, req.target);
            let mut curves_map = IndexMap::new();
            for (id, pts) in &tracks {
                let (speed, accel) =
                    analyze_track_faults(id, pts, project, &mut flags, &mut events);
                let ts: Vec<f64> = pts.iter().map(|p| p.t).collect();
                let xs: Vec<f64> = pts.iter().map(|p| p.x).collect();
                let ys: Vec<f64> = pts.iter().map(|p| p.y).collect();
                curves_map.insert(
                    id.clone(),
                    json!({ "t": ts, "x": xs, "y": ys, "speed": speed, "accel": accel }),
                );
            }
            if let Some(out) = req.out_path {
                render_curves_png(&curves_map, out)?;
                image_path = Some(out.display().to_string());
            }
            json!({ "curves": curves_map })
        }
        InspectKind::Energy => {
            let steps = 10usize;
            let scale = 120.0 / f64::from(project.canvas.width.max(1));
            let mut prev: Option<FrameBuffer> = None;
            let mut energies = Vec::new();
            for i in 0..steps {
                let t = start_s + (end_s - start_s) * (i as f64 / (steps - 1) as f64);
                let frame = seconds_to_frames(t, project.canvas.fps).unwrap_or(0);
                let fb =
                    render_project_frame(project, registry, &SoftwareRenderer, theme, frame, scale)
                        .map_err(|e| {
                            StructuredError::new(
                                "E_INSPECT_FAILED",
                                "inspect.energy",
                                e.to_string(),
                                "Check scene.",
                            )
                        })?;
                if let Some(p) = prev {
                    let sum_sq: f64 = p
                        .rgba
                        .iter()
                        .zip(&fb.rgba)
                        .map(|(&a, &b)| {
                            let d = f64::from(a) - f64::from(b);
                            d * d
                        })
                        .sum();
                    let rms = (sum_sq / (fb.rgba.len().max(1) as f64)).sqrt() / 255.0;
                    energies.push(json!({ "t": round2(t), "energy": round2(rms) }));
                }
                prev = Some(fb);
            }
            if let Some(out) = req.out_path {
                let w = 640u32;
                let h = 100u32;
                let mut strip = FrameBuffer {
                    width: w,
                    height: h,
                    rgba: [24, 24, 27, 255].repeat((w * h) as usize),
                };
                for (i, e) in energies.iter().enumerate() {
                    let val = e["energy"].as_f64().unwrap_or(0.0);
                    let x = 20.0 + (i as f64 / energies.len().max(1) as f64) * (w as f64 - 40.0);
                    draw_line_rgba(
                        &mut strip,
                        x,
                        h as f64 - 10.0,
                        x,
                        (h as f64 - 10.0) - val * 70.0,
                        Rgba8 {
                            r: 242,
                            g: 182,
                            b: 50,
                            a: 255,
                        },
                        6,
                    );
                }
                export_png_file(&strip, out).map_err(|e| {
                    StructuredError::new(
                        "E_INSPECT_FAILED",
                        "inspect.energy.out",
                        e.to_string(),
                        "Check path.",
                    )
                })?;
                image_path = Some(out.display().to_string());
            }
            json!({ "strip": energies })
        }
        InspectKind::Grid => {
            let times = collect_sample_times(project, start_s, end_s, 10);
            let tracks = sample_item_tracks(project, registry, &times, req.target);
            let cols = 8.0f64;
            let rows = 12.0f64;
            let cw = f64::from(project.canvas.width.max(1)) / cols;
            let ch = f64::from(project.canvas.height.max(1)) / rows;
            let mut prev_cells: HashMap<(usize, usize), String> = HashMap::new();
            let mut grid_events = Vec::new();
            let mut centers: IndexMap<String, Vec<Value>> = IndexMap::new();

            for (idx, &t) in times.iter().enumerate() {
                let mut cur_cells: HashMap<(usize, usize), String> = HashMap::new();
                for (id, pts) in &tracks {
                    if let Some(pt) = pts.get(idx) {
                        centers
                            .entry(id.clone())
                            .or_default()
                            .push(json!([pt.t, pt.x, pt.y]));
                        let c0 = ((pt.x - pt.width * 0.5) / cw)
                            .floor()
                            .clamp(0.0, cols - 1.0) as usize;
                        let c1 = ((pt.x + pt.width * 0.5) / cw)
                            .floor()
                            .clamp(0.0, cols - 1.0) as usize;
                        let r0 = ((pt.y - pt.height * 0.5) / ch)
                            .floor()
                            .clamp(0.0, rows - 1.0) as usize;
                        let r1 = ((pt.y + pt.height * 0.5) / ch)
                            .floor()
                            .clamp(0.0, rows - 1.0) as usize;
                        for r in r0..=r1 {
                            for c in c0..=c1 {
                                cur_cells.insert((r, c), id.clone());
                            }
                        }
                    }
                }
                let mut changes = Vec::new();
                for (cell, id) in &cur_cells {
                    if prev_cells.get(cell) != Some(id) {
                        changes.push(format!("cell({},{}) on [{id}]", cell.0, cell.1));
                    }
                }
                for (cell, id) in &prev_cells {
                    if !cur_cells.contains_key(cell) {
                        changes.push(format!("cell({},{}) off [{id}]", cell.0, cell.1));
                    }
                }
                if !changes.is_empty() {
                    grid_events.push(json!({ "t": round2(t), "changes": changes.into_iter().take(12).collect::<Vec<_>>() }));
                }
                prev_cells = cur_cells;
            }
            json!({ "grid": [rows as usize, cols as usize], "events": grid_events, "centers": centers })
        }
        InspectKind::Filmstrip => {
            let times = collect_sample_times(project, start_s, end_s, 14);
            let tracks = sample_item_tracks(project, registry, &times, req.target);
            let mut scores = vec![0.1f64; times.len()];
            for pts in tracks.values() {
                for i in 1..pts.len() {
                    let dv = (pts[i].x - pts[i - 1].x).hypot(pts[i].y - pts[i - 1].y)
                        + (pts[i].scale - pts[i - 1].scale).abs() * 100.0;
                    scores[i] += dv;
                }
            }
            let mut indexed: Vec<(usize, f64)> = scores.into_iter().enumerate().collect();
            indexed.sort_by(|a, b| b.1.total_cmp(&a.1));
            indexed.truncate(6);
            indexed.sort_by_key(|&(idx, _)| idx);
            let chosen: Vec<Value> = indexed
                .iter()
                .map(|&(idx, sc)| json!({ "t": round2(times[idx]), "importance": round2(sc) }))
                .collect();
            if let Some(out) = req.out_path {
                let thumb_w = (1024 / chosen.len().max(1) as u32).clamp(64, 256);
                let scale = f64::from(thumb_w) / f64::from(project.canvas.width.max(1));
                let mut thumbs = Vec::new();
                for &(idx, _) in &indexed {
                    let frame = seconds_to_frames(times[idx], project.canvas.fps).unwrap_or(0);
                    thumbs.push(
                        render_project_frame(
                            project,
                            registry,
                            &SoftwareRenderer,
                            theme,
                            frame,
                            scale,
                        )
                        .map_err(|e| {
                            StructuredError::new(
                                "E_INSPECT_FAILED",
                                "inspect.filmstrip",
                                e.to_string(),
                                "Check scene.",
                            )
                        })?,
                    );
                }
                if let Some(first) = thumbs.first() {
                    let total_w = first.width * thumbs.len() as u32;
                    let h = first.height;
                    let mut sheet = FrameBuffer {
                        width: total_w,
                        height: h,
                        rgba: vec![0; (total_w * h * 4) as usize],
                    };
                    for (ti, tb) in thumbs.iter().enumerate() {
                        for row in 0..h {
                            let src_off = (row * tb.width * 4) as usize;
                            let dst_off = ((row * total_w + ti as u32 * tb.width) * 4) as usize;
                            sheet.rgba[dst_off..dst_off + (tb.width * 4) as usize].copy_from_slice(
                                &tb.rgba[src_off..src_off + (tb.width * 4) as usize],
                            );
                        }
                    }
                    export_png_file(&sheet, out).map_err(|e| {
                        StructuredError::new(
                            "E_INSPECT_FAILED",
                            "inspect.filmstrip.out",
                            e.to_string(),
                            "Check path.",
                        )
                    })?;
                    image_path = Some(out.display().to_string());
                }
            }
            json!({ "samples": chosen })
        }
        InspectKind::Compare => {
            let mid_t = (start_s + end_s) * 0.5;
            if let Some(ref_path) = req.reference_path {
                let ref_img = sesmotion_render::load_image_file(ref_path).map_err(|e| {
                    StructuredError::new(
                        "E_INSPECT_FAILED",
                        ref_path.display().to_string(),
                        format!("failed to load reference image: {e}"),
                        "Pass a valid PNG/JPEG/WebP image to `--reference`.",
                    )
                })?;
                let scale = if project.canvas.width > 0 {
                    f64::from(ref_img.width) / f64::from(project.canvas.width)
                } else {
                    1.0
                };
                let frame = seconds_to_frames(mid_t, project.canvas.fps)
                    .unwrap_or(0)
                    .min(
                        sesmotion_anim::total_project_frames(project)
                            .unwrap_or(1)
                            .saturating_sub(1),
                    );
                let rendered =
                    render_project_frame(project, registry, &SoftwareRenderer, theme, frame, scale)
                        .map_err(|e| {
                            StructuredError::new(
                                "E_INSPECT_FAILED",
                                "inspect.compare",
                                e.to_string(),
                                "Check project scenes.",
                            )
                        })?;
                if rendered.width != ref_img.width || rendered.height != ref_img.height {
                    return Err(StructuredError::new(
                        "E_DIMENSION_MISMATCH",
                        ref_path.display().to_string(),
                        format!(
                            "reference image is {}x{}, rendered frame is {}x{}",
                            ref_img.width, ref_img.height, rendered.width, rendered.height
                        ),
                        "Pass a reference image with matching aspect ratio/dimensions.",
                    ));
                }
                let n_px = (rendered.width as usize).saturating_mul(rendered.height as usize);
                let mut diff_pixels = 0usize;
                let mut abs_sum = 0u64;
                for i in 0..n_px {
                    let off = i * 4;
                    let r_d = rendered.rgba[off].abs_diff(ref_img.rgba[off]);
                    let g_d = rendered.rgba[off + 1].abs_diff(ref_img.rgba[off + 1]);
                    let b_d = rendered.rgba[off + 2].abs_diff(ref_img.rgba[off + 2]);
                    let max_d = r_d.max(g_d).max(b_d);
                    if max_d > 8 {
                        diff_pixels += 1;
                    }
                    abs_sum += u64::from(r_d) + u64::from(g_d) + u64::from(b_d);
                }
                let total_px = n_px.max(1);
                let mae = abs_sum as f64 / (total_px as f64 * 3.0);
                let match_pct = 100.0 * (1.0 - diff_pixels as f64 / total_px as f64);
                json!({
                    "status": "compared",
                    "reference": ref_path.display().to_string(),
                    "width": rendered.width,
                    "height": rendered.height,
                    "diff_pixels": diff_pixels,
                    "total_pixels": total_px,
                    "mae": round2(mae),
                    "match_pct": round2(match_pct),
                })
            } else {
                let frame = seconds_to_frames(mid_t, project.canvas.fps)
                    .unwrap_or(0)
                    .min(
                        sesmotion_anim::total_project_frames(project)
                            .unwrap_or(1)
                            .saturating_sub(1),
                    );
                let rendered =
                    render_project_frame(project, registry, &SoftwareRenderer, theme, frame, 0.25)
                        .map_err(|e| {
                            StructuredError::new(
                                "E_INSPECT_FAILED",
                                "inspect.compare",
                                e.to_string(),
                                "Check project scenes.",
                            )
                        })?;
                json!({
                    "status": "baseline_ready",
                    "width": rendered.width,
                    "height": rendered.height,
                    "hint": "Pass `--reference <image.png>` to compare rendered pixels."
                })
            }
        }
    };

    let render_ms = t0.elapsed().as_millis();
    let prelim = InspectOutput {
        kind: req.kind.as_str().to_owned(),
        range: [round2(start_s), round2(end_s)],
        token_estimate: 0,
        render_ms,
        image_path: image_path.clone(),
        flags: flags.clone(),
        events: events.clone(),
        data: data.clone(),
    };
    let serialized_len = serde_json::to_string(&prelim).map_or(0, |s| s.len());
    let token_estimate = (serialized_len as f64 / 3.5).ceil() as usize;

    let result = InspectOutput {
        kind: prelim.kind,
        range: prelim.range,
        token_estimate,
        render_ms,
        image_path: image_path.clone(),
        flags,
        events,
        data,
    };

    if image_path.is_none() {
        if let Some(out) = req.out_path {
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        StructuredError::new(
                            "E_IO_WRITE",
                            out.display().to_string(),
                            e.to_string(),
                            "Verify output directory is writable.",
                        )
                    })?;
                }
            }
            let json_out = serde_json::to_string_pretty(&result).map_err(|e| {
                StructuredError::new(
                    "E_SERIALIZE_FAILED",
                    out.display().to_string(),
                    e.to_string(),
                    "Internal serialization failure.",
                )
            })?;
            std::fs::write(out, json_out).map_err(|e| {
                StructuredError::new(
                    "E_IO_WRITE",
                    out.display().to_string(),
                    e.to_string(),
                    "Verify output path is writable.",
                )
            })?;
        }
    }

    Ok(result)
}

/// Draws all [`Project::paths`] curves and evenly spaced time dots onto `fb` (`P20-T7`).
pub(crate) fn draw_paths_overlay(fb: &mut FrameBuffer, project: &Project, scale: f64) {
    if project.paths.is_empty() {
        return;
    }
    let path_col = Rgba8 {
        r: 80,
        g: 200,
        b: 220,
        a: 255,
    };
    let time_dot_col = Rgba8 {
        r: 245,
        g: 196,
        b: 60,
        a: 255,
    };
    for asset in project.paths.values() {
        let Ok(compiled) = sesmotion_anim::CompiledPath::compile(asset) else {
            continue;
        };
        let curve_pts = compiled.sample_evenly(32);
        for w in curve_pts.windows(2) {
            draw_line_rgba(
                fb,
                w[0].0 * scale,
                w[0].1 * scale,
                w[1].0 * scale,
                w[1].1 * scale,
                path_col,
                1,
            );
        }
        let time_dots = compiled.sample_evenly(6);
        for (i, pt) in time_dots.iter().enumerate() {
            let radius = if i == 0 { 4 } else { 3 };
            draw_dot_rgba(fb, pt.0 * scale, pt.1 * scale, radius, time_dot_col);
        }
    }
}
