//! Tests for single-frame PNG export (P2-T7).

use sesmotion_encode::{encode_png_bytes, export_png_file, FrameSink, SinglePngSink};
use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{
    decode_image_bytes, DisplayList, DrawOp, DrawShape, LayerEffects, Paint, Renderer, Rgba8,
    SoftwareRenderer,
};

#[test]
fn single_frame_png_export_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let list = DisplayList {
        width: 64,
        height: 64,
        background: Rgba8::BLACK,
        ops: vec![DrawOp {
            item_id: "box_a".to_owned(),
            transform: Transform2D {
                x: 32.0,
                y: 32.0,
                rotation_deg: 0.0,
                scale: 1.0,
                opacity: 1.0,
            },
            shape: DrawShape::Rect {
                rect: RectPx {
                    x: 16.0,
                    y: 16.0,
                    width: 32.0,
                    height: 32.0,
                },
                corner_radius: 4.0,
                fill: Some(Paint::Solid(Rgba8 {
                    r: 255,
                    g: 128,
                    b: 0,
                    a: 255,
                })),
                stroke: None,
            },
            effects: LayerEffects::default(),
        }],
    };

    let fb = SoftwareRenderer.render(&list)?;
    let bytes = encode_png_bytes(&fb)?;
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");

    let decoded = decode_image_bytes(&bytes)?;
    assert_eq!(decoded.width, fb.width);
    assert_eq!(decoded.height, fb.height);
    assert_eq!(decoded.rgba, fb.rgba);

    let path = std::env::temp_dir().join("sesmotion_p2_t7_test.png");
    export_png_file(&fb, &path)?;
    assert!(path.exists());
    let _ = std::fs::remove_file(&path);

    let sink_path = std::env::temp_dir().join("sesmotion_p2_t7_sink.png");
    let mut sink = SinglePngSink::new(sink_path.clone());
    sink.write_frame(&fb)?;
    sink.finish()?;
    assert!(sink_path.exists());
    let _ = std::fs::remove_file(&sink_path);
    Ok(())
}
