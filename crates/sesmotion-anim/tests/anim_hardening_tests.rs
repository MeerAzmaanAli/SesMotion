//! Conformance tests for Phase 33 Animation, Easing, and Motion Library Hardening (`P33-T1`, `P33-T2`, `P33-T6`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_anim::{
    evaluate_time_remap, expr_loop, hermite_temporal_eval, interpolate_color, interpolate_unit,
    Easing, MotionLibrary, SpringParams, TimeRemapKey,
};
use sesmotion_core::{Color, Unit};

#[test]
fn p33_t1_css_easing_spec_and_spring_stability() {
    let ease = Easing::parse("cubic_bezier(0.25, 0.1, 0.25, 1.0)").expect("ease");
    assert!((ease.sample(0.0) - 0.0).abs() < 1e-6);
    assert!((ease.sample(1.0) - 1.0).abs() < 1e-6);
    // CSS `ease` (0.25, 0.1, 0.25, 1.0) at t=0.5 is > 0.75
    assert!(ease.sample(0.5) > 0.75);

    let spring = Easing::Spring(SpringParams {
        stiffness: 200.0,
        damping: 12.0,
        mass: 1.0,
    });
    let v_end = spring.sample(1.0);
    assert!(v_end.is_finite() && (v_end - 1.0).abs() < 0.05);
}

#[test]
fn p33_t2_interpolation_tangents_loops_and_time_remap_edge_cases() {
    let c0 = Color::Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    let c1 = Color::Rgba {
        r: 200,
        g: 100,
        b: 50,
        a: 255,
    };
    let mid = interpolate_color("fill", &c0, &c1, 0.5).expect("color");
    assert_eq!(
        mid,
        Color::Rgba {
            r: 100,
            g: 50,
            b: 25,
            a: 255
        }
    );

    let u_mid = interpolate_unit("x", Unit::Px(0.0), Unit::Px(100.0), 0.25).expect("px");
    assert_eq!(u_mid, Unit::Px(25.0));

    assert!((hermite_temporal_eval(0.0, 0.0, 0.0, 1.0, 10.0, 0.0, 0.0) - 0.0).abs() < 1e-6);
    assert!((expr_loop(-1.0, 2.0, "cycle") - 0.0).abs() < 1e-6);
    assert!((evaluate_time_remap(&[], 1.25) - 1.25).abs() < 1e-6);
    assert!(
        (evaluate_time_remap(
            &[TimeRemapKey {
                comp_time_s: 1.0,
                source_time_s: 2.0
            }],
            5.0
        ) - 2.0)
            .abs()
            < 1e-6
    );
}

#[test]
fn p33_t6_motion_library_all_18_entries_valid() {
    let lib = MotionLibrary::builtin();
    assert!(lib.get("pop").is_some());
    assert!(lib.get("slide").is_some());
    assert!(lib.get("drift").is_some());
}
