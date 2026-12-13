//! Ordered effects stack (`P25-T1`) and layer styles (`P25-T2`).

/// Built-in effect kinds for [`EffectsStack`] (`P25-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackEffectKind {
    /// Adjusts brightness (`delta` in `[-1.0, 1.0]`) and contrast (`factor` >= 0.0).
    BrightnessContrast,
    /// Inverts RGB channels.
    Invert,
    /// Multiplies RGB by a tint `[r, g, b]` (`tint_r`, `tint_g`, `tint_b`).
    Tint,
}

/// A single ordered effect instance with animatable scalar parameters (`P25-T1`).
#[derive(Debug, Clone, PartialEq)]
pub struct StackEffect {
    /// Effect kind.
    pub kind: StackEffectKind,
    /// Whether this effect is active.
    pub enabled: bool,
    /// Scalar parameters (e.g. `("brightness", 0.2)`).
    pub params: Vec<(String, f32)>,
}

impl StackEffect {
    /// Looks up a parameter by name, returning `default` if absent.
    #[must_use]
    pub fn param(&self, name: &str, default: f32) -> f32 {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map_or(default, |(_, v)| *v)
    }
}

/// Ordered effects stack, optionally acting as an adjustment layer (`P25-T1`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectsStack {
    /// Ordered list of effects applied sequentially.
    pub effects: Vec<StackEffect>,
    /// If `true`, this stack applies to all underlying layers as an adjustment item.
    pub is_adjustment: bool,
}

impl EffectsStack {
    /// Applies all enabled effects in order to an 8-bit RGBA buffer (`P25-T1`).
    pub fn apply_to_rgba(&self, rgba: &mut [u8]) {
        for effect in &self.effects {
            if !effect.enabled {
                continue;
            }
            match effect.kind {
                StackEffectKind::Invert => {
                    for px in rgba.as_chunks_mut::<4>().0 {
                        px[0] = 255 - px[0];
                        px[1] = 255 - px[1];
                        px[2] = 255 - px[2];
                    }
                }
                StackEffectKind::BrightnessContrast => {
                    let delta = effect.param("brightness", 0.0) * 255.0;
                    let contrast = effect.param("contrast", 1.0).max(0.0);
                    for px in rgba.as_chunks_mut::<4>().0 {
                        for ch in &mut px[0..3] {
                            let v = ((f32::from(*ch) - 127.5) * contrast + 127.5 + delta)
                                .clamp(0.0, 255.0);
                            *ch = v.round() as u8;
                        }
                    }
                }
                StackEffectKind::Tint => {
                    let tr = effect.param("tint_r", 1.0).clamp(0.0, 2.0);
                    let tg = effect.param("tint_g", 1.0).clamp(0.0, 2.0);
                    let tb = effect.param("tint_b", 1.0).clamp(0.0, 2.0);
                    for px in rgba.as_chunks_mut::<4>().0 {
                        px[0] = (f32::from(px[0]) * tr).clamp(0.0, 255.0).round() as u8;
                        px[1] = (f32::from(px[1]) * tg).clamp(0.0, 255.0).round() as u8;
                        px[2] = (f32::from(px[2]) * tb).clamp(0.0, 255.0).round() as u8;
                    }
                }
            }
        }
    }
}

/// Layer style stroke (`P25-T2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerStyleStroke {
    /// Stroke width in pixels.
    pub width_px: f32,
    /// Stroke RGBA color.
    pub color: [u8; 4],
}

/// Layer style shadow (inner or outer) (`P25-T2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerStyleShadow {
    /// `true` for inner shadow, `false` for outer drop shadow.
    pub inner: bool,
    /// Horizontal offset in pixels.
    pub offset_x: f32,
    /// Vertical offset in pixels.
    pub offset_y: f32,
    /// Blur radius in pixels.
    pub blur_px: f32,
    /// Shadow RGBA color.
    pub color: [u8; 4],
}

/// Layer style outer/inner glow (`P25-T2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerStyleGlow {
    /// Glow radius in pixels.
    pub radius_px: f32,
    /// Glow intensity (`[0.0, 2.0]`).
    pub intensity: f32,
    /// Glow RGBA color.
    pub color: [u8; 4],
}

/// Layer style bevel & emboss (`P25-T2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerStyleBevel {
    /// Bevel depth in pixels.
    pub depth_px: f32,
    /// Light angle in degrees.
    pub angle_deg: f32,
    /// Highlight opacity (`[0.0, 1.0]`).
    pub highlight_alpha: f32,
    /// Shadow opacity (`[0.0, 1.0]`).
    pub shadow_alpha: f32,
}

/// Combined layer styles (`P25-T2`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayerStyles {
    /// Optional stroke.
    pub stroke: Option<LayerStyleStroke>,
    /// Optional outer shadow.
    pub outer_shadow: Option<LayerStyleShadow>,
    /// Optional inner shadow.
    pub inner_shadow: Option<LayerStyleShadow>,
    /// Optional glow.
    pub glow: Option<LayerStyleGlow>,
    /// Optional bevel.
    pub bevel: Option<LayerStyleBevel>,
}
