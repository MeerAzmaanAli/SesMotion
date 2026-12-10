#![allow(missing_docs)]

use sesmotion_anim::{apply_loop, LoopMode, MotionPath};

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
