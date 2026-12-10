//! Tests for `SoftwareRenderer` primitives, gradients, transforms, and determinism (P2-T3).

use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{
    DisplayList, DrawOp, DrawShape, GradientStop, LayerEffects, LinearGradient, Paint, Renderer,
    Rgba8, SoftwareRenderer, Stroke,
};

fn default_transform(x: f64, y: f64) -> Transform2D {
    Transform2D {
        x,
        y,
        rotation_deg: 0.0,
        scale: 1.0,
        opacity: 1.0,
    }
}

#[test]
fn renders_rect_rounded_rect_ellipse_line_and_is_deterministic(
) -> Result<(), Box<dyn std::error::Error>> {
    let list = DisplayList {
        width: 120,
        height: 120,
        background: Rgba8::BLACK,
        ops: vec![
            DrawOp {
                item_id: "grad_rect".to_owned(),
                transform: default_transform(35.0, 35.0),
                effects: LayerEffects::default(),
                shape: DrawShape::Rect {
                    rect: RectPx {
                        x: 10.0,
                        y: 10.0,
                        width: 50.0,
                        height: 50.0,
                    },
                    corner_radius: 8.0,
                    fill: Some(Paint::LinearGradient(LinearGradient {
                        angle_deg: 0.0,
                        stops: vec![
                            GradientStop {
                                offset: 0.0,
                                color: Rgba8 {
                                    r: 255,
                                    g: 0,
                                    b: 0,
                                    a: 255,
                                },
                            },
                            GradientStop {
                                offset: 1.0,
                                color: Rgba8 {
                                    r: 0,
                                    g: 0,
                                    b: 255,
                                    a: 255,
                                },
                            },
                        ],
                    })),
                    stroke: Some(Stroke {
                        paint: Paint::Solid(Rgba8::WHITE),
                        width: 2.0,
                    }),
                },
            },
            DrawOp {
                item_id: "circle".to_owned(),
                transform: Transform2D {
                    x: 85.0,
                    y: 85.0,
                    rotation_deg: 45.0,
                    scale: 1.0,
                    opacity: 0.5,
                },
                effects: LayerEffects::default(),
                shape: DrawShape::Ellipse {
                    rect: RectPx {
                        x: 65.0,
                        y: 65.0,
                        width: 40.0,
                        height: 40.0,
                    },
                    fill: Some(Paint::Solid(Rgba8 {
                        r: 0,
                        g: 255,
                        b: 0,
                        a: 255,
                    })),
                    stroke: None,
                },
            },
            DrawOp {
                item_id: "diag_line".to_owned(),
                transform: default_transform(10.0, 100.0),
                effects: LayerEffects::default(),
                shape: DrawShape::Line {
                    x1: 10.0,
                    y1: 100.0,
                    x2: 110.0,
                    y2: 100.0,
                    stroke: Stroke {
                        paint: Paint::Solid(Rgba8::WHITE),
                        width: 3.0,
                    },
                },
            },
        ],
    };

    let fb1 = SoftwareRenderer.render(&list)?;
    let fb2 = SoftwareRenderer.render(&list)?;
    assert_eq!(fb1, fb2, "renders must be byte-identical");

    // Left side of gradient rect is predominantly red; right side is predominantly blue.
    let left_idx = (35 * 120 + 18) * 4;
    let right_idx = (35 * 120 + 52) * 4;
    assert!(fb1.rgba[left_idx] > fb1.rgba[left_idx + 2]);
    assert!(fb1.rgba[right_idx + 2] > fb1.rgba[right_idx]);

    // Half-opacity green circle over black background has green channel ~128.
    let circle_idx = (85 * 120 + 85) * 4;
    assert!(fb1.rgba[circle_idx + 1] > 100 && fb1.rgba[circle_idx + 1] < 160);

    // Line at y=100, x=60 is white.
    let line_idx = (100 * 120 + 60) * 4;
    assert_eq!(fb1.rgba[line_idx], 255);
    assert_eq!(fb1.rgba[line_idx + 1], 255);
    assert_eq!(fb1.rgba[line_idx + 2], 255);
    Ok(())
}
