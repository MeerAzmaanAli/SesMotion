//! Tests for easing curves and springs (P3-T3).

use sesmotion_anim::{Easing, EasingError, SpringParams};

#[test]
fn all_easings_hit_zero_and_one_at_endpoints() -> Result<(), EasingError> {
    let names = [
        "linear",
        "in_quad",
        "out_quad",
        "in_out_quad",
        "in_cubic",
        "out_cubic",
        "in_out_cubic",
        "in_expo",
        "out_expo",
        "in_out_expo",
        "in_back",
        "out_back",
        "spring",
        "cubic_bezier(0.25, 0.1, 0.25, 1.0)",
    ];

    for name in names {
        let ease = Easing::parse(name)?;
        assert!((ease.sample(0.0) - 0.0).abs() < 1e-12, "{name} at 0");
        assert!((ease.sample(1.0) - 1.0).abs() < 1e-12, "{name} at 1");
        let mid = ease.sample(0.5);
        assert!(mid.is_finite(), "{name} mid must be finite");
    }

    assert!(Easing::parse("unknown_curve").is_err());
    assert!(Easing::parse("cubic_bezier(1.5, 0, 0.5, 1)").is_err());
    Ok(())
}

#[test]
fn spring_supports_overdamped_and_underdamped() {
    let under = Easing::Spring(SpringParams {
        stiffness: 200.0,
        damping: 10.0,
        mass: 1.0,
    });
    assert!(under.sample(0.35) > 0.5);

    let over = Easing::Spring(SpringParams {
        stiffness: 120.0,
        damping: 30.0,
        mass: 1.0,
    });
    let mid = over.sample(0.5);
    assert!(mid > 0.0 && mid <= 1.0);
}
