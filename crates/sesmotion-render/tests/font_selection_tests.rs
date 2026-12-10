//! Integration tests for bundled `canvas-fonts` discovery and `ab_glyph` rendering.
#![allow(clippy::expect_used)]

use sesmotion_layout::{layout_text, RectPx, TextAlign, TextStyle, Transform2D};
use sesmotion_render::{
    list_available_fonts, resolve_font, DisplayList, DrawOp, DrawShape, LayerEffects, Renderer,
    Rgba8, SoftwareRenderer, TrueTypeFontMetrics,
};

fn render_text_with_font(font_name: &str) -> Vec<u8> {
    let ttf = resolve_font(font_name, 400).expect("resolve bundled font");
    let rect = RectPx {
        x: 40.0,
        y: 40.0,
        width: 560.0,
        height: 160.0,
    };
    let style = TextStyle {
        size: 64.0,
        weight: 400,
        letter_spacing: 0.0,
        line_height: 1.2,
        align: TextAlign::Center,
        max_width: rect.width,
        max_height: rect.height,
        auto_fit: false,
        min_size: 16.0,
        max_size: 120.0,
        highlight: None,
    };
    let metrics = TrueTypeFontMetrics { font: ttf };
    let layout = layout_text("SesMotion", &style, &metrics);

    let dl = DisplayList {
        width: 640,
        height: 240,
        background: Rgba8 {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        ops: vec![DrawOp {
            item_id: "t1".to_owned(),
            transform: Transform2D {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                opacity: 1.0,
            },
            effects: LayerEffects::default(),
            shape: DrawShape::Text {
                rect,
                layout,
                color: Rgba8::WHITE,
                highlight_color: None,
                weight: 400,
                font_name: Some(font_name.to_owned()),
            },
        }],
    };
    SoftwareRenderer.render(&dl).expect("render frame").rgba
}

#[test]
fn bundled_canvas_fonts_are_discoverable_and_render_distinctly() {
    let fonts = list_available_fonts();
    assert!(
        fonts.len() >= 50,
        "expected >= 50 bundled fonts, got {}",
        fonts.len()
    );
    assert!(resolve_font("Outfit", 700).is_some());
    assert!(resolve_font("Lora", 400).is_some());
    assert!(resolve_font("JetBrainsMono", 400).is_some());

    let outfit_px = render_text_with_font("Outfit");
    let lora_px = render_text_with_font("Lora");
    assert_ne!(outfit_px, lora_px, "different fonts must render distinctly");
}
