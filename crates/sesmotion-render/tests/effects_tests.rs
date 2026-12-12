//! Tests for separable Gaussian blur, drop shadow, and outer glow (P2-T6).

use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{
    gaussian_kernel_1d, DisplayList, DrawOp, DrawShape, GlowSpec, LayerEffects, Paint, Renderer,
    Rgba8, ShadowSpec, SoftwareRenderer,
};

#[test]
fn gaussian_kernel_is_normalized() {
    let k = gaussian_kernel_1d(4.0);
    let sum: f64 = k.iter().sum();
    assert!((sum - 1.0).abs() < 1e-9);
    assert!(k.len() >= 3);
}

#[test]
fn shadow_glow_and_blur_render_offscreen_layers() -> Result<(), Box<dyn std::error::Error>> {
    let list = DisplayList {
        width: 80,
        height: 80,
        background: Rgba8::BLACK,
        ops: vec![DrawOp {
            item_id: "glowing_box".to_owned(),
            transform: Transform2D {
                x: 40.0,
                y: 40.0,
                rotation_deg: 0.0,
                scale: 1.0,
                opacity: 1.0,
            },
            shape: DrawShape::Rect {
                rect: RectPx {
                    x: 25.0,
                    y: 25.0,
                    width: 30.0,
                    height: 30.0,
                },
                corner_radius: 4.0,
                fill: Some(Paint::Solid(Rgba8::WHITE)),
                stroke: None,
            },
            effects: LayerEffects {
                blur_radius: 1.0,
                shadow: Some(ShadowSpec {
                    offset_x: 6.0,
                    offset_y: 6.0,
                    blur: 3.0,
                    color: Rgba8 {
                        r: 0,
                        g: 0,
                        b: 255,
                        a: 200,
                    },
                }),
                glow: Some(GlowSpec {
                    blur: 4.0,
                    color: Rgba8 {
                        r: 255,
                        g: 0,
                        b: 0,
                        a: 200,
                    },
                }),
                mask_polygon: None,
            },
        }],
    };

    let fb = SoftwareRenderer.render(&list)?;
    // Outside the box at (21, 40) there should be red glow bleed (> 0).
    let glow_px = (40 * 80 + 21) * 4;
    assert!(fb.rgba[glow_px] > 0, "expected outer glow bleed");

    // At shadow offset (58, 58) there should be blue shadow bleed (> 0).
    let shadow_px = (58 * 80 + 58) * 4;
    assert!(fb.rgba[shadow_px + 2] > 0, "expected drop shadow bleed");
    Ok(())
}
