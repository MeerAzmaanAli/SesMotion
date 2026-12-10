//! Tests for text wrapping, alignment, letter spacing, highlight, and auto-fit (P2-T4).

use sesmotion_layout::{layout_text, BuiltinFont, HighlightRange, TextAlign, TextStyle};

fn base_style() -> TextStyle {
    TextStyle {
        size: 32.0,
        weight: 400,
        letter_spacing: 0.0,
        line_height: 1.2,
        align: TextAlign::Left,
        max_width: 240.0,
        max_height: 200.0,
        auto_fit: false,
        min_size: 12.0,
        max_size: 96.0,
        highlight: None,
    }
}

#[test]
fn wraps_and_aligns_text_with_highlight() {
    let mut style = base_style();
    style.align = TextAlign::Center;
    style.highlight = Some(HighlightRange { start: 6, end: 11 });

    let layout = layout_text("Hello world again", &style, &BuiltinFont);
    assert!(layout.lines.len() >= 2, "expected wrapping into >= 2 lines");
    assert!(layout.lines[0].x_offset > 0.0, "expected centered x_offset");

    let highlighted_count: usize = layout
        .lines
        .iter()
        .flat_map(|l| &l.glyphs)
        .filter(|g| g.is_highlighted)
        .count();
    assert_eq!(highlighted_count, 5);
}

#[test]
fn auto_fit_shrinks_text_to_fit_box() {
    let mut style = base_style();
    style.max_width = 160.0;
    style.max_height = 60.0;
    style.auto_fit = true;
    style.min_size = 10.0;
    style.max_size = 80.0;

    let layout = layout_text("Auto fit long headline text", &style, &BuiltinFont);
    assert!(layout.font_size < 80.0);
    assert!(layout.total_width <= style.max_width + 0.5);
    assert!(layout.total_height <= style.max_height + 0.5);
}
