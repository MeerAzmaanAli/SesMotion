//! Linear-light compositing, float frame buffers, and dithering (`P23-T1`).

/// Converts a single sRGB channel (`[0.0, 1.0]`) to linear light (`[0.0, 1.0]`).
#[must_use]
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a single linear-light channel (`[0.0, 1.0]`) to sRGB (`[0.0, 1.0]`).
#[must_use]
pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// 32-bit float linear-light RGBA frame buffer (`[r, g, b, a]` per pixel).
#[derive(Debug, Clone, PartialEq)]
pub struct LinearFrameBuffer {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Linear-light RGBA pixels (unpremultiplied RGB, linear alpha).
    pub pixels: Vec<[f32; 4]>,
}

impl LinearFrameBuffer {
    /// Creates a transparent linear-light buffer of `width x height`.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let count = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![[0.0, 0.0, 0.0, 0.0]; count],
        }
    }

    /// Converts an 8-bit sRGB `rgba` buffer into a [`LinearFrameBuffer`].
    #[must_use]
    pub fn from_srgb_u8(width: u32, height: u32, rgba: &[u8]) -> Self {
        let mut pixels = Vec::with_capacity((width as usize).saturating_mul(height as usize));
        for px in rgba.as_chunks::<4>().0 {
            pixels.push([
                srgb_to_linear(f32::from(px[0]) / 255.0),
                srgb_to_linear(f32::from(px[1]) / 255.0),
                srgb_to_linear(f32::from(px[2]) / 255.0),
                f32::from(px[3]) / 255.0,
            ]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Composites `src` over `self` in linear light using Porter-Duff `over`.
    pub fn composite_over(&mut self, src: &Self) {
        let len = self.pixels.len().min(src.pixels.len());
        for i in 0..len {
            let s = src.pixels[i];
            let d = self.pixels[i];
            let sa = s[3].clamp(0.0, 1.0);
            let da = d[3].clamp(0.0, 1.0);
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 1e-6 {
                self.pixels[i] = [0.0, 0.0, 0.0, 0.0];
            } else {
                let inv_a = 1.0 / out_a;
                let r = (s[0] * sa + d[0] * da * (1.0 - sa)) * inv_a;
                let g = (s[1] * sa + d[1] * da * (1.0 - sa)) * inv_a;
                let b = (s[2] * sa + d[2] * da * (1.0 - sa)) * inv_a;
                self.pixels[i] = [r, g, b, out_a];
            }
        }
    }

    /// Converts back to 8-bit sRGB RGBA with 4x4 Bayer ordered dithering to prevent gradient banding.
    #[must_use]
    pub fn to_srgb_u8_dithered(&self) -> Vec<u8> {
        const BAYER_4X4: [[f32; 4]; 4] = [
            [0.0 / 16.0, 8.0 / 16.0, 2.0 / 16.0, 10.0 / 16.0],
            [12.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 6.0 / 16.0],
            [3.0 / 16.0, 11.0 / 16.0, 1.0 / 16.0, 9.0 / 16.0],
            [15.0 / 16.0, 7.0 / 16.0, 13.0 / 16.0, 5.0 / 16.0],
        ];
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        let w = self.width.max(1) as usize;
        for (idx, px) in self.pixels.iter().enumerate() {
            let x = idx % w;
            let y = idx / w;
            let dither = (BAYER_4X4[y & 3][x & 3] - 0.5) / 255.0;
            let r = ((linear_to_srgb(px[0]) + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = ((linear_to_srgb(px[1]) + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = ((linear_to_srgb(px[2]) + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            let a = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            out.extend_from_slice(&[r, g, b, a]);
        }
        out
    }
}

/// Analytical edge antialiasing coverage using smoothstep over signed distance (`P23-T2`).
#[must_use]
pub fn aa_coverage_smoothstep(signed_distance_px: f32, feather_px: f32) -> f32 {
    let half = (feather_px.max(0.5)) * 0.5;
    let t = ((half - signed_distance_px) / (2.0 * half)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Computes subpixel-accurate glyph x-offsets with kerning-pair adjustments (`P23-T2`).
#[must_use]
pub fn shape_text_positions(text: &str, font_size: f32, letter_spacing: f32) -> Vec<(char, f32)> {
    let mut out = Vec::with_capacity(text.chars().count());
    let mut cursor = 0.0_f32;
    let mut prev: Option<char> = None;
    let base_advance = font_size * 0.58;
    for ch in text.chars() {
        if let Some(p) = prev {
            let kern = match (p, ch) {
                ('A', 'V') | ('V', 'A') | ('T', 'o') | ('W', 'e') | ('Y', 'o') | ('L', 'T') => {
                    -font_size * 0.06
                }
                _ => 0.0,
            };
            cursor += kern;
        }
        out.push((ch, cursor));
        let adv = if ch == ' ' {
            font_size * 0.32
        } else {
            base_advance
        };
        cursor += adv + letter_spacing;
        prev = Some(ch);
    }
    out
}

/// Accurate Gaussian falloff for blur, glow, and shadow attenuation (`P23-T3`).
#[must_use]
pub fn gaussian_falloff(dist_px: f32, sigma: f32) -> f32 {
    let s = sigma.max(0.1);
    (-0.5 * (dist_px / s).powi(2)).exp()
}

/// Standard 180-degree shutter motion blur defaults (`P23-T3`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionBlurDefaults {
    /// Shutter angle in degrees (default `180.0`).
    pub shutter_angle_deg: f32,
    /// Shutter phase in degrees (default `-90.0`, centered on frame).
    pub shutter_phase_deg: f32,
    /// Default temporal samples per frame (default `8`).
    pub samples: u32,
    /// Whether adaptive sampling is enabled.
    pub adaptive: bool,
}

impl Default for MotionBlurDefaults {
    fn default() -> Self {
        Self {
            shutter_angle_deg: 180.0,
            shutter_phase_deg: -90.0,
            samples: 8,
            adaptive: true,
        }
    }
}
