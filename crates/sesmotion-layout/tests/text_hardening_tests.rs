//! Conformance tests for Phase 31 Text & Fonts Hardening (`P31-T1`..`P31-T6`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_layout::{
    apply_bidi_visual_order, apply_latin_ligatures, contains_rtl, detect_script,
    resolve_fallback_font, text_corpus_6, wrap_with_max_lines, FontLoadWarning, GlyphTransform,
    OpenTypeFeatures, RichSpan, ScriptKind,
};

#[test]
fn p31_t1_scripts_bidi_ligatures_and_fallback() {
    assert_eq!(detect_script('A'), ScriptKind::Latin);
    assert_eq!(detect_script('न'), ScriptKind::Devanagari);
    assert_eq!(detect_script('م'), ScriptKind::Arabic);
    assert_eq!(detect_script('東'), ScriptKind::Cjk);
    assert_eq!(detect_script('🌍'), ScriptKind::Emoji);

    assert!(contains_rtl("مرحبا"));
    assert!(!contains_rtl("Hello"));
    assert_eq!(apply_bidi_visual_order("abc"), "abc");
    assert_eq!(apply_bidi_visual_order("مب"), "بم");

    assert_eq!(apply_latin_ligatures("office"), "o\u{FB03}ce");
    assert_eq!(apply_latin_ligatures("fly"), "\u{FB02}y");

    let chain = [
        ("Inter", ScriptKind::Latin),
        ("NotoSansDevanagari", ScriptKind::Devanagari),
    ];
    assert_eq!(
        resolve_fallback_font(ScriptKind::Devanagari, &chain),
        Some("NotoSansDevanagari")
    );
}

#[test]
fn p31_t2_wrapping_with_max_lines_and_ellipsis() {
    let lines = wrap_with_max_lines("one two three four five six", 10, 2);
    assert_eq!(lines.len(), 2);
    assert!(lines[1].ends_with("..."));
}

#[test]
fn p31_t3_t4_t5_t6_rich_spans_opentype_glyphs_and_corpus() {
    let span = RichSpan {
        text: "Bold".to_owned(),
        weight: 700,
        color: "#E54B4B".to_owned(),
        size: 48.0,
        highlight: Some("#FFF3B0".to_owned()),
        stroke_width: 2.0,
    };
    assert_eq!(span.weight, 700);

    let ot = OpenTypeFeatures::default();
    assert!(ot.liga && ot.kern);

    let warn = FontLoadWarning {
        requested: "MissingFont".to_owned(),
        substitute: "BuiltinFont".to_owned(),
        hint: "Install MissingFont or use a bundled font.".to_owned(),
    };
    assert_eq!(warn.substitute, "BuiltinFont");

    let g = GlyphTransform {
        ch: 'A',
        x: 10.0,
        y: 20.0,
        rotation_deg: 15.0,
        scale: 1.2,
    };
    assert_eq!(g.ch, 'A');

    let corpus = text_corpus_6();
    assert_eq!(corpus.len(), 6);
}
