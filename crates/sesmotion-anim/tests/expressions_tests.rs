//! Tests for P24-T1..T3 expression engine, property links, and nested precomps.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;

use sesmotion_anim::{eval_expr, expr_loop, ExprContext, ExprError, Precomp, PropertyLinkGraph};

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
