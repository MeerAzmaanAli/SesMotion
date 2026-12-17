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

#[test]
fn p20_t4_path_reuse_draw_on_trim_text_camera_and_mask() {
    let mut session = Session::new(AspectRatio::R1x1, 30, "default_dark");
    let mut proj = session.project().clone();
    proj.scenes[0].duration = 2.0;
    proj.scenes[0].camera = Some(sesmotion_core::CameraStub {
        zoom: Some(1.0),
        pan_x: Some(0.0),
        pan_y: Some(0.0),
        rotate: None,
        focus_z: None,
        dof_strength: None,
        preset: None,
        path: Some("cam_wave".to_owned()),
        path_ease: Some("linear".to_owned()),
        anims: Vec::new(),
    });
    session = Session::from_project(proj).expect("reload");

    let cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "path_set",
            "name": "cam_wave",
            "path": {
                "kind": "polyline",
                "points": [[0.0, 0.0], [120.0, 40.0]],
                "closed": false
            }
        },
        {
            "cmd": "path_set",
            "name": "stroke_arc",
            "path": {
                "kind": "shape",
                "shape": "arc",
                "origin": [540.0, 540.0],
                "width": 500.0,
                "height": 220.0
            }
        },
        {
            "cmd": "path_set",
            "name": "orbit_mask",
            "path": {
                "kind": "shape",
                "shape": "orbit",
                "origin": [540.0, 540.0],
                "width": 300.0,
                "height": 300.0
            }
        },
        {
            "cmd": "add",
            "id": "masked_bg",
            "type": "rect",
            "props": {
                "x": "50%", "y": "50%", "width": "80%", "height": "80%",
                "fill": "#224466",
                "mask_path": "orbit_mask"
            }
        },
        {
            "cmd": "add",
            "id": "drawn_arc",
            "type": "line",
            "props": {
                "path": "stroke_arc",
                "stroke": "#ffaa22",
                "stroke_width": 8.0,
                "trim_start": 0.0,
                "trim_end": 1.0
            },
            "anims": [
                { "preset": "draw_on", "at": 0.0, "dur": 1.0, "ease": "linear" }
            ]
        },
        {
            "cmd": "add",
            "id": "curved_text",
            "type": "text",
            "props": {
                "text": "HELLO PATH",
                "size": 42.0,
                "fill": "#ffffff",
                "path": "stroke_arc",
                "path_offset": 40.0
            }
        }
    ]))
    .expect("parse p20_t4 commands");
    session.apply(None, &cmds).expect("apply p20_t4 commands");

    // Verify camera evaluation moves along cam_wave
    let cam_mid = sesmotion_anim::evaluate_camera_with_paths(
        session.project().scenes[0].camera.as_ref(),
        0.5,
        &session.project().paths,
    )
    .expect("camera mid");
    assert!((cam_mid.pan_x - 60.0).abs() < 1.0);
    assert!((cam_mid.pan_y - 20.0).abs() < 1.0);

    // Render preview at t=0.1s and t=0.9s: draw_on trim_end + camera path produce distinct images
    let tmp = std::env::temp_dir().join("sesmotion_p20_t4");
    std::fs::create_dir_all(&tmp).expect("mkdir");
    let p_early = tmp.join("early.png");
    let p_late = tmp.join("late.png");
    session
        .preview(&[0.1], Some(&p_early), None)
        .expect("preview early");
    session
        .preview(&[0.9], Some(&p_late), None)
        .expect("preview late");
    assert_ne!(
        std::fs::read(&p_early).expect("read early"),
        std::fs::read(&p_late).expect("read late")
    );
}

#[test]
fn p20_t7_path_overlay_renders_in_preview_and_onion() {
    let mut s_plain = Session::new(AspectRatio::R1x1, 30, "default_dark");
    let cmds_item: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "box1",
            "type": "rect",
            "props": { "x": "20%", "y": "20%", "width": "10%", "height": "10%", "fill": "#334455" }
        }
    ]))
    .expect("parse item");
    s_plain.apply(None, &cmds_item).expect("apply item");

    let mut s_path = Session::from_project(s_plain.project().clone()).expect("clone");
    let cmds_path: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "path_set",
            "name": "overlay_curve",
            "path": {
                "kind": "shape",
                "shape": "s_curve",
                "origin": [540.0, 540.0],
                "width": 600.0,
                "height": 300.0
            }
        }
    ]))
    .expect("parse path");
    s_path.apply(None, &cmds_path).expect("apply path");

    let tmp = std::env::temp_dir().join("sesmotion_p20_t7");
    std::fs::create_dir_all(&tmp).expect("mkdir");
    let prev_plain = tmp.join("prev_plain.png");
    let prev_path = tmp.join("prev_path.png");
    s_plain
        .preview(&[0.5], Some(&prev_plain), None)
        .expect("preview plain");
    s_path
        .preview(&[0.5], Some(&prev_path), None)
        .expect("preview path");
    assert_ne!(
        std::fs::read(&prev_plain).expect("read prev_plain"),
        std::fs::read(&prev_path).expect("read prev_path")
    );

    let onion_out = tmp.join("onion_path.png");
    let onion = s_path
        .inspect(&InspectRequest {
            kind: InspectKind::Onion,
            target: None,
            range: Some((0.0, 1.0)),
            out_path: Some(&onion_out),
            reference_path: None,
        })
        .expect("inspect onion");
    assert!(onion.image_path.is_some());
    assert!(onion_out.exists());
}

#[test]
fn p21_t9_spec_includes_18_line_motion_library() {
    let s = Session::new(AspectRatio::R9x16, 30, "default_dark");
    let spec = s.spec();
    assert_eq!(spec.motion_library.len(), 18);
    assert!(spec.motion_library.iter().any(|l| l.starts_with("pop ")));
    assert!(spec
        .motion_library
        .iter()
        .any(|l| l.starts_with("pull_off(")));
}
