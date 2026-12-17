//! Deterministic pure-Rust software rasterizer implementing [`Renderer`].

use crate::bitmap_font::glyph_5x7;
use crate::display_list::{
    DisplayList, DrawOp, DrawShape, GradientStop, ImageData, ImageFit, LinearGradient, Paint,
    RadialGradient, Rgba8, Stroke,
};
use crate::effects::{
    apply_polygon_mask, composite_rgba_over, gaussian_blur_rgba, tint_alpha_mask,
};
use crate::renderer::{FrameBuffer, RenderError, Renderer};
use sesmotion_layout::{RectPx, TextLayout, Transform2D};

/// Pure-Rust anti-aliased RGBA8 software rasterizer.
#[derive(Debug, Default, Clone, Copy)]
pub struct SoftwareRenderer;

impl Renderer for SoftwareRenderer {
    fn render(&self, list: &DisplayList) -> Result<FrameBuffer, RenderError> {
        if list.width == 0 || list.height == 0 {
            return Err(RenderError::InvalidDimensions {
                width: list.width,
                height: list.height,
            });
        }
        let pixel_count = (list.width as usize)
            .checked_mul(list.height as usize)
            .ok_or(RenderError::InvalidDimensions {
                width: list.width,
                height: list.height,
            })?;
        let byte_len = pixel_count
            .checked_mul(4)
            .ok_or(RenderError::InvalidDimensions {
                width: list.width,
                height: list.height,
            })?;

        let mut rgba = vec![0_u8; byte_len];
        for px in rgba.as_chunks_mut::<4>().0 {
            px[0] = list.background.r;
            px[1] = list.background.g;
            px[2] = list.background.b;
            px[3] = list.background.a;
        }

        for op in &list.ops {
            rasterize_op(op, list.width, list.height, &mut rgba);
        }

        Ok(FrameBuffer {
            width: list.width,
            height: list.height,
            rgba,
        })
    }
}

fn rasterize_op(op: &DrawOp, canvas_w: u32, canvas_h: u32, rgba: &mut [u8]) {
    if op.transform.opacity <= 0.0 || op.transform.scale <= 0.0 {
        return;
    }
    if op.effects.is_empty() && !matches!(op.shape, DrawShape::Group { .. }) {
        rasterize_op_direct(op, canvas_w, canvas_h, rgba);
        return;
    }

    let only_grain = op.effects.blur_radius <= 0.0
        && op.effects.shadow.is_none()
        && op.effects.glow.is_none()
        && op.effects.mask_polygon.is_none()
        && op.effects.blend_mode == crate::effects::BlendMode::Normal
        && op.effects.skew_x.abs() <= 1e-6
        && op.effects.skew_y.abs() <= 1e-6
        && op.effects.bend_amount.abs() <= 1e-6
        && op.effects.bend_s.abs() <= 1e-6
        && op.effects.grain_amount > 1e-6
        && !matches!(op.shape, DrawShape::Group { .. });
    if only_grain {
        rasterize_op_direct(op, canvas_w, canvas_h, rgba);
        let bounds = op_pixel_bounds(op, canvas_w, canvas_h);
        apply_fast_grain_bounds(
            rgba,
            canvas_w,
            bounds,
            op.effects.grain_amount,
            op.effects.grain_scale,
            op.effects.grain_seed,
        );
        return;
    }

    let mut offscreen = vec![0_u8; rgba.len()];
    rasterize_op_direct(op, canvas_w, canvas_h, &mut offscreen);

    warp_offscreen_if_needed(&mut offscreen, canvas_w, canvas_h, &op.effects);

    if let Some(poly) = &op.effects.mask_polygon {
        apply_polygon_mask(&mut offscreen, canvas_w, canvas_h, poly);
    }

    if let Some(shadow) = op.effects.shadow {
        let mut sh = tint_alpha_mask(&offscreen, shadow.color);
        gaussian_blur_rgba(&mut sh, canvas_w, canvas_h, shadow.blur);
        composite_rgba_over(
            rgba,
            canvas_w,
            canvas_h,
            &sh,
            shadow.offset_x.round() as i32,
            shadow.offset_y.round() as i32,
        );
    }

    if let Some(glow) = op.effects.glow {
        let mut gl = tint_alpha_mask(&offscreen, glow.color);
        gaussian_blur_rgba(&mut gl, canvas_w, canvas_h, glow.blur);
        composite_rgba_over(rgba, canvas_w, canvas_h, &gl, 0, 0);
    }

    if op.effects.blur_radius > 0.0 {
        gaussian_blur_rgba(&mut offscreen, canvas_w, canvas_h, op.effects.blur_radius);
    }

    if op.effects.grain_amount > 1e-6 {
        apply_fast_grain(
            &mut offscreen,
            canvas_w,
            canvas_h,
            op.effects.grain_amount,
            op.effects.grain_scale,
            op.effects.grain_seed,
        );
    }

    if op.effects.blend_mode == crate::effects::BlendMode::Normal {
        composite_rgba_over(rgba, canvas_w, canvas_h, &offscreen, 0, 0);
    } else {
        composite_rgba_blended(rgba, &offscreen, op.effects.blend_mode);
    }
}

fn composite_rgba_blended(dst: &mut [u8], src: &[u8], mode: crate::effects::BlendMode) {
    use crate::effects::BlendMode;
    for (d, s) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0.iter())
    {
        let sa = f64::from(s[3]) / 255.0;
        if sa <= 0.0 {
            continue;
        }
        let da = f64::from(d[3]) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            continue;
        }
        for c in 0..3 {
            let sc = f64::from(s[c]) / 255.0;
            let dc = f64::from(d[c]) / 255.0;
            let blended = match mode {
                BlendMode::Normal => sc,
                BlendMode::Multiply => sc * dc,
                BlendMode::Screen => 1.0 - (1.0 - sc) * (1.0 - dc),
                BlendMode::Overlay => {
                    if dc < 0.5 {
                        2.0 * sc * dc
                    } else {
                        1.0 - 2.0 * (1.0 - sc) * (1.0 - dc)
                    }
                }
                BlendMode::Add => (sc + dc).min(1.0),
                BlendMode::Darken => sc.min(dc),
                BlendMode::Lighten => sc.max(dc),
                BlendMode::Difference => (dc - sc).abs(),
                BlendMode::SoftLight => {
                    if sc <= 0.5 {
                        dc - (1.0 - 2.0 * sc) * dc * (1.0 - dc)
                    } else {
                        let d_fn = if dc <= 0.25 {
                            ((16.0 * dc - 12.0) * dc + 4.0) * dc
                        } else {
                            dc.sqrt()
                        };
                        dc + (2.0 * sc - 1.0) * (d_fn - dc)
                    }
                }
                BlendMode::HardLight => {
                    if sc <= 0.5 {
                        2.0 * sc * dc
                    } else {
                        1.0 - 2.0 * (1.0 - sc) * (1.0 - dc)
                    }
                }
            };
            // Porter-Duff source-over with blended color where both overlap.
            let mixed = sc * (1.0 - da) + blended * da;
            let out_c = (mixed * sa + dc * da * (1.0 - sa)) / out_a;
            d[c] = (out_c.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        d[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

fn rasterize_op_direct(op: &DrawOp, canvas_w: u32, canvas_h: u32, rgba: &mut [u8]) {
    match &op.shape {
        DrawShape::Rect {
            rect,
            corner_radius,
            fill,
            stroke,
        } => {
            rasterize_shape_sdf(
                canvas_w,
                canvas_h,
                rgba,
                &op.transform,
                *rect,
                fill.as_ref(),
                stroke.as_ref(),
                |lx, ly| sdf_rounded_rect(lx, ly, *rect, *corner_radius),
            );
        }
        DrawShape::Ellipse { rect, fill, stroke } => {
            rasterize_shape_sdf(
                canvas_w,
                canvas_h,
                rgba,
                &op.transform,
                *rect,
                fill.as_ref(),
                stroke.as_ref(),
                |lx, ly| sdf_ellipse(lx, ly, *rect),
            );
        }
        DrawShape::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
        } => {
            let min_x = x1.min(*x2) - stroke.width;
            let min_y = y1.min(*y2) - stroke.width;
            let max_x = x1.max(*x2) + stroke.width;
            let max_y = y1.max(*y2) + stroke.width;
            let bounds = RectPx {
                x: min_x,
                y: min_y,
                width: (max_x - min_x).max(1.0),
                height: (max_y - min_y).max(1.0),
            };
            rasterize_line(
                canvas_w,
                canvas_h,
                rgba,
                &op.transform,
                bounds,
                *x1,
                *y1,
                *x2,
                *y2,
                stroke,
            );
        }
        DrawShape::Polygon {
            subpaths,
            closed,
            even_odd,
            fill,
            stroke,
        } => {
            rasterize_polygon(
                canvas_w,
                canvas_h,
                rgba,
                &op.transform,
                subpaths,
                *closed,
                *even_odd,
                fill.as_ref(),
                stroke.as_ref(),
            );
        }
        DrawShape::Text {
            rect,
            layout,
            color,
            highlight_color,
            weight,
            font_name,
        } => {
            rasterize_text(
                canvas_w,
                canvas_h,
                rgba,
                &op.transform,
                *rect,
                layout,
                *color,
                *highlight_color,
                *weight,
                font_name.as_deref(),
            );
        }
        DrawShape::Image { rect, image, fit } => {
            rasterize_image(canvas_w, canvas_h, rgba, &op.transform, *rect, image, *fit);
        }
        DrawShape::Group { ops, clip_rect } => {
            for child in ops {
                rasterize_op(child, canvas_w, canvas_h, rgba);
            }
            if let Some(clip) = clip_rect {
                let min_x = clip.x.floor() as i32;
                let min_y = clip.y.floor() as i32;
                let max_x = (clip.x + clip.width).ceil() as i32;
                let max_y = (clip.y + clip.height).ceil() as i32;
                for y in 0..canvas_h as i32 {
                    for x in 0..canvas_w as i32 {
                        if x < min_x || x >= max_x || y < min_y || y >= max_y {
                            let off = ((y as u32 * canvas_w + x as u32) * 4) as usize;
                            if let Some(px) = rgba.get_mut(off..off + 4) {
                                px.fill(0);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_image(
    canvas_w: u32,
    canvas_h: u32,
    rgba: &mut [u8],
    transform: &Transform2D,
    rect: RectPx,
    image: &ImageData,
    fit: ImageFit,
) {
    if image.width == 0 || image.height == 0 || rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let img_w = f64::from(image.width);
    let img_h = f64::from(image.height);
    let (draw_w, draw_h) = match fit {
        ImageFit::Fill => (rect.width, rect.height),
        ImageFit::Contain => {
            let s = (rect.width / img_w).min(rect.height / img_h);
            (img_w * s, img_h * s)
        }
        ImageFit::Cover => {
            let s = (rect.width / img_w).max(rect.height / img_h);
            (img_w * s, img_h * s)
        }
    };
    let draw_x = rect.x + (rect.width - draw_w) * 0.5;
    let draw_y = rect.y + (rect.height - draw_h) * 0.5;

    let (min_px, min_py, max_px, max_py) =
        transformed_bounds(rect, transform, 1.5, canvas_w, canvas_h);

    for py in min_py..=max_py {
        for px in min_px..=max_px {
            let (lx, ly) = inverse_transform(f64::from(px) + 0.5, f64::from(py) + 0.5, transform);
            if lx < rect.x || lx >= rect.x + rect.width || ly < rect.y || ly >= rect.y + rect.height
            {
                continue;
            }
            if lx < draw_x || lx >= draw_x + draw_w || ly < draw_y || ly >= draw_y + draw_h {
                continue;
            }
            let u = ((lx - draw_x) / draw_w).clamp(0.0, 1.0);
            let v = ((ly - draw_y) / draw_h).clamp(0.0, 1.0);
            let sx = ((u * (img_w - 1.0)).round() as u32).min(image.width - 1);
            let sy = ((v * (img_h - 1.0)).round() as u32).min(image.height - 1);
            let idx = ((sy as usize) * (image.width as usize) + (sx as usize)) * 4;
            if idx + 3 < image.rgba.len() {
                let c = Rgba8 {
                    r: image.rgba[idx],
                    g: image.rgba[idx + 1],
                    b: image.rgba[idx + 2],
                    a: image.rgba[idx + 3],
                };
                blend_pixel(rgba, canvas_w, px, py, c, transform.opacity);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_text(
    canvas_w: u32,
    canvas_h: u32,
    rgba: &mut [u8],
    transform: &Transform2D,
    rect: RectPx,
    layout: &TextLayout,
    color: Rgba8,
    highlight_color: Option<Rgba8>,
    weight: i64,
    font_name: Option<&str>,
) {
    use ab_glyph::Font;
    let ttf = font_name.and_then(|name| crate::fonts::resolve_font(name, weight));
    let glyph_h = (layout.font_size * 0.72).max(4.0);
    let bold_pad = if weight >= 600 { 0.15 } else { 0.0 };

    for line in &layout.lines {
        for glyph in &line.glyphs {
            let gx = rect.x + glyph.x;
            let gy = rect.y + glyph.y + (layout.line_height_px - glyph_h) * 0.5;
            let gw = (glyph.advance * 0.85).max(3.0);

            if glyph.is_highlighted {
                if let Some(hl) = highlight_color {
                    let hl_rect = RectPx {
                        x: gx - 1.0,
                        y: gy - 1.0,
                        width: glyph.advance + 2.0,
                        height: glyph_h + 2.0,
                    };
                    rasterize_shape_sdf(
                        canvas_w,
                        canvas_h,
                        rgba,
                        transform,
                        hl_rect,
                        Some(&Paint::Solid(hl)),
                        None,
                        |lx, ly| sdf_rounded_rect(lx, ly, hl_rect, 2.0),
                    );
                }
            }

            if glyph.ch == ' ' {
                continue;
            }
            if let Some(ref font) = ttf {
                let scale =
                    crate::fonts::cap_height_scale(font, layout.font_size * transform.scale);
                let n_lines = layout.lines.len().max(1) as f64;
                let line_step = layout.font_size * 1.2;
                let block_h = (n_lines - 1.0) * line_step + layout.font_size;
                let block_top_y = rect.y + (rect.height - block_h) * 0.5;
                let base_y = block_top_y + glyph.y + layout.font_size;
                let (tx, ty) = forward_transform(gx, base_y, transform);
                let positioned = font
                    .glyph_id(glyph.ch)
                    .with_scale_and_position(scale, ab_glyph::point(tx as f32, ty as f32));
                if let Some(outlined) = font.outline_glyph(positioned) {
                    let bounds = outlined.px_bounds();
                    let rad = transform.rotation_deg.to_radians();
                    let has_rot = rad.abs() > 1e-6;
                    let (sin_a, cos_a) = rad.sin_cos();
                    let mut eff_color = color;
                    eff_color.a =
                        (f64::from(color.a) * transform.opacity.clamp(0.0, 1.0)).round() as u8;
                    if eff_color.a == 0 {
                        continue;
                    }
                    outlined.draw(|px, py, cov| {
                        let gx_px = f64::from(bounds.min.x.floor()) + f64::from(px);
                        let gy_px = f64::from(bounds.min.y.floor()) + f64::from(py);
                        let (cx, cy) = if has_rot {
                            let ox = gx_px - tx;
                            let oy = gy_px - ty;
                            (
                                (ox * cos_a - oy * sin_a + tx).round() as i32,
                                (ox * sin_a + oy * cos_a + ty).round() as i32,
                            )
                        } else {
                            (gx_px as i32, gy_px as i32)
                        };
                        if cx >= 0 && cy >= 0 && (cx as u32) < canvas_w && (cy as u32) < canvas_h {
                            let c = f64::from(cov.clamp(0.0, 1.0));
                            if c > 0.0 {
                                blend_pixel(rgba, canvas_w, cx as u32, cy as u32, eff_color, c);
                            }
                        }
                    });
                }
                continue;
            }
            let bitmap = glyph_5x7(glyph.ch);
            let cell_w = gw / 5.0;
            let cell_h = glyph_h / 7.0;
            for (row_i, &row_bits) in bitmap.iter().enumerate() {
                for col_i in 0..5 {
                    if (row_bits >> (4 - col_i)) & 1 == 1 {
                        let cell_rect = RectPx {
                            x: gx + (col_i as f64) * cell_w,
                            y: gy + (row_i as f64) * cell_h,
                            width: cell_w * (1.0 + bold_pad),
                            height: cell_h,
                        };
                        rasterize_shape_sdf(
                            canvas_w,
                            canvas_h,
                            rgba,
                            transform,
                            cell_rect,
                            Some(&Paint::Solid(color)),
                            None,
                            |lx, ly| sdf_rounded_rect(lx, ly, cell_rect, 0.0),
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_shape_sdf<F>(
    canvas_w: u32,
    canvas_h: u32,
    rgba: &mut [u8],
    transform: &Transform2D,
    rect: RectPx,
    fill: Option<&Paint>,
    stroke: Option<&Stroke>,
    sdf: F,
) where
    F: Fn(f64, f64) -> f64,
{
    let stroke_pad = stroke.map_or(0.0, |s| s.width * 0.5 + 1.5);
    let (min_px, min_py, max_px, max_py) =
        transformed_bounds(rect, transform, stroke_pad + 1.5, canvas_w, canvas_h);
    let is_identity_xform =
        transform.rotation_deg.abs() < 1e-9 && (transform.scale - 1.0).abs() < 1e-9;

    for py in min_py..=max_py {
        let cy = f64::from(py) + 0.5;
        for px in min_px..=max_px {
            let cx = f64::from(px) + 0.5;
            let (lx, ly) = if is_identity_xform {
                (cx, cy)
            } else {
                inverse_transform(cx, cy, transform)
            };
            let dist = sdf(lx, ly);

            if let Some(paint) = fill {
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let c = sample_paint(paint, lx, ly, rect);
                    blend_pixel(rgba, canvas_w, px, py, c, cov * transform.opacity);
                }
            }

            if let Some(st) = stroke {
                let half_w = st.width * 0.5;
                let stroke_dist = dist.abs() - half_w;
                let cov = (0.5 - stroke_dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let c = sample_paint(&st.paint, lx, ly, rect);
                    blend_pixel(rgba, canvas_w, px, py, c, cov * transform.opacity);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_line(
    canvas_w: u32,
    canvas_h: u32,
    rgba: &mut [u8],
    transform: &Transform2D,
    bounds: RectPx,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    stroke: &Stroke,
) {
    let (min_px, min_py, max_px, max_py) =
        transformed_bounds(bounds, transform, stroke.width + 2.0, canvas_w, canvas_h);
    let half_w = stroke.width * 0.5;

    for py in min_py..=max_py {
        for px in min_px..=max_px {
            let (lx, ly) = inverse_transform(f64::from(px) + 0.5, f64::from(py) + 0.5, transform);
            let dist = sdf_segment(lx, ly, x1, y1, x2, y2) - half_w;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                let c = sample_paint(&stroke.paint, lx, ly, bounds);
                blend_pixel(rgba, canvas_w, px, py, c, cov * transform.opacity);
            }
        }
    }
}

fn inverse_transform(px: f64, py: f64, t: &Transform2D) -> (f64, f64) {
    let dx = px - t.x;
    let dy = py - t.y;
    let rad = -t.rotation_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let rx = dx * cos_a - dy * sin_a;
    let ry = dx * sin_a + dy * cos_a;
    (t.x + rx / t.scale, t.y + ry / t.scale)
}

fn forward_transform(lx: f64, ly: f64, t: &Transform2D) -> (f64, f64) {
    let dx = (lx - t.x) * t.scale;
    let dy = (ly - t.y) * t.scale;
    let rad = t.rotation_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    (t.x + dx * cos_a - dy * sin_a, t.y + dx * sin_a + dy * cos_a)
}

fn transformed_bounds(
    rect: RectPx,
    t: &Transform2D,
    pad: f64,
    canvas_w: u32,
    canvas_h: u32,
) -> (u32, u32, u32, u32) {
    let corners = [
        (rect.x - pad, rect.y - pad),
        (rect.x + rect.width + pad, rect.y - pad),
        (rect.x + rect.width + pad, rect.y + rect.height + pad),
        (rect.x - pad, rect.y + rect.height + pad),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (cx, cy) in corners {
        let (tx, ty) = forward_transform(cx, cy, t);
        min_x = min_x.min(tx);
        min_y = min_y.min(ty);
        max_x = max_x.max(tx);
        max_y = max_y.max(ty);
    }

    let x0 = (min_x.floor().max(0.0) as u32).min(canvas_w.saturating_sub(1));
    let y0 = (min_y.floor().max(0.0) as u32).min(canvas_h.saturating_sub(1));
    let x1 = (max_x.ceil().max(0.0) as u32).min(canvas_w.saturating_sub(1));
    let y1 = (max_y.ceil().max(0.0) as u32).min(canvas_h.saturating_sub(1));
    (x0, y0, x1, y1)
}

fn sdf_rounded_rect(px: f64, py: f64, rect: RectPx, corner_radius: f64) -> f64 {
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    let hw = rect.width * 0.5;
    let hh = rect.height * 0.5;
    let r = corner_radius.clamp(0.0, hw.min(hh));
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn sdf_ellipse(px: f64, py: f64, rect: RectPx) -> f64 {
    let rx = (rect.width * 0.5).max(0.001);
    let ry = (rect.height * 0.5).max(0.001);
    let cx = rect.x + rx;
    let cy = rect.y + ry;
    let nx = (px - cx) / rx;
    let ny = (py - cy) / ry;
    let len = (nx * nx + ny * ny).sqrt();
    if len <= 0.0 {
        return -rx.min(ry);
    }
    let avg_r = rx.min(ry);
    (len - 1.0) * avg_r
}

fn sdf_segment(px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let wx = px - x1;
    let wy = py - y1;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq <= 1e-12 {
        0.0
    } else {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    };
    let proj_x = x1 + t * vx;
    let proj_y = y1 + t * vy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}

fn sample_paint(paint: &Paint, x: f64, y: f64, rect: RectPx) -> Rgba8 {
    match paint {
        Paint::Solid(c) => *c,
        Paint::LinearGradient(grad) => sample_linear_gradient(grad, x, y, rect),
        Paint::RadialGradient(grad) => sample_radial_gradient(grad, x, y, rect),
    }
}

fn sample_gradient_stops(stops: &[GradientStop], t: f64) -> Rgba8 {
    if stops.is_empty() {
        return Rgba8::TRANSPARENT;
    }
    if stops.len() == 1 {
        return stops[0].color;
    }
    let first = &stops[0];
    if t <= first.offset {
        return first.color;
    }
    for pair in stops.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        if t <= b.offset {
            let span = (b.offset - a.offset).max(1e-9);
            let f = ((t - a.offset) / span).clamp(0.0, 1.0);
            return lerp_rgba(a.color, b.color, f);
        }
    }
    stops[stops.len() - 1].color
}

fn sample_linear_gradient(grad: &LinearGradient, x: f64, y: f64, rect: RectPx) -> Rgba8 {
    let rad = grad.angle_deg.to_radians();
    let dx = rad.cos();
    let dy = rad.sin();
    let nx = if rect.width > 0.0 {
        (x - rect.x) / rect.width - 0.5
    } else {
        0.0
    };
    let ny = if rect.height > 0.0 {
        (y - rect.y) / rect.height - 0.5
    } else {
        0.0
    };
    let t = (nx * dx + ny * dy + 0.5).clamp(0.0, 1.0);
    sample_gradient_stops(&grad.stops, t)
}

fn sample_radial_gradient(grad: &RadialGradient, x: f64, y: f64, rect: RectPx) -> Rgba8 {
    let nx = if rect.width > 0.0 {
        (x - rect.x) / rect.width
    } else {
        0.5
    };
    let ny = if rect.height > 0.0 {
        (y - rect.y) / rect.height
    } else {
        0.5
    };
    let dist = ((nx - grad.cx).powi(2) + (ny - grad.cy).powi(2)).sqrt() / grad.r.max(1e-6);
    sample_gradient_stops(&grad.stops, dist.clamp(0.0, 1.0))
}

fn lerp_rgba(a: Rgba8, b: Rgba8, t: f64) -> Rgba8 {
    let lerp_ch = |c1: u8, c2: u8| -> u8 {
        let v = f64::from(c1) + (f64::from(c2) - f64::from(c1)) * t;
        v.round().clamp(0.0, 255.0) as u8
    };
    Rgba8 {
        r: lerp_ch(a.r, b.r),
        g: lerp_ch(a.g, b.g),
        b: lerp_ch(a.b, b.b),
        a: lerp_ch(a.a, b.a),
    }
}

fn blend_pixel(rgba: &mut [u8], canvas_w: u32, x: u32, y: u32, src: Rgba8, coverage: f64) {
    let idx = ((y as usize) * (canvas_w as usize) + (x as usize)) * 4;
    if idx + 3 >= rgba.len() {
        return;
    }
    let sa = (f64::from(src.a) / 255.0) * coverage.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    if sa >= 1.0 - 1e-6 {
        rgba[idx] = src.r;
        rgba[idx + 1] = src.g;
        rgba[idx + 2] = src.b;
        rgba[idx + 3] = 255;
        return;
    }
    let da = f64::from(rgba[idx + 3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    for ch in 0..3 {
        let sc = f64::from(match ch {
            0 => src.r,
            1 => src.g,
            _ => src.b,
        }) / 255.0;
        let dc = f64::from(rgba[idx + ch]) / 255.0;
        let out_c = (sc * sa + dc * da * (1.0 - sa)) / out_a;
        rgba[idx + ch] = (out_c * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[allow(clippy::too_many_arguments)]
fn rasterize_polygon(
    canvas_w: u32,
    canvas_h: u32,
    rgba: &mut [u8],
    transform: &Transform2D,
    subpaths: &[Vec<[f64; 2]>],
    closed: bool,
    even_odd: bool,
    fill: Option<&Paint>,
    stroke: Option<&Stroke>,
) {
    if subpaths.is_empty() {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for path in subpaths {
        for &[px, py] in path {
            min_x = min_x.min(px);
            min_y = min_y.min(py);
            max_x = max_x.max(px);
            max_y = max_y.max(py);
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return;
    }

    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let pivot_x = if transform.x.abs() > 1e-6 || transform.y.abs() > 1e-6 {
        transform.x
    } else {
        cx
    };
    let pivot_y = if transform.x.abs() > 1e-6 || transform.y.abs() > 1e-6 {
        transform.y
    } else {
        cy
    };
    let rad = transform.rotation_deg.to_radians();
    let cos_r = rad.cos();
    let sin_r = rad.sin();
    let map_pt = |p: [f64; 2]| -> [f64; 2] {
        let dx = (p[0] - pivot_x) * transform.scale;
        let dy = (p[1] - pivot_y) * transform.scale;
        [
            pivot_x + (dx * cos_r - dy * sin_r),
            pivot_y + (dx * sin_r + dy * cos_r),
        ]
    };

    let mapped: Vec<Vec<[f64; 2]>> = subpaths
        .iter()
        .map(|p| p.iter().copied().map(map_pt).collect())
        .collect();

    let mut t_min_x = f64::INFINITY;
    let mut t_min_y = f64::INFINITY;
    let mut t_max_x = f64::NEG_INFINITY;
    let mut t_max_y = f64::NEG_INFINITY;
    for path in &mapped {
        for &[px, py] in path {
            t_min_x = t_min_x.min(px);
            t_min_y = t_min_y.min(py);
            t_max_x = t_max_x.max(px);
            t_max_y = t_max_y.max(py);
        }
    }

    if let Some(paint) = fill {
        let bounds = RectPx {
            x: t_min_x,
            y: t_min_y,
            width: (t_max_x - t_min_x).max(1.0),
            height: (t_max_y - t_min_y).max(1.0),
        };
        let x0 = (t_min_x.floor().max(0.0) as u32).min(canvas_w);
        let x1 = (t_max_x.ceil().max(0.0) as u32).min(canvas_w);
        let y0 = (t_min_y.floor().max(0.0) as u32).min(canvas_h);
        let y1 = (t_max_y.ceil().max(0.0) as u32).min(canvas_h);

        for py in y0..y1 {
            let sy = f64::from(py) + 0.5;
            for px in x0..x1 {
                let sx = f64::from(px) + 0.5;
                if point_in_subpaths(sx, sy, &mapped, even_odd) {
                    let color = sample_paint(paint, sx, sy, bounds);
                    blend_pixel(rgba, canvas_w, px, py, color, transform.opacity);
                }
            }
        }
    }

    if let Some(st) = stroke {
        let id_t = Transform2D {
            x: 0.0,
            y: 0.0,
            rotation_deg: 0.0,
            scale: 1.0,
            opacity: transform.opacity,
        };
        for path in &mapped {
            if path.len() < 2 {
                continue;
            }
            for win in path.windows(2) {
                let b = RectPx {
                    x: win[0][0].min(win[1][0]) - st.width,
                    y: win[0][1].min(win[1][1]) - st.width,
                    width: (win[0][0] - win[1][0]).abs() + st.width * 2.0,
                    height: (win[0][1] - win[1][1]).abs() + st.width * 2.0,
                };
                rasterize_line(
                    canvas_w, canvas_h, rgba, &id_t, b, win[0][0], win[0][1], win[1][0], win[1][1],
                    st,
                );
            }
            if closed && path.len() >= 3 {
                let a = path[path.len() - 1];
                let b_pt = path[0];
                let b = RectPx {
                    x: a[0].min(b_pt[0]) - st.width,
                    y: a[1].min(b_pt[1]) - st.width,
                    width: (a[0] - b_pt[0]).abs() + st.width * 2.0,
                    height: (a[1] - b_pt[1]).abs() + st.width * 2.0,
                };
                rasterize_line(
                    canvas_w, canvas_h, rgba, &id_t, b, a[0], a[1], b_pt[0], b_pt[1], st,
                );
            }
        }
    }
}

fn point_in_subpaths(x: f64, y: f64, subpaths: &[Vec<[f64; 2]>], even_odd: bool) -> bool {
    let mut winding: i32 = 0;
    let mut crossings: u32 = 0;
    for path in subpaths {
        let n = path.len();
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let a = path[i];
            let b = path[(i + 1) % n];
            let cond_up = a[1] <= y && b[1] > y;
            let cond_dn = a[1] > y && b[1] <= y;
            if cond_up || cond_dn {
                let x_int = a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                if x < x_int {
                    crossings += 1;
                }
                if cond_up && (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]) > 0.0 {
                    winding += 1;
                } else if cond_dn && (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]) < 0.0 {
                    winding -= 1;
                }
            }
        }
    }
    if even_odd {
        crossings % 2 == 1
    } else {
        winding != 0
    }
}

fn warp_offscreen_if_needed(
    rgba: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    effects: &crate::effects::LayerEffects,
) {
    let has_bend = effects.bend_amount.abs() > 1e-6 || effects.bend_s.abs() > 1e-6;
    let has_skew = effects.skew_x.abs() > 1e-6 || effects.skew_y.abs() > 1e-6;
    if !has_bend && !has_skew {
        return;
    }

    let (mut min_x, mut min_y) = (canvas_w, canvas_h);
    let (mut max_x, mut max_y) = (0_u32, 0_u32);
    for py in 0..canvas_h {
        let row = (py as usize) * (canvas_w as usize) * 4;
        for px in 0..canvas_w {
            if rgba[row + (px as usize) * 4 + 3] > 0 {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return;
    }

    let cx = (f64::from(min_x) + f64::from(max_x)) * 0.5;
    let cy = (f64::from(min_y) + f64::from(max_y)) * 0.5;
    let half_w = ((f64::from(max_x) - f64::from(min_x)) * 0.5).max(1.0);
    let half_h = ((f64::from(max_y) - f64::from(min_y)) * 0.5).max(1.0);

    let sx_tan = effects.skew_x.clamp(-85.0, 85.0).to_radians().tan();
    let sy_tan = effects.skew_y.clamp(-85.0, 85.0).to_radians().tan();
    let (sin_b, cos_b) = effects.bend_angle.to_radians().sin_cos();
    let sagitta = half_w.max(half_h) * 0.5;

    let pad = (sagitta * (effects.bend_amount.abs() + effects.bend_s.abs())
        + half_h * sx_tan.abs()
        + half_w * sy_tan.abs()
        + 4.0)
        .ceil() as u32;
    let out_min_x = min_x.saturating_sub(pad);
    let out_min_y = min_y.saturating_sub(pad);
    let out_max_x = (max_x + pad).min(canvas_w.saturating_sub(1));
    let out_max_y = (max_y + pad).min(canvas_h.saturating_sub(1));

    let src = rgba.to_vec();
    for py in out_min_y..=out_max_y {
        for px in out_min_x..=out_max_x {
            let mut dx = f64::from(px) + 0.5 - cx;
            let mut dy = f64::from(py) + 0.5 - cy;

            if has_skew {
                let ndx = dx - dy * sx_tan;
                let ndy = dy - dx * sy_tan;
                dx = ndx;
                dy = ndy;
            }
            if has_bend {
                let u = dx * cos_b + dy * sin_b;
                let v = -dx * sin_b + dy * cos_b;
                let t = (u / half_w).clamp(-1.5, 1.5);
                let env = (1.0 - t * t).max(-0.5);
                let deflect = sagitta * (effects.bend_amount * env + effects.bend_s * t * env);
                let v_src = v - deflect;
                dx = u * cos_b - v_src * sin_b;
                dy = u * sin_b + v_src * cos_b;
            }

            let sx = cx + dx - 0.5;
            let sy = cy + dy - 0.5;
            let dst_idx = ((py as usize) * (canvas_w as usize) + (px as usize)) * 4;
            if sx < 0.0
                || sy < 0.0
                || sx >= f64::from(canvas_w.saturating_sub(1))
                || sy >= f64::from(canvas_h.saturating_sub(1))
            {
                rgba[dst_idx..dst_idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let fx = sx - f64::from(x0);
            let fy = sy - f64::from(y0);
            let sample = |x: u32, y: u32| -> [f64; 4] {
                let i = ((y as usize) * (canvas_w as usize) + (x as usize)) * 4;
                [
                    f64::from(src[i]),
                    f64::from(src[i + 1]),
                    f64::from(src[i + 2]),
                    f64::from(src[i + 3]),
                ]
            };
            let p00 = sample(x0, y0);
            let p10 = sample(x0 + 1, y0);
            let p01 = sample(x0, y0 + 1);
            let p11 = sample(x0 + 1, y0 + 1);
            for ch in 0..4 {
                let top = p00[ch] + (p10[ch] - p00[ch]) * fx;
                let bot = p01[ch] + (p11[ch] - p01[ch]) * fx;
                let val = top + (bot - top) * fy;
                rgba[dst_idx + ch] = val.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

fn op_pixel_bounds(op: &DrawOp, canvas_w: u32, canvas_h: u32) -> (u32, u32, u32, u32) {
    match &op.shape {
        DrawShape::Rect { rect, .. }
        | DrawShape::Ellipse { rect, .. }
        | DrawShape::Image { rect, .. }
        | DrawShape::Text { rect, .. } => {
            transformed_bounds(*rect, &op.transform, 2.0, canvas_w, canvas_h)
        }
        _ => (0, 0, canvas_w.saturating_sub(1), canvas_h.saturating_sub(1)),
    }
}

fn apply_fast_grain_bounds(
    rgba: &mut [u8],
    canvas_w: u32,
    bounds: (u32, u32, u32, u32),
    amount: f64,
    scale: f64,
    seed: u64,
) {
    let (min_x, min_y, max_x, max_y) = bounds;
    let amp = (amount.clamp(0.0, 1.0) * 48.0).round() as i32;
    if amp == 0 {
        return;
    }
    let step = scale.max(1.0) as u32;
    let s32 = (seed as u32) ^ ((seed >> 32) as u32);
    for py in min_y..=max_y {
        let gy = (py / step).wrapping_mul(0x9E37_79B9);
        let row = (py as usize) * (canvas_w as usize) * 4;
        for px in min_x..=max_x {
            let idx = row + (px as usize) * 4;
            if rgba[idx + 3] == 0 {
                continue;
            }
            let mut h = s32 ^ gy ^ (px / step).wrapping_mul(0x85EB_CA6B);
            h ^= h >> 16;
            h = h.wrapping_mul(0x7FEB_352D);
            h ^= h >> 15;
            let raw_delta = (((h & 0xFF) as i32 - 128) * amp) >> 7;
            let delta = (raw_delta * i32::from(rgba[idx + 3])) / 255;
            rgba[idx] = (i32::from(rgba[idx]) + delta).clamp(0, 255) as u8;
            rgba[idx + 1] = (i32::from(rgba[idx + 1]) + delta).clamp(0, 255) as u8;
            rgba[idx + 2] = (i32::from(rgba[idx + 2]) + delta).clamp(0, 255) as u8;
        }
    }
}

fn apply_fast_grain(
    rgba: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    amount: f64,
    scale: f64,
    seed: u64,
) {
    apply_fast_grain_bounds(
        rgba,
        canvas_w,
        (0, 0, canvas_w.saturating_sub(1), canvas_h.saturating_sub(1)),
        amount,
        scale,
        seed,
    );
}
