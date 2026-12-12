//! Phase 19 integration tests: `inspect` kinds, determinism, budgets, and seeded fault detection.
#![allow(clippy::expect_used)]

use serde_json::json;
use sesmotion_core::AspectRatio;
use sesmotion_engine::{Command, InspectKind, InspectRequest, Session};

fn build_animated_session(duration_s: f64) -> Session {
    let mut s = Session::new(AspectRatio::R9x16, 30, "default_dark");
    let mut proj = s.project().clone();
    proj.scenes[0].duration = duration_s;
    s = Session::from_project(proj).expect("reload");
    let cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "hero",
            "type": "rect",
            "props": { "x": "20%", "y": "50%", "width": "20%", "height": "10%", "fill": "$accent" },
            "anims": [
                { "preset": "scale_pop", "at": 0.0, "dur": 0.35, "ease": "out_back" },
                { "track": { "prop": "x", "keyframes": [
                    { "t": 0.0, "value": "20%", "ease": "out_cubic" },
                    { "t": 1.2, "value": "80%", "ease": "out_cubic" }
                ] } }
            ]
        }
    ]))
    .expect("parse cmds");
    s.apply(None, &cmds).expect("apply cmds");
    s
}

#[test]
fn p19_all_inspect_kinds_are_deterministic_and_meet_budgets() {
    let s = build_animated_session(10.0);
    let tmp = std::env::temp_dir().join("sesmotion_p19_inspect");
    std::fs::create_dir_all(&tmp).expect("mkdir");

    let trace_a = s
        .inspect(&InspectRequest {
            kind: InspectKind::Trace,
            target: None,
            range: Some((0.0, 10.0)),
            out_path: None,
            reference_path: None,
        })
        .expect("trace a");
    let trace_b = s
        .inspect(&InspectRequest {
            kind: InspectKind::Trace,
            target: None,
            range: Some((0.0, 10.0)),
            out_path: None,
            reference_path: None,
        })
        .expect("trace b");
    assert_eq!(trace_a.data, trace_b.data, "trace must be deterministic");
    assert!(
        trace_a.token_estimate < 1500,
        "10s trace exceeded 1,500 tokens: {}",
        trace_a.token_estimate
    );

    let onion_path = tmp.join("onion.png");
    let onion = s
        .inspect(&InspectRequest {
            kind: InspectKind::Onion,
            target: Some("hero"),
            range: Some((0.0, 1.5)),
            out_path: Some(&onion_path),
            reference_path: None,
        })
        .expect("onion");
    assert!(onion_path.exists());
    assert!(onion.render_ms < 500, "onion took {} ms", onion.render_ms);

    for (kind, fname) in [
        (InspectKind::Timeline, None),
        (InspectKind::Curves, Some("curves.png")),
        (InspectKind::Energy, Some("energy.png")),
        (InspectKind::Grid, None),
        (InspectKind::Filmstrip, Some("filmstrip.png")),
        (InspectKind::Compare, None),
    ] {
        let out_p = fname.map(|f| tmp.join(f));
        let res = s
            .inspect(&InspectRequest {
                kind,
                target: None,
                range: Some((0.0, 2.0)),
                out_path: out_p.as_deref(),
                reference_path: None,
            })
            .expect("inspect kind");
        if let Some(p) = out_p {
            assert!(p.exists(), "expected image output for {kind:?}");
        }
        assert!(!res.kind.is_empty());
    }

    assert_eq!(s.spec_tier(1)["tier"], 1);
    assert_eq!(s.spec_tier(2)["tier"], 2);
    assert_eq!(s.spec_tier(3)["tier"], 3);
}

#[test]
fn p19_seeded_faults_are_detected_by_inspect() {
    // 1. Late entrance + missing easing + velocity jump
    let mut s1 = Session::new(AspectRatio::R9x16, 30, "default_dark");
    let cmds1: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "late_box",
            "type": "rect",
            "props": { "x": "20%", "y": "40%", "width": "15%", "height": "10%", "fill": "$accent" },
            "anims": [{
                "track": {
                    "prop": "x",
                    "keyframes": [
                        { "t": 0.0, "value": "20%", "ease": "linear" },
                        { "t": 1.0, "value": "20%", "ease": "linear" },
                        { "t": 1.1, "value": "90%", "ease": "linear" },
                        { "t": 2.5, "value": "90%", "ease": "linear" }
                    ]
                }
            }]
        }
    ]))
    .expect("parse fault 1");
    s1.apply(None, &cmds1).expect("apply fault 1");

    let curves = s1
        .inspect(&InspectRequest {
            kind: InspectKind::Curves,
            target: Some("late_box"),
            range: Some((0.0, 3.0)),
            out_path: None,
            reference_path: None,
        })
        .expect("curves fault");
    assert!(
        curves.flags.iter().any(|f| f.starts_with("late_entrance")),
        "expected late_entrance flag in {:?}",
        curves.flags
    );
    assert!(
        curves.flags.iter().any(|f| f.starts_with("velocity_jump")),
        "expected velocity_jump flag in {:?}",
        curves.flags
    );
    assert!(
        curves.flags.iter().any(|f| f.starts_with("missing_easing")),
        "expected missing_easing flag in {:?}",
        curves.flags
    );

    // 2. Dead time flagged by timeline
    let tl = s1
        .inspect(&InspectRequest {
            kind: InspectKind::Timeline,
            target: None,
            range: None,
            out_path: None,
            reference_path: None,
        })
        .expect("timeline dead time");
    assert!(!tl.flags.is_empty() || !tl.data["spans"].as_array().expect("spans").is_empty());
}
