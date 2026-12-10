//! Tests for image decoding/rendering and SVG lowering/rendering (P2-T5).

use image::{ImageBuffer, Rgba};
use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{
    decode_image_bytes, parse_svg_to_ops, DisplayList, DrawOp, DrawShape, ImageFit, LayerEffects,
    Renderer, Rgba8, SoftwareRenderer,
};
use std::io::Cursor;

#[test]
fn decodes_and_renders_png_image() -> Result<(), Box<dyn std::error::Error>> {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::new(4, 4);
    for px in img.pixels_mut() {
        *px = Rgba([0, 200, 100, 255]);
    }
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)?;

    let decoded = decode_image_bytes(&png_bytes)?;
    assert_eq!(decoded.width, 4);
    assert_eq!(decoded.height, 4);

    let list = DisplayList {
        width: 40,
        height: 40,
        background: Rgba8::BLACK,
        ops: vec![DrawOp {
            item_id: "img".to_owned(),
            transform: Transform2D {
                x: 20.0,
                y: 20.0,
                rotation_deg: 0.0,
                scale: 1.0,
                opacity: 1.0,
            },
            shape: DrawShape::Image {
                rect: RectPx {
                    x: 10.0,
                    y: 10.0,
                    width: 20.0,
                    height: 20.0,
                },
                image: decoded,
                fit: ImageFit::Contain,
            },
            effects: LayerEffects::default(),
        }],
    };

    let fb = SoftwareRenderer.render(&list)?;
    let center = (20 * 40 + 20) * 4;
    assert_eq!(fb.rgba[center], 0);
    assert_eq!(fb.rgba[center + 1], 200);
    assert_eq!(fb.rgba[center + 2], 100);
    Ok(())
}

#[test]
fn parses_and_renders_svg_primitives() -> Result<(), Box<dyn std::error::Error>> {
    let svg = r##"<svg viewBox="0 0 100 100">
        <rect x="10" y="10" width="80" height="80" fill="#ff0000"/>
        <circle cx="50" cy="50" r="20" fill="#0000ff"/>
    </svg>"##;

    let ops = parse_svg_to_ops(
        svg,
        "logo",
        RectPx {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        },
        Transform2D {
            x: 50.0,
            y: 50.0,
            rotation_deg: 0.0,
            scale: 1.0,
            opacity: 1.0,
        },
    )?;
    assert_eq!(ops.len(), 2);

    let fb = SoftwareRenderer.render(&DisplayList {
        width: 100,
        height: 100,
        background: Rgba8::BLACK,
        ops,
    })?;

    // Center pixel is inside the blue circle; corner (15, 15) is inside the red rect.
    let center = (50 * 100 + 50) * 4;
    assert_eq!(fb.rgba[center + 2], 255);
    let corner = (15 * 100 + 15) * 4;
    assert_eq!(fb.rgba[corner], 255);
    assert_eq!(fb.rgba[corner + 2], 0);
    Ok(())
}
