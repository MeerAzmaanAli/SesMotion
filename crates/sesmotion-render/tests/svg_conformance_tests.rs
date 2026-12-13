//! Conformance tests for Phase 30 SVG & vector hardening (`SVG-01`..`SVG-16`).
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use sesmotion_layout::{RectPx, Transform2D};
use sesmotion_render::{
    compare_frame_buffers, morph_points, parse_svg_to_ops, parse_svg_to_ops_with_report,
    trim_polyline, vector_bool_sdf, Renderer, SoftwareRenderer, VectorBoolOp,
};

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

#[test]
fn p30_t6_svg_import_report_tracks_converted_and_fallback() {
    let svg = r##"<svg viewBox="0 0 100 100"><defs><filter id="f1"/></defs><rect x="10" y="10" width="80" height="80" fill="#E54B4B"/></svg>"##;
    let (ops, report) =
        parse_svg_to_ops_with_report(svg, "rep", target_100(), id_transform()).expect("parse");
    assert_eq!(ops.len(), 1);
    assert!(report.converted.contains(&"svg.rect".to_owned()));
    assert!(report
        .fallback
        .contains(&"W_FALLBACK_RASTER:svg.filter".to_owned()));
}

#[test]
fn p30_t7_path_ops_degenerate_cases() {
    let empty: Vec<[f32; 2]> = Vec::new();
    assert!(trim_polyline(&empty, 0.0, 1.0).is_empty());
    assert!(trim_polyline(&[[0.0, 0.0], [10.0, 0.0]], 0.8, 0.2).is_empty());
    assert!(morph_points(&empty, &[[1.0, 1.0]], 0.5).is_empty());
    assert!((vector_bool_sdf(0.0, 0.0, VectorBoolOp::Union) - 0.0).abs() < 1e-6);
}

#[test]
fn p30_t8_differential_render_parity() {
    let svg = r##"<svg viewBox="0 0 100 100"><rect x="0" y="0" width="100" height="100" fill="#223A50"/></svg>"##;
    let ops = parse_svg_to_ops(svg, "diff", target_100(), id_transform()).expect("parse");
    let dl = sesmotion_render::DisplayList {
        width: 100,
        height: 100,
        background: sesmotion_render::Rgba8::TRANSPARENT,
        ops,
    };
    let fb = SoftwareRenderer.render(&dl).expect("render");
    let expected = [0x22_u8, 0x3A, 0x50, 0xFF].repeat(100 * 100);
    let res = compare_frame_buffers(&fb.rgba, &expected, 0.01, 1);
    assert!(res.passed, "rmse={} max_delta={}", res.rmse, res.max_delta);
}
