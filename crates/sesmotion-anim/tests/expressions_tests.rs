//! Tests for P24-T1..T3 expression engine, property links, and nested precomps.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;

use sesmotion_anim::{
    bezier_spatial_eval, eval_expr, evaluate_time_remap, expr_loop, hermite_temporal_eval,
    resolve_parent_transform, ExprContext, ExprError, Precomp, PropertyLinkGraph, TimeRemapKey,
    Transform2D,
};

#[test]
fn p24_t1_expression_engine_is_deterministic() {
    let ctx = ExprContext {
        time: 1.5,
        frame: 45,
        value: 100.0,
        index: 2,
        seed: 7,
    };
    let links = HashMap::new();
    let w1 = eval_expr("wiggle(2.0, 15.0)", &ctx, &links).expect("wiggle");
    let w2 = eval_expr("wiggle(2.0, 15.0)", &ctx, &links).expect("wiggle");
    assert_eq!(w1, w2);
    assert!((w1 - 100.0).abs() <= 15.0);

    assert!((eval_expr("linear(time, 0, 3, 0, 100)", &ctx, &links).unwrap() - 50.0).abs() < 1e-6);
    assert!((eval_expr("ease(time, 0, 3, 0, 100)", &ctx, &links).unwrap() - 50.0).abs() < 1e-6);
    assert!((eval_expr("clamp(150, 0, 100)", &ctx, &links).unwrap() - 100.0).abs() < 1e-6);
    assert!((expr_loop(2.5, 2.0, "pingpong") - 1.5).abs() < 1e-6);
}

#[test]
fn p24_t2_property_link_graph_and_cycle_detection() {
    let mut g = PropertyLinkGraph::new();
    g.add_link("b.x", "a.x");
    g.add_link("c.x", "b.x");
    let order = g.topological_order().expect("acyclic");
    assert_eq!(order, vec!["a.x", "b.x", "c.x"]);

    g.add_link("a.x", "c.x");
    let err = g.topological_order().expect_err("must detect cycle");
    assert!(matches!(err, ExprError::Cycle(_)));
    assert!(err.to_string().contains("E_EXPR_CYCLE"));
}

#[test]
fn p24_t3_nested_precomps_resolve_local_time() {
    let inner = Precomp {
        id: "inner".to_owned(),
        width: 512,
        height: 512,
        fps: 30,
        duration_s: 2.0,
        time_offset_s: 0.5,
        nested: Vec::new(),
    };
    let outer = Precomp {
        id: "outer".to_owned(),
        width: 1080,
        height: 1920,
        fps: 30,
        duration_s: 5.0,
        time_offset_s: 1.0,
        nested: vec![inner],
    };
    // parent=2.0 -> outer local=1.0 -> inner local=0.5
    assert_eq!(outer.resolve_nested_time("inner", 2.0), Some(0.5));
    // parent=1.2 -> outer local=0.2 -> before inner start (0.5)
    assert_eq!(outer.resolve_nested_time("inner", 1.2), None);
}

#[test]
fn p24_t4_time_remapping_and_speed_ramps() {
    let keys = [
        TimeRemapKey {
            comp_time_s: 0.0,
            source_time_s: 0.0,
        },
        TimeRemapKey {
            comp_time_s: 1.0,
            source_time_s: 2.0, // 2x speed
        },
        TimeRemapKey {
            comp_time_s: 3.0,
            source_time_s: 2.0, // freeze hold
        },
    ];
    assert!((evaluate_time_remap(&keys, 0.5) - 1.0).abs() < 1e-6);
    assert!((evaluate_time_remap(&keys, 2.0) - 2.0).abs() < 1e-6);
}

#[test]
fn p24_t5_null_object_parenting_with_offset() {
    let parent = Transform2D {
        x: 100.0,
        y: 50.0,
        rotation_deg: 90.0,
        scale_x: 2.0,
        scale_y: 2.0,
    };
    let child_offset = Transform2D {
        x: 10.0,
        y: 0.0,
        rotation_deg: 15.0,
        scale_x: 0.5,
        scale_y: 0.5,
    };
    let world = resolve_parent_transform(&parent, &child_offset);
    assert!((world.x - 100.0).abs() < 1e-6);
    assert!((world.y - 70.0).abs() < 1e-6);
    assert!((world.rotation_deg - 105.0).abs() < 1e-6);
    assert!((world.scale_x - 1.0).abs() < 1e-6);
}

#[test]
fn p24_t6_keyframe_tangents_and_spatial_bezier() {
    let mid = hermite_temporal_eval(0.0, 0.0, 0.0, 1.0, 100.0, 0.0, 0.5);
    assert!((mid - 50.0).abs() < 1e-6);

    let pt = bezier_spatial_eval([0.0, 0.0], [0.0, 100.0], [100.0, 100.0], [100.0, 0.0], 0.5);
    assert!((pt[0] - 50.0).abs() < 1e-6);
    assert!((pt[1] - 75.0).abs() < 1e-6);
}
