#![allow(missing_docs)]
#![allow(clippy::expect_used)]

use sesmotion_anim::{apply_loop, CompiledPath, LoopMode, MotionPath};
use sesmotion_core::{BezierSegment, PathAsset};

#[test]
fn p8_t3_line_bezier_and_loops() {
    let line = MotionPath::Line {
        start: (0.0, 0.0),
        end: (100.0, 200.0),
    };
    assert_eq!(line.sample(0.0), (0.0, 0.0));
    assert_eq!(line.sample(0.5), (50.0, 100.0));
    assert_eq!(line.sample(1.0), (100.0, 200.0));

    let bez = MotionPath::CubicBezier {
        p0: (0.0, 0.0),
        p1: (0.0, 100.0),
        p2: (100.0, 100.0),
        p3: (100.0, 0.0),
    };
    assert_eq!(bez.sample(0.0), (0.0, 0.0));
    assert_eq!(bez.sample(1.0), (100.0, 0.0));
    let mid = bez.sample(0.5);
    assert!((mid.0 - 50.0).abs() < 1e-6);
    assert!((mid.1 - 75.0).abs() < 1e-6);

    assert!((apply_loop(1.25, LoopMode::Once) - 1.0).abs() < 1e-6);
    assert!((apply_loop(1.25, LoopMode::Loop) - 0.25).abs() < 1e-6);
    assert!((apply_loop(1.25, LoopMode::PingPong) - 0.75).abs() < 1e-6);
}

#[test]
fn p20_t1_compiled_path_arc_length_constant_speed() {
    // Non-uniform Bezier where control points bunch at the start, stretching speed in raw parameter t.
    let asset = PathAsset::Bezier {
        segments: vec![BezierSegment {
            p0: [0.0, 0.0],
            p1: [1.0, 0.0],
            p2: [2.0, 0.0],
            p3: [300.0, 0.0],
        }],
        closed: false,
    };
    let compiled = CompiledPath::compile(&asset).expect("compile bezier");
    assert!((compiled.length() - 300.0).abs() < 1e-2);

    // Sample at 11 evenly-spaced arc-length steps: segment lengths must be nearly identical!
    let pts = compiled.sample_evenly(11);
    let mut step_lens = Vec::new();
    for w in pts.windows(2) {
        let d = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        step_lens.push(d);
    }
    let avg = step_lens.iter().sum::<f64>() / (step_lens.len() as f64);
    assert!((avg - 30.0).abs() < 0.2, "expected ~30px step, got {avg}");
    for d in &step_lens {
        assert!(
            (*d - avg).abs() < 0.2,
            "arc-length step {d} deviated from constant {avg}"
        );
    }

    let tan = compiled.tangent_by_arc_length(0.5);
    assert!((tan.0 - 1.0).abs() < 1e-4);
    assert!(tan.1.abs() < 1e-4);
}

#[test]
fn p20_t1_polyline_arc_and_svg_d_compilation() {
    let poly = PathAsset::Polyline {
        points: vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
        closed: false,
    };
    let cp = CompiledPath::compile(&poly).expect("compile polyline");
    assert!((cp.length() - 200.0).abs() < 1e-6);
    let mid = cp.sample_by_arc_length(0.5);
    assert!((mid.0 - 100.0).abs() < 1e-4);
    assert!(mid.1.abs() < 1e-4);

    let arc = PathAsset::Arc {
        center: [0.0, 0.0],
        radius: 100.0,
        radius_y: None,
        start_deg: 0.0,
        end_deg: 180.0,
    };
    let ca = CompiledPath::compile(&arc).expect("compile arc");
    let expected_len = std::f64::consts::PI * 100.0;
    assert!((ca.length() - expected_len).abs() < 2.0);
    let top = ca.sample_by_arc_length(0.5);
    assert!(top.0.abs() < 1.0);
    assert!((top.1 - 100.0).abs() < 1.0);

    let svg = PathAsset::Svg {
        d: "M 10 10 L 110 10 C 160 10 160 110 110 110 Z".to_owned(),
    };
    let cs = CompiledPath::compile(&svg).expect("compile svg");
    assert!(cs.is_closed());
    assert!(cs.length() > 250.0);
}

#[test]
fn p20_t2_all_seven_named_shapes_compile_and_sample() {
    use sesmotion_core::NamedPathShape;

    let shapes = [
        NamedPathShape::Arc,
        NamedPathShape::SCurve,
        NamedPathShape::Loop,
        NamedPathShape::Orbit,
        NamedPathShape::Zigzag,
        NamedPathShape::Spiral,
        NamedPathShape::Wave,
    ];
    for shape in shapes {
        let asset = PathAsset::Shape {
            shape,
            origin: [540.0, 960.0],
            width: 400.0,
            height: 240.0,
            direction: 1.0,
            cycles: 3.0,
            rotation_deg: 0.0,
        };
        let compiled = CompiledPath::compile(&asset).expect("compile named shape");
        assert!(compiled.length() > 100.0, "{shape:?} length too small");
        let p0 = compiled.sample_by_arc_length(0.0);
        let p1 = compiled.sample_by_arc_length(1.0);
        if matches!(shape, NamedPathShape::Loop | NamedPathShape::Orbit) {
            assert!(compiled.is_closed());
            assert!((p0.0 - p1.0).abs() < 1e-3 && (p0.1 - p1.1).abs() < 1e-3);
        }
    }

    // Check rotation_deg around origin
    let rotated = CompiledPath::compile(&PathAsset::Shape {
        shape: NamedPathShape::Wave,
        origin: [500.0, 500.0],
        width: 200.0,
        height: 40.0,
        direction: -1.0,
        cycles: 2.0,
        rotation_deg: 90.0,
    })
    .expect("compile rotated wave");
    let start = rotated.sample_by_arc_length(0.0);
    assert!((start.0 - 500.0).abs() < 1e-3);
    assert!((start.1 - 400.0).abs() < 1e-3);
}

#[test]
fn p20_t5_path_operations_reverse_split_offset_simplify_smooth() {
    let corner = CompiledPath::compile(&PathAsset::Polyline {
        points: vec![[0.0, 0.0], [50.0, 0.1], [100.0, 0.0], [100.0, 100.0]],
        closed: false,
    })
    .expect("compile polyline");

    let rev = corner.reverse().expect("reverse");
    assert!((rev.sample_by_arc_length(0.0).0 - 100.0).abs() < 1e-4);
    assert!((rev.sample_by_arc_length(1.0).0 - 0.0).abs() < 1e-4);

    let (left, right) = corner.split(0.5).expect("split");
    assert!((left.length() + right.length() - corner.length()).abs() < 1e-2);
    assert!((left.length() - corner.length() * 0.5).abs() < 1e-2);

    let off = corner.offset(10.0).expect("offset");
    assert!((off.sample_by_arc_length(0.0).1 - 10.0).abs() < 0.5);

    let simp = corner.simplify(1.0).expect("simplify");
    assert_eq!(simp.points().len(), 3);

    let smoothed = simp.smooth_corners(2).expect("smooth");
    assert!(smoothed.points().len() > simp.points().len());
    assert!(smoothed.length() < simp.length());
}
