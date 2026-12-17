//! Offscreen layer effects: separable Gaussian blur, drop shadow, and outer glow.

use crate::display_list::Rgba8;
use crate::renderer::FrameBuffer;
use sesmotion_core::TransitionKind;

/// Drop shadow specification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    /// Horizontal offset in pixels.
    pub offset_x: f64,
    /// Vertical offset in pixels.
    pub offset_y: f64,
    /// Blur radius in pixels.
    pub blur: f64,
    /// Shadow color.
    pub color: Rgba8,
}

/// Outer glow specification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowSpec {
    /// Blur radius in pixels.
    pub blur: f64,
    /// Glow color.
    pub color: Rgba8,
}

/// Per-item offscreen layer effects.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LayerEffects {
    /// Layer blur radius in pixels (`0.0` = disabled).
    pub blur_radius: f64,
    /// Optional drop shadow.
    pub shadow: Option<ShadowSpec>,
    /// Optional outer glow.
    pub glow: Option<GlowSpec>,
    /// Optional vector mask polygon in canvas pixels (`P20-T4`).
    pub mask_polygon: Option<Vec<(f64, f64)>>,
    /// Blend mode for compositing onto the canvas.
    pub blend_mode: BlendMode,
    /// Horizontal skew angle in degrees (`P50`).
    pub skew_x: f64,
    /// Vertical skew angle in degrees (`P50`).
    pub skew_y: f64,
    /// Arc bend sagitta fraction `-1.0..=1.0` (`P50`).
    pub bend_amount: f64,
    /// Bend axis angle in degrees (`P50`).
    pub bend_angle: f64,
    /// S-curve bend amplitude `-1.0..=1.0` (`P50`).
    pub bend_s: f64,
    /// Film grain amount `0.0..=1.0` (`P57`).
    pub grain_amount: f64,
    /// Film grain spatial scale (`>= 1.0`, `P57`).
    pub grain_scale: f64,
    /// Film grain seed (`P57`).
    pub grain_seed: u64,
}

impl LayerEffects {
    /// Returns `true` if no offscreen effects are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blur_radius <= 0.0
            && self.shadow.is_none()
            && self.glow.is_none()
            && self.mask_polygon.is_none()
            && self.blend_mode == BlendMode::Normal
            && self.skew_x.abs() <= 1e-6
            && self.skew_y.abs() <= 1e-6
            && self.bend_amount.abs() <= 1e-6
            && self.bend_s.abs() <= 1e-6
            && self.grain_amount <= 1e-6
    }
}

/// Applies an even-odd polygon mask to straight RGBA8 pixel bytes in-place (`P20-T4`).
pub fn apply_polygon_mask(rgba: &mut [u8], width: u32, height: u32, polygon: &[(f64, f64)]) {
    if polygon.len() < 3 || width == 0 || height == 0 {
        return;
    }
    let n = polygon.len();
    for py in 0..height {
        let fy = (py as f64) + 0.5;
        for px in 0..width {
            let fx = (px as f64) + 0.5;
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let (xi, yi) = polygon[i];
                let (xj, yj) = polygon[j];
                let intersect = ((yi > fy) != (yj > fy))
                    && (fx < (xj - xi) * (fy - yi) / (yj - yi + 1e-12) + xi);
                if intersect {
                    inside = !inside;
                }
                j = i;
            }
            if !inside {
                let idx = ((py * width + px) * 4) as usize;
                if idx + 3 < rgba.len() {
                    rgba[idx + 3] = 0;
                }
            }
        }
    }
}

/// Computes a normalized 1D Gaussian kernel for `radius` (length `2 * half + 1`).
#[must_use]
pub fn gaussian_kernel_1d(radius: f64) -> Vec<f64> {
    let half = (radius.ceil() as usize).clamp(1, 24);
    let sigma = (radius / 2.0).max(0.5);
    let two_sigma_sq = 2.0 * sigma * sigma;
    let mut kernel = Vec::with_capacity(half * 2 + 1);
    let mut sum = 0.0;
    for i in 0..=(half * 2) {
        let d = (i as isize - half as isize) as f64;
        let w = (-d * d / two_sigma_sq).exp();
        kernel.push(w);
        sum += w;
    }
    if sum > 0.0 {
        for w in &mut kernel {
            *w /= sum;
        }
    }
    kernel
}

/// Applies an in-place separable 2-pass Gaussian blur to a straight RGBA8 buffer.
pub fn gaussian_blur_rgba(rgba: &mut [u8], width: u32, height: u32, radius: f64) {
    if radius <= 0.0 || width == 0 || height == 0 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if rgba.len() < w * h * 4 {
        return;
    }

    let kernel = gaussian_kernel_1d(radius);
    let half = (kernel.len() / 2) as isize;

    // Premultiply alpha before blurring to avoid dark fringe artifacts.
    let mut premul = vec![0.0_f64; w * h * 4];
    for i in 0..(w * h) {
        let a = f64::from(rgba[i * 4 + 3]) / 255.0;
        premul[i * 4] = f64::from(rgba[i * 4]) * a;
        premul[i * 4 + 1] = f64::from(rgba[i * 4 + 1]) * a;
        premul[i * 4 + 2] = f64::from(rgba[i * 4 + 2]) * a;
        premul[i * 4 + 3] = f64::from(rgba[i * 4 + 3]);
    }

    let mut horiz = vec![0.0_f64; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0_f64; 4];
            for (k_idx, &kw) in kernel.iter().enumerate() {
                let sx = (x as isize + k_idx as isize - half).clamp(0, w as isize - 1) as usize;
                let s_off = (y * w + sx) * 4;
                for c in 0..4 {
                    acc[c] += premul[s_off + c] * kw;
                }
            }
            let d_off = (y * w + x) * 4;
            horiz[d_off..d_off + 4].copy_from_slice(&acc);
        }
    }

    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0_f64; 4];
            for (k_idx, &kw) in kernel.iter().enumerate() {
                let sy = (y as isize + k_idx as isize - half).clamp(0, h as isize - 1) as usize;
                let s_off = (sy * w + x) * 4;
                for c in 0..4 {
                    acc[c] += horiz[s_off + c] * kw;
                }
            }
            let d_off = (y * w + x) * 4;
            let a = (acc[3] / 255.0).clamp(0.0, 1.0);
            if a > 1e-6 {
                rgba[d_off] = (acc[0] / a).round().clamp(0.0, 255.0) as u8;
                rgba[d_off + 1] = (acc[1] / a).round().clamp(0.0, 255.0) as u8;
                rgba[d_off + 2] = (acc[2] / a).round().clamp(0.0, 255.0) as u8;
                rgba[d_off + 3] = acc[3].round().clamp(0.0, 255.0) as u8;
            } else {
                rgba[d_off..d_off + 4].fill(0);
            }
        }
    }
}

/// Creates a solid-color layer using the alpha channel of `src`.
#[must_use]
pub fn tint_alpha_mask(src: &[u8], color: Rgba8) -> Vec<u8> {
    let mut out = vec![0_u8; src.len()];
    let color_a = f64::from(color.a) / 255.0;
    for (dst_px, src_px) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0)
    {
        let a = ((f64::from(src_px[3]) * color_a).round()).clamp(0.0, 255.0) as u8;
        if a > 0 {
            dst_px[0] = color.r;
            dst_px[1] = color.g;
            dst_px[2] = color.b;
            dst_px[3] = a;
        }
    }
    out
}

/// Composites `src` over `dst` (both `width * height * 4` straight RGBA8) at `(offset_x, offset_y)`.
pub fn composite_rgba_over(
    dst: &mut [u8],
    width: u32,
    height: u32,
    src: &[u8],
    offset_x: i32,
    offset_y: i32,
) {
    let w = width as i32;
    let h = height as i32;
    for y in 0..h {
        let sy = y - offset_y;
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..w {
            let sx = x - offset_x;
            if sx < 0 || sx >= w {
                continue;
            }
            let s_idx = ((sy as usize) * (width as usize) + (sx as usize)) * 4;
            let d_idx = ((y as usize) * (width as usize) + (x as usize)) * 4;
            let sa = f64::from(src[s_idx + 3]) / 255.0;
            if sa <= 0.0 {
                continue;
            }
            let da = f64::from(dst[d_idx + 3]) / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let sc = f64::from(src[s_idx + c]) / 255.0;
                let dc = f64::from(dst[d_idx + c]) / 255.0;
                let out_c = (sc * sa + dc * da * (1.0 - sa)) / out_a;
                dst[d_idx + c] = (out_c * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            dst[d_idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Blends two [`FrameBuffer`]s according to `kind` (`Cut`, `Fade`, `Slide`) at `progress` (`0.0..=1.0`).
#[must_use]
pub fn blend_transition_frames(
    from: &FrameBuffer,
    to: &FrameBuffer,
    kind: TransitionKind,
    progress: f64,
) -> FrameBuffer {
    let p = progress.clamp(0.0, 1.0);
    if from.width != to.width || from.height != to.height || kind == TransitionKind::Cut {
        return if p < 0.5 { from.clone() } else { to.clone() };
    }
    let w = from.width;
    let h = from.height;
    let mut out = vec![0_u8; from.rgba.len()];

    match kind {
        TransitionKind::Cut => return if p < 0.5 { from.clone() } else { to.clone() },
        TransitionKind::Fade | TransitionKind::MatchCut => {
            for ((dst, &a), &b) in out.iter_mut().zip(&from.rgba).zip(&to.rgba) {
                let v = f64::from(a) * (1.0 - p) + f64::from(b) * p;
                *dst = v.round().clamp(0.0, 255.0) as u8;
            }
        }
        TransitionKind::Slide => {
            let shift = (f64::from(w) * p).round() as i32;
            let wi = w as i32;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let src_x_to = xi - (wi - shift);
                    let d_idx = (y * (w as usize) + x) * 4;
                    if src_x_to >= 0 && src_x_to < wi {
                        let s_idx = (y * (w as usize) + (src_x_to as usize)) * 4;
                        out[d_idx..d_idx + 4].copy_from_slice(&to.rgba[s_idx..s_idx + 4]);
                    } else {
                        out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[d_idx..d_idx + 4]);
                    }
                }
            }
        }
        TransitionKind::Push => {
            let shift = (f64::from(w) * p).round() as i32;
            let wi = w as i32;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let src_x_to = xi - (wi - shift);
                    let d_idx = (y * (w as usize) + x) * 4;
                    if src_x_to >= 0 && src_x_to < wi {
                        let s_idx = (y * (w as usize) + (src_x_to as usize)) * 4;
                        out[d_idx..d_idx + 4].copy_from_slice(&to.rgba[s_idx..s_idx + 4]);
                    } else {
                        let src_x_from = xi + shift;
                        if src_x_from >= 0 && src_x_from < wi {
                            let s_idx = (y * (w as usize) + (src_x_from as usize)) * 4;
                            out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[s_idx..s_idx + 4]);
                        }
                    }
                }
            }
        }
        TransitionKind::PaperSwipe => {
            // Incoming paper sheet slides over outgoing scene with a crisp 8px drop-shadow edge.
            let edge = (f64::from(w) * (1.0 - p)).round() as i32;
            let wi = w as i32;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let d_idx = (y * (w as usize) + x) * 4;
                    if xi >= edge {
                        let sx = (xi - edge).clamp(0, wi - 1) as usize;
                        let s_idx = (y * (w as usize) + sx) * 4;
                        out[d_idx..d_idx + 4].copy_from_slice(&to.rgba[s_idx..s_idx + 4]);
                    } else {
                        let s_idx = d_idx;
                        let dist = edge - xi;
                        let shade = if dist <= 8 {
                            1.0 - 0.35 * (1.0 - f64::from(dist) / 8.0)
                        } else {
                            1.0
                        };
                        for c in 0..3 {
                            out[d_idx + c] =
                                (f64::from(from.rgba[s_idx + c]) * shade).round() as u8;
                        }
                        out[d_idx + 3] = from.rgba[s_idx + 3];
                    }
                }
            }
        }
        TransitionKind::ZoomThrough => {
            let cx = f64::from(w) * 0.5;
            let cy = f64::from(h) * 0.5;
            let scale_from = 1.0 + 1.5 * p;
            let scale_to = 0.65 + 0.35 * p;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let fx = (x as f64) - cx;
                    let fy = (y as f64) - cy;
                    let sfx = (fx / scale_from + cx).round() as i32;
                    let sfy = (fy / scale_from + cy).round() as i32;
                    let stx = (fx / scale_to + cx).round() as i32;
                    let sty = (fy / scale_to + cy).round() as i32;
                    let d_idx = (y * (w as usize) + x) * 4;
                    let a = sample_rgba_clamped(from, sfx, sfy);
                    let b = sample_rgba_clamped(to, stx, sty);
                    for c in 0..4 {
                        let v = f64::from(a[c]) * (1.0 - p) + f64::from(b[c]) * p;
                        out[d_idx + c] = v.round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        TransitionKind::WhipPan => {
            // Horizontal push with directional motion blur peaking at mid-transition.
            let shift = (f64::from(w) * p).round() as i32;
            let wi = w as i32;
            let blur_radius = ((p * std::f64::consts::PI).sin() * 6.0).round() as i32;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let d_idx = (y * (w as usize) + x) * 4;
                    let mut acc = [0u32; 4];
                    let taps = (blur_radius * 2 + 1) as u32;
                    for k in -blur_radius..=blur_radius {
                        let sx_world = xi + k;
                        let src_x_to = sx_world - (wi - shift);
                        let px = if src_x_to >= 0 && src_x_to < wi {
                            sample_rgba_clamped(to, src_x_to, y as i32)
                        } else {
                            sample_rgba_clamped(from, sx_world + shift, y as i32)
                        };
                        for c in 0..4 {
                            acc[c] += u32::from(px[c]);
                        }
                    }
                    for c in 0..4 {
                        out[d_idx + c] = (acc[c] / taps) as u8;
                    }
                }
            }
        }
        TransitionKind::TearReveal => {
            // Jagged torn-paper vertical seam with a 5px off-white paper fiber edge.
            for y in 0..(h as usize) {
                let yf = y as f64;
                let jag = (yf * 0.08).sin() * 14.0 + (yf * 0.23).cos() * 7.0;
                let edge = (f64::from(w) * p + jag).round() as i32;
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let d_idx = (y * (w as usize) + x) * 4;
                    if (xi - edge).abs() <= 2 && p > 0.01 && p < 0.99 {
                        out[d_idx] = 244;
                        out[d_idx + 1] = 238;
                        out[d_idx + 2] = 225;
                        out[d_idx + 3] = 255;
                    } else if xi < edge {
                        out[d_idx..d_idx + 4].copy_from_slice(&to.rgba[d_idx..d_idx + 4]);
                    } else {
                        out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[d_idx..d_idx + 4]);
                    }
                }
            }
        }
        TransitionKind::ShapeWipe => {
            let cx = f64::from(w) * 0.5;
            let cy = f64::from(h) * 0.5;
            let max_r = (cx * cx + cy * cy).sqrt();
            let r = max_r * p;
            let r_sq = r * r;
            for y in 0..(h as usize) {
                let dy = (y as f64) - cy;
                for x in 0..(w as usize) {
                    let dx = (x as f64) - cx;
                    let d_idx = (y * (w as usize) + x) * 4;
                    if dx * dx + dy * dy <= r_sq {
                        out[d_idx..d_idx + 4].copy_from_slice(&to.rgba[d_idx..d_idx + 4]);
                    } else {
                        out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[d_idx..d_idx + 4]);
                    }
                }
            }
        }
        TransitionKind::PageTurn => {
            // Horizontal page fold at x_fold = w * (1 - p) with crease highlight.
            let fold = (f64::from(w) * (1.0 - p)).round() as i32;
            for y in 0..(h as usize) {
                for x in 0..(w as usize) {
                    let xi = x as i32;
                    let d_idx = (y * (w as usize) + x) * 4;
                    if xi >= fold {
                        let dist = xi - fold;
                        let boost = if dist <= 10 {
                            1.0 + 0.25 * (1.0 - f64::from(dist) / 10.0)
                        } else {
                            1.0
                        };
                        for c in 0..3 {
                            out[d_idx + c] =
                                (f64::from(to.rgba[d_idx + c]) * boost).clamp(0.0, 255.0) as u8;
                        }
                        out[d_idx + 3] = to.rgba[d_idx + 3];
                    } else {
                        out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[d_idx..d_idx + 4]);
                    }
                }
            }
        }
        TransitionKind::FlashCut => {
            let flash = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
            let src = if p < 0.5 { from } else { to };
            for (dst, &s) in out.iter_mut().zip(&src.rgba) {
                let v = f64::from(s) * (1.0 - flash) + 252.0 * flash;
                *dst = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    FrameBuffer {
        width: w,
        height: h,
        rgba: out,
    }
}

fn sample_rgba_clamped(fb: &FrameBuffer, x: i32, y: i32) -> [u8; 4] {
    let cx = x.clamp(0, (fb.width as i32) - 1) as usize;
    let cy = y.clamp(0, (fb.height as i32) - 1) as usize;
    let idx = (cy * (fb.width as usize) + cx) * 4;
    [
        fb.rgba[idx],
        fb.rgba[idx + 1],
        fb.rgba[idx + 2],
        fb.rgba[idx + 3],
    ]
}

/// Axis-aligned clipping rectangle in pixels (`P8-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRect {
    /// Left edge in pixels.
    pub x: u32,
    /// Top edge in pixels.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// Alpha mask compositing mode (`P8-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskMode {
    /// Keep pixels where mask alpha is non-zero.
    Alpha,
    /// Keep pixels where mask alpha is zero (inverted).
    InvertedAlpha,
}

/// Clips `layer` in-place to `clip`, zeroing pixels outside the rectangle (`P8-T1`).
pub fn apply_clip_rect(layer: &mut FrameBuffer, clip: ClipRect) {
    let x1 = clip.x.saturating_add(clip.width).min(layer.width);
    let y1 = clip.y.saturating_add(clip.height).min(layer.height);
    for py in 0..layer.height {
        for px in 0..layer.width {
            if px < clip.x || px >= x1 || py < clip.y || py >= y1 {
                let idx = ((py * layer.width + px) * 4) as usize;
                layer.rgba[idx] = 0;
                layer.rgba[idx + 1] = 0;
                layer.rgba[idx + 2] = 0;
                layer.rgba[idx + 3] = 0;
            }
        }
    }
}

/// Applies `mask`'s alpha channel to `layer` in-place (`P8-T1`).
/// Checks whether the first and last frames match within `tolerance` per channel (`P16-T4`).
pub fn check_seamless_loop(
    first: &FrameBuffer,
    last: &FrameBuffer,
    tolerance: u8,
) -> Result<(), String> {
    if first.width != last.width || first.height != last.height {
        return Err(format!(
            "frame dimensions differ: {}x{} vs {}x{}",
            first.width, first.height, last.width, last.height
        ));
    }
    let mut max_diff = 0u8;
    for (&a, &b) in first.rgba.iter().zip(last.rgba.iter()) {
        let diff = a.abs_diff(b);
        if diff > max_diff {
            max_diff = diff;
        }
        if diff > tolerance {
            return Err(format!(
                "seamless loop check failed: pixel channel delta {diff} exceeds tolerance {tolerance}"
            ));
        }
    }
    let _ = max_diff;
    Ok(())
}

/// Matte mode for item-to-item alpha and luma mattes (`P16-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatteMode {
    /// Use matte alpha channel.
    Alpha,
    /// Use inverted matte alpha channel.
    InvertedAlpha,
    /// Use matte luminance.
    Luma,
    /// Use inverted matte luminance.
    InvertedLuma,
}

impl MatteMode {
    /// Parses a matte mode string (`alpha`, `inverted_alpha`, `luma`, `inverted_luma`).
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "inverted_alpha" => Self::InvertedAlpha,
            "luma" => Self::Luma,
            "inverted_luma" => Self::InvertedLuma,
            _ => Self::Alpha,
        }
    }
}

/// Applies an alpha or luma matte from `matte` onto `layer` in-place (`P16-T2`).
pub fn apply_matte(layer: &mut FrameBuffer, matte: &FrameBuffer, mode: MatteMode) {
    let w = layer.width.min(matte.width);
    let h = layer.height.min(matte.height);
    for py in 0..h {
        for px in 0..w {
            let l_idx = ((py * layer.width + px) * 4) as usize;
            let m_idx = ((py * matte.width + px) * 4) as usize;
            let mr = matte.rgba[m_idx] as f32 / 255.0;
            let mg = matte.rgba[m_idx + 1] as f32 / 255.0;
            let mb = matte.rgba[m_idx + 2] as f32 / 255.0;
            let ma = matte.rgba[m_idx + 3] as f32 / 255.0;
            let factor = match mode {
                MatteMode::Alpha => ma,
                MatteMode::InvertedAlpha => 1.0 - ma,
                MatteMode::Luma => (0.2126 * mr + 0.7152 * mg + 0.0722 * mb) * ma,
                MatteMode::InvertedLuma => 1.0 - (0.2126 * mr + 0.7152 * mg + 0.0722 * mb) * ma,
            }
            .clamp(0.0, 1.0);
            layer.rgba[l_idx + 3] = (layer.rgba[l_idx + 3] as f32 * factor).round() as u8;
        }
    }
}

/// Applies an alpha mask to `layer` in-place.
pub fn apply_alpha_mask(layer: &mut FrameBuffer, mask: &FrameBuffer, mode: MaskMode) {
    let w = layer.width.min(mask.width);
    let h = layer.height.min(mask.height);
    for py in 0..h {
        for px in 0..w {
            let l_idx = ((py * layer.width + px) * 4) as usize;
            let m_idx = ((py * mask.width + px) * 4) as usize;
            let m_a = match mode {
                MaskMode::Alpha => mask.rgba[m_idx + 3],
                MaskMode::InvertedAlpha => 255 - mask.rgba[m_idx + 3],
            };
            let factor = u16::from(m_a);
            layer.rgba[l_idx] = ((u16::from(layer.rgba[l_idx]) * factor) / 255) as u8;
            layer.rgba[l_idx + 1] = ((u16::from(layer.rgba[l_idx + 1]) * factor) / 255) as u8;
            layer.rgba[l_idx + 2] = ((u16::from(layer.rgba[l_idx + 2]) * factor) / 255) as u8;
            layer.rgba[l_idx + 3] = ((u16::from(layer.rgba[l_idx + 3]) * factor) / 255) as u8;
        }
    }
}

/// Layer blend mode (`P8-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    /// Standard Porter-Duff `over`.
    #[default]
    Normal,
    /// Multiply (`fg * bg`).
    Multiply,
    /// Screen (`1 - (1 - fg) * (1 - bg)`).
    Screen,
    /// Overlay (multiply on darks, screen on lights).
    Overlay,
    /// Additive (`min(1, fg + bg)`).
    Add,
    /// Darken (`min(fg, bg)`).
    Darken,
    /// Lighten (`max(fg, bg)`).
    Lighten,
    /// Difference (`|bg - fg|`).
    Difference,
    /// Soft light (W3C formula).
    SoftLight,
    /// Hard light (multiply/screen based on fg).
    HardLight,
}

impl BlendMode {
    /// Parses a blend mode name (case-insensitive).
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "overlay" => Self::Overlay,
            "add" | "linear_dodge" => Self::Add,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            "difference" => Self::Difference,
            "soft_light" => Self::SoftLight,
            "hard_light" => Self::HardLight,
            _ => Self::Normal,
        }
    }
}

#[inline]
fn blend_channel(fg: u8, bg: u8, mode: BlendMode) -> u8 {
    let f = f64::from(fg) / 255.0;
    let b = f64::from(bg) / 255.0;
    let out = match mode {
        BlendMode::Normal => f,
        BlendMode::Multiply => f * b,
        BlendMode::Screen => 1.0 - (1.0 - f) * (1.0 - b),
        BlendMode::Overlay => {
            if b < 0.5 {
                2.0 * f * b
            } else {
                1.0 - 2.0 * (1.0 - f) * (1.0 - b)
            }
        }
        BlendMode::Add => (f + b).min(1.0),
        BlendMode::Darken => f.min(b),
        BlendMode::Lighten => f.max(b),
        BlendMode::Difference => (b - f).abs(),
        BlendMode::SoftLight => {
            if f <= 0.5 {
                b - (1.0 - 2.0 * f) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 {
                    ((16.0 * b - 12.0) * b + 4.0) * b
                } else {
                    b.sqrt()
                };
                b + (2.0 * f - 1.0) * (d - b)
            }
        }
        BlendMode::HardLight => {
            if f <= 0.5 {
                2.0 * f * b
            } else {
                1.0 - 2.0 * (1.0 - f) * (1.0 - b)
            }
        }
    };
    (out.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Composites `src` over `dst` using `mode` (`P8-T2`).
pub fn composite_with_blend(dst: &mut FrameBuffer, src: &FrameBuffer, mode: BlendMode) {
    if mode == BlendMode::Normal {
        composite_rgba_over(&mut dst.rgba, dst.width, dst.height, &src.rgba, 0, 0);
        return;
    }
    let w = dst.width.min(src.width);
    let h = dst.height.min(src.height);
    for py in 0..h {
        for px in 0..w {
            let d_idx = ((py * dst.width + px) * 4) as usize;
            let s_idx = ((py * src.width + px) * 4) as usize;
            let sa = f64::from(src.rgba[s_idx + 3]) / 255.0;
            if sa <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let blended = blend_channel(src.rgba[s_idx + c], dst.rgba[d_idx + c], mode);
                let out = f64::from(blended) * sa + f64::from(dst.rgba[d_idx + c]) * (1.0 - sa);
                dst.rgba[d_idx + c] = out.round().clamp(0.0, 255.0) as u8;
            }
            let da = f64::from(dst.rgba[d_idx + 3]) / 255.0;
            let out_a = (sa + da * (1.0 - sa)).clamp(0.0, 1.0);
            dst.rgba[d_idx + 3] = (out_a * 255.0).round() as u8;
        }
    }
}
