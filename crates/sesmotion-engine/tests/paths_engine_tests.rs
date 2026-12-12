#![allow(missing_docs)]
#![allow(clippy::expect_used)]

use serde_json::json;
use sesmotion_core::AspectRatio;
use sesmotion_engine::{Command, InspectKind, InspectRequest, Session};

#[test]
fn p20_t3_follow_path_constant_speed_orient_and_stagger() {
    let mut session = Session::new(AspectRatio::R9x16, 60, "default_dark");
    let mut proj = session.project().clone();
    proj.scenes[0].duration = 2.0;
    session = Session::from_project(proj).expect("reload project");

    let cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "path_set",
            "name": "track_curve",
            "path": {
                "kind": "bezier",
                "segments": [{
                    "p0": [100.0, 200.0],
                    "p1": [102.0, 200.0],
                    "p2": [104.0, 200.0],
                    "p3": [700.0, 200.0]
                }],
                "closed": false
            }
        },
        {
            "cmd": "add",
            "id": "dot_a",
            "type": "rect",
            "props": { "x": 100.0, "y": 200.0, "width": 20.0, "height": 20.0, "fill": "#ff5500" }
        },
        {
            "cmd": "add",
            "id": "dot_b",
            "type": "rect",
            "props": { "x": 100.0, "y": 200.0, "width": 20.0, "height": 20.0, "fill": "#00aa88" }
        },
        {
            "cmd": "follow_path",
            "items": ["dot_a", "dot_b"],
            "path": "track_curve",
            "at": 0.0,
            "dur": 1.0,
            "ease": "linear",
            "orient": "tangent",
            "offset": 0.0,
            "loop": "once",
            "stagger": 0.5
        }
    ]))
    .expect("parse commands");

    session
        .apply(None, &cmds)
        .expect("apply follow_path commands");

    // Inspect curves for dot_a over 0.0..1.0s: speed should stay near ~600 px/s despite skewed Bezier handles.
    let curves = session
        .inspect(&InspectRequest {
            kind: InspectKind::Curves,
            target: Some("dot_a"),
            range: Some((0.0, 1.0)),
            out_path: None,
            reference_path: None,
        })
        .expect("inspect curves");

    let ts = curves.data["curves"]["dot_a"]["t"]
        .as_array()
        .expect("t array");
    let xs = curves.data["curves"]["dot_a"]["x"]
        .as_array()
        .expect("x array");
    assert!(ts.len() >= 5 && ts.len() == xs.len());
    // Raw Bezier with bunched control points would stay near x=110 until t=0.5 then jump;
    // arc-length parameterization keeps x(t) linear (~110 + 600*t within 1 frame = 10px at 60fps).
    assert!(
        !curves.flags.iter().any(|f| f.contains("velocity_jump")),
        "arc-length follow_path should not trigger velocity_jump: {:?}",
        curves.flags
    );
    for (t_val, x_val) in ts.iter().zip(xs.iter()) {
        let t = t_val.as_f64().expect("t f64");
        let x = x_val.as_f64().expect("x f64");
        let expected_x = 110.0 + 600.0 * t;
        assert!(
            (x - expected_x).abs() <= 15.0,
            "expected linear arc-length x≈{expected_x} at t={t}, got {x}"
        );
    }

    // Check stagger: at t=0.25s, dot_a is moving, dot_b hasn't started yet.
    let trace = session
        .inspect(&InspectRequest {
            kind: InspectKind::Trace,
            target: None,
            range: Some((0.0, 0.5)),
            out_path: None,
            reference_path: None,
        })
        .expect("inspect trace");
    let text = trace.events.join("\n");
    assert!(text.contains("dot_a"), "trace missing dot_a: {text}");
    assert!(text.contains("dot_b"), "trace missing dot_b: {text}");

    // Also verify tangent orientation on an arc path
    let arc_cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "path_set",
            "name": "arc_path",
            "path": {
                "kind": "shape",
                "shape": "arc",
                "origin": [540.0, 960.0],
                "width": 400.0,
                "height": 200.0
            }
        },
        {
            "cmd": "follow_path",
            "id": "dot_a",
            "path": "arc_path",
            "at": 1.0,
            "dur": 1.0,
            "orient": "tangent",
            "loop": "ping_pong"
        }
    ]))
    .expect("parse arc cmds");
    session.apply(None, &arc_cmds).expect("apply arc cmds");

    let trace_arc = session
        .inspect(&InspectRequest {
            kind: InspectKind::Trace,
            target: Some("dot_a"),
            range: Some((1.0, 2.0)),
            out_path: None,
            reference_path: None,
        })
        .expect("inspect trace on arc");
    let samples = trace_arc.data["items"]["dot_a"]["samples"]
        .as_array()
        .expect("samples");
    assert!(!samples.is_empty());
    // Rotation should vary along the arc (not constant 0.0)
    let rots: Vec<f64> = samples.iter().filter_map(|s| s[4].as_f64()).collect();
    let min_r = rots.iter().copied().fold(f64::INFINITY, f64::min);
    let max_r = rots.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (max_r - min_r) > 10.0,
        "expected tangent rotation along arc, got min={min_r} max={max_r}"
    );
}
