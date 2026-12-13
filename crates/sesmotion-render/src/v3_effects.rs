//! P25-T3 (blend modes & mattes), P25-T4 (vector engine), P25-T5 (text animators), P25-T6 (built-in effects).

/// Extended blend modes (`P25-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedBlendMode {
    /// Standard Porter-Duff over.
    Normal,
    /// `src * dst`.
    Multiply,
    /// `1 - (1 - src) * (1 - dst)`.
    Screen,
    /// Multiply / Screen combination.
    Overlay,
    /// `min(src, dst)`.
    Darken,
    /// `max(src, dst)`.
    Lighten,
    /// Additive (`min(1, src + dst)`).
    Add,
}

/// Blends a single normalized channel `[0.0, 1.0]` (`P25-T3`).
#[must_use]
pub fn blend_channel(dst: f32, src: f32, mode: ExtendedBlendMode) -> f32 {
    let d = dst.clamp(0.0, 1.0);
    let s = src.clamp(0.0, 1.0);
    match mode {
        ExtendedBlendMode::Normal => s,
        ExtendedBlendMode::Multiply => d * s,
        ExtendedBlendMode::Screen => 1.0 - (1.0 - d) * (1.0 - s),
        ExtendedBlendMode::Overlay => {
            if d < 0.5 {
                2.0 * d * s
            } else {
                1.0 - 2.0 * (1.0 - d) * (1.0 - s)
            }
        }
        ExtendedBlendMode::Darken => d.min(s),
        ExtendedBlendMode::Lighten => d.max(s),
        ExtendedBlendMode::Add => (d + s).min(1.0),
    }
}

/// General matte mode (`P25-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralMatteMode {
    /// Matte alpha channel.
    Alpha,
    /// Inverted matte alpha channel.
    AlphaInverted,
    /// Matte luminance (`0.2126 R + 0.7152 G + 0.0722 B`).
    Luma,
    /// Inverted matte luminance.
    LumaInverted,
}

/// Computes normalized matte coverage `[0.0, 1.0]` from an RGBA matte pixel (`P25-T3`).
#[must_use]
pub fn matte_coverage(matte_rgba: [u8; 4], mode: GeneralMatteMode) -> f32 {
    let alpha = f32::from(matte_rgba[3]) / 255.0;
    let luma = (0.2126 * f32::from(matte_rgba[0])
        + 0.7152 * f32::from(matte_rgba[1])
        + 0.0722 * f32::from(matte_rgba[2]))
        / 255.0;
    match mode {
        GeneralMatteMode::Alpha => alpha,
        GeneralMatteMode::AlphaInverted => 1.0 - alpha,
        GeneralMatteMode::Luma => luma * alpha,
        GeneralMatteMode::LumaInverted => 1.0 - (luma * alpha),
    }
}

/// Vector boolean operation (`P25-T4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorBoolOp {
    /// Union of two shapes.
    Union,
    /// Intersection of two shapes.
    Intersect,
    /// Subtract B from A.
    Subtract,
}

/// Evaluates a 2D boolean operation on signed-distance values (`P25-T4`).
#[must_use]
pub fn vector_bool_sdf(sdf_a: f32, sdf_b: f32, op: VectorBoolOp) -> f32 {
    match op {
        VectorBoolOp::Union => sdf_a.min(sdf_b),
        VectorBoolOp::Intersect => sdf_a.max(sdf_b),
        VectorBoolOp::Subtract => sdf_a.max(-sdf_b),
    }
}

/// Trims a polyline to `[start_t, end_t]` in `[0.0, 1.0]` (`P25-T4`).
#[must_use]
pub fn trim_polyline(points: &[[f32; 2]], start_t: f32, end_t: f32) -> Vec<[f32; 2]> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let s = start_t.clamp(0.0, 1.0);
    let e = end_t.clamp(0.0, 1.0);
    if e <= s {
        return Vec::new();
    }
    let max_idx = (points.len() - 1) as f32;
    let i0 = (s * max_idx).floor() as usize;
    let i1 = ((e * max_idx).ceil() as usize).min(points.len() - 1);
    points[i0..=i1].to_vec()
}

/// Repeats a 2D point set `copies` times with per-copy `offset` (`P25-T4`).
#[must_use]
pub fn repeat_points(points: &[[f32; 2]], copies: usize, offset: [f32; 2]) -> Vec<Vec<[f32; 2]>> {
    (0..copies)
        .map(|i| {
            let k = i as f32;
            points
                .iter()
                .map(|p| [p[0] + offset[0] * k, p[1] + offset[1] * k])
                .collect()
        })
        .collect()
}

/// Linearly morphs between two equal-length point arrays (`P25-T4`).
#[must_use]
pub fn morph_points(a: &[[f32; 2]], b: &[[f32; 2]], t: f32) -> Vec<[f32; 2]> {
    let t = t.clamp(0.0, 1.0);
    a.iter()
        .zip(b.iter())
        .map(|(pa, pb)| [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t])
        .collect()
}

/// Text animator range selector (`P25-T5`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeSelector {
    /// Start percentage `[0.0, 1.0]`.
    pub start: f32,
    /// End percentage `[0.0, 1.0]`.
    pub end: f32,
    /// Offset `[-1.0, 1.0]`.
    pub offset: f32,
}

/// Per-character animated transform from a [`RangeSelector`] (`P25-T5`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharAnimState {
    /// Character index.
    pub index: usize,
    /// Selection weight `[0.0, 1.0]`.
    pub weight: f32,
    /// Y offset in pixels.
    pub y_offset: f32,
    /// Opacity `[0.0, 1.0]`.
    pub opacity: f32,
}

/// Evaluates per-character animation weights for `char_count` characters (`P25-T5`).
#[must_use]
pub fn evaluate_text_animator(
    char_count: usize,
    selector: RangeSelector,
    max_y_offset: f32,
) -> Vec<CharAnimState> {
    if char_count == 0 {
        return Vec::new();
    }
    let lo = (selector.start + selector.offset).clamp(0.0, 1.0);
    let hi = (selector.end + selector.offset).clamp(0.0, 1.0);
    (0..char_count)
        .map(|i| {
            let pos = if char_count == 1 {
                0.0
            } else {
                (i as f32) / ((char_count - 1) as f32)
            };
            let weight = if pos >= lo && pos <= hi { 1.0 } else { 0.0 };
            CharAnimState {
                index: i,
                weight,
                y_offset: max_y_offset * (1.0 - weight),
                opacity: weight,
            }
        })
        .collect()
}

/// Applies deterministic film grain to an RGBA buffer (`P25-T6`).
pub fn apply_film_grain(rgba: &mut [u8], amount: f32, seed: u64) {
    let amp = (amount.clamp(0.0, 1.0) * 40.0) as i32;
    for (idx, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let mut h = seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 30;
        let delta = ((h % ((amp * 2 + 1) as u64)) as i32) - amp;
        for ch in &mut px[0..3] {
            *ch = (i32::from(*ch) + delta).clamp(0, 255) as u8;
        }
    }
}

/// Applies horizontal chromatic aberration by shifting R and B channels (`P25-T6`).
#[must_use]
pub fn apply_chromatic_aberration(width: u32, height: u32, rgba: &[u8], shift_px: i32) -> Vec<u8> {
    let w = width as i32;
    let h = height as i32;
    let mut out = rgba.to_vec();
    for y in 0..h {
        for x in 0..w {
            let dst_idx = ((y * w + x) * 4) as usize;
            let rx = (x - shift_px).clamp(0, w - 1);
            let bx = (x + shift_px).clamp(0, w - 1);
            let r_idx = ((y * w + rx) * 4) as usize;
            let b_idx = ((y * w + bx) * 4) as usize;
            if dst_idx + 3 < out.len() && r_idx + 3 < rgba.len() && b_idx + 3 < rgba.len() {
                out[dst_idx] = rgba[r_idx];
                out[dst_idx + 2] = rgba[b_idx + 2];
            }
        }
    }
    out
}
