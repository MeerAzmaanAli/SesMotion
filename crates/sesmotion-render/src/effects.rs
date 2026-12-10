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
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LayerEffects {
    /// Layer blur radius in pixels (`0.0` = disabled).
    pub blur_radius: f64,
    /// Optional drop shadow.
    pub shadow: Option<ShadowSpec>,
    /// Optional outer glow.
    pub glow: Option<GlowSpec>,
}

impl LayerEffects {
    /// Returns `true` if no offscreen effects are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blur_radius <= 0.0 && self.shadow.is_none() && self.glow.is_none()
    }
}

/// Computes a normalized 1D Gaussian kernel for `radius` (length `2 * half + 1`).
#[must_use]
pub fn gaussian_kernel_1d(radius: f64) -> Vec<f64> {
    let half = (radius.ceil() as usize).clamp(1, 64);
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
        TransitionKind::Fade => {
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
                        let src_x_from = xi + shift;
                        if src_x_from >= 0 && src_x_from < wi {
                            let s_idx = (y * (w as usize) + (src_x_from as usize)) * 4;
                            out[d_idx..d_idx + 4].copy_from_slice(&from.rgba[s_idx..s_idx + 4]);
                        }
                    }
                }
            }
        }
    }

    FrameBuffer {
        width: w,
        height: h,
        rgba: out,
    }
}
