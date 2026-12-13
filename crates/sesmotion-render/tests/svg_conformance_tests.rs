//! Conformance tests for Phase 30 SVG & vector hardening (`SVG-01`..`SVG-16`).
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{parse_svg_to_ops, Renderer, SoftwareRenderer};

fn target_100() -> RectPx {
    RectPx {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    }
}

fn id_transform() -> Transform2D {
    Transform2D {
        x: 0.0,
        y: 0.0,
        rotation_deg: 0.0,
        scale: 1.0,
        opacity: 1.0,
    }
}

#[test]
fn svg_02_rect_rx_and_ry() {
    let svg = r##"<svg viewBox="0 0 100 100"><rect x="10" y="10" width="80" height="80" ry="12" fill="#E54B4B"/></svg>"##;
    let ops = parse_svg_to_ops(svg, "r1", target_100(), id_transform()).expect("parse");
    assert_eq!(ops.len(), 1);
    match &ops[0].shape {
        sesmotion_render::DrawShape::Rect { corner_radius, .. } => {
            assert!((*corner_radius - 12.0).abs() < 1e-3);
        }
        other => panic!("expected Rect, got {other:?}"),
    }
}

#[test]
fn svg_06_07_polyline_and_polygon_render_pixels() {
    let svg = r##"<svg viewBox="0 0 100 100">
      <polygon points="10,90 50,10 90,90" fill="#223A50"/>
      <polyline points="10,20 50,40 90,20" fill="none" stroke="#E54B4B" stroke-width="4"/>
    </svg>"##;
    let ops = parse_svg_to_ops(svg, "poly", target_100(), id_transform()).expect("parse");
    assert_eq!(ops.len(), 2);

    let renderer = SoftwareRenderer;
    let dl = sesmotion_render::DisplayList {
        width: 100,
        height: 100,
        background: sesmotion_render::Rgba8::TRANSPARENT,
        ops,
    };
    let fb = renderer.render(&dl).expect("render");
    // Center of triangle (50, 60) should be filled with #223A50
    let idx = (60 * 100 + 50) * 4;
    assert_eq!(fb.rgba[idx], 0x22);
    assert_eq!(fb.rgba[idx + 1], 0x3A);
    assert_eq!(fb.rgba[idx + 2], 0x50);
}

#[test]
fn svg_08_09_10_path_lines_beziers_and_arcs() {
    let svg = r##"<svg viewBox="0 0 100 100">
      <path d="M10 80 C 20 10, 80 10, 90 80 L 90 90 H 10 Z" fill="#E54B4B"/>
      <path d="M20 50 A 30 30 0 1 0 80 50" fill="none" stroke="#223A50" stroke-width="4"/>
    </svg>"##;
    let ops = parse_svg_to_ops(svg, "paths", target_100(), id_transform()).expect("parse");
    assert_eq!(ops.len(), 2);
}

#[test]
fn svg_11_13_16_groups_transforms_and_text() {
    let svg = r##"<svg viewBox="0 0 100 100">
      <g fill="#E54B4B" transform="translate(20, 10) scale(1)">
        <rect x="0" y="0" width="30" height="30"/>
      </g>
      <text x="50" y="70" fill="#223A50" font-size="16">PYT</text>
    </svg>"##;
    let ops = parse_svg_to_ops(svg, "grp", target_100(), id_transform()).expect("parse");
    assert_eq!(ops.len(), 2);
    match &ops[0].shape {
        sesmotion_render::DrawShape::Rect { rect, .. } => {
            assert!((rect.x - 20.0).abs() < 1e-3);
            assert!((rect.y - 10.0).abs() < 1e-3);
        }
        other => panic!("expected Rect, got {other:?}"),
    }
}
