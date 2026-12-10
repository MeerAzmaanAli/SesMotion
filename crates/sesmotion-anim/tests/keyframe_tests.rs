//! Tests for keyframe tracks and interpolation of numbers, colors, and units (P3-T2).

use serde_json::json;
use sesmotion_anim::{evaluate_keyframe_track, AnimError};
use sesmotion_core::{Color, Keyframe, KeyframeTrack, PropKind, PropValue, Unit};

#[test]
fn interpolates_numbers_colors_and_units_with_easing() -> Result<(), AnimError> {
    let opacity_track = KeyframeTrack {
        prop: "opacity".to_owned(),
        keyframes: vec![
            Keyframe {
                t: 0.0,
                value: json!(0.0),
                ease: Some("linear".to_owned()),
            },
            Keyframe {
                t: 1.0,
                value: json!(1.0),
                ease: None,
            },
        ],
    };

    assert_eq!(
        evaluate_keyframe_track(&opacity_track, PropKind::Number, 30, 0, 0, 0.0)?,
        PropValue::Number(0.0)
    );
    assert_eq!(
        evaluate_keyframe_track(&opacity_track, PropKind::Number, 30, 0, 15, 0.0)?,
        PropValue::Number(0.5)
    );
    assert_eq!(
        evaluate_keyframe_track(&opacity_track, PropKind::Number, 30, 0, 30, 0.0)?,
        PropValue::Number(1.0)
    );

    let color_track = KeyframeTrack {
        prop: "fill".to_owned(),
        keyframes: vec![
            Keyframe {
                t: 0.0,
                value: json!("#000000"),
                ease: None,
            },
            Keyframe {
                t: 1.0,
                value: json!("#ffffff"),
                ease: None,
            },
        ],
    };
    let mid_color = evaluate_keyframe_track(&color_track, PropKind::Color, 30, 0, 15, 0.0)?;
    assert_eq!(
        mid_color,
        PropValue::Color(Color::Rgba {
            r: 128,
            g: 128,
            b: 128,
            a: 255
        })
    );

    let unit_track = KeyframeTrack {
        prop: "x".to_owned(),
        keyframes: vec![
            Keyframe {
                t: 0.0,
                value: json!("20%"),
                ease: None,
            },
            Keyframe {
                t: 1.0,
                value: json!("80%"),
                ease: None,
            },
        ],
    };
    assert_eq!(
        evaluate_keyframe_track(&unit_track, PropKind::Unit, 30, 0, 15, 0.0)?,
        PropValue::Unit(Unit::Percent(50.0))
    );
    Ok(())
}

#[test]
fn rejects_mixed_units_and_unsorted_keyframes() {
    let mixed = KeyframeTrack {
        prop: "x".to_owned(),
        keyframes: vec![
            Keyframe {
                t: 0.0,
                value: json!(10),
                ease: None,
            },
            Keyframe {
                t: 1.0,
                value: json!("50%"),
                ease: None,
            },
        ],
    };
    assert!(matches!(
        evaluate_keyframe_track(&mixed, PropKind::Unit, 30, 0, 15, 0.0),
        Err(AnimError::IncompatibleInterpolation { .. })
    ));

    let unsorted = KeyframeTrack {
        prop: "opacity".to_owned(),
        keyframes: vec![
            Keyframe {
                t: 1.0,
                value: json!(1.0),
                ease: None,
            },
            Keyframe {
                t: 0.5,
                value: json!(0.5),
                ease: None,
            },
        ],
    };
    assert!(matches!(
        evaluate_keyframe_track(&unsorted, PropKind::Number, 30, 0, 15, 0.0),
        Err(AnimError::UnsortedKeyframes(_))
    ));
}
