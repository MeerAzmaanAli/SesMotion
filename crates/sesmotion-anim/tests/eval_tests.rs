//! Tests for pure `evaluate(scene, fps, registry, frame, subframe)` (P3-T4).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::{evaluate, AnimError};
use sesmotion_core::{
    Animation, Item, ItemRegistry, ItemType, Keyframe, KeyframeTrack, PropValue, Scene,
    TimingOffset,
};

#[test]
fn evaluate_is_pure_and_interpolates_tracks() -> Result<(), AnimError> {
    let scene = Scene {
        id: "intro".to_owned(),
        duration: 2.0,
        transition: None,
        camera: None,
        items: vec![Item {
            id: "box_a".to_owned(),
            item_type: ItemType::Rect,
            props: IndexMap::new(),
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: None,
                track: Some(KeyframeTrack {
                    prop: "opacity".to_owned(),
                    keyframes: vec![
                        Keyframe {
                            t: 0.0,
                            value: json!(0.0),
                            ease: None,
                        },
                        Keyframe {
                            t: 1.0,
                            value: json!(1.0),
                            ease: None,
                        },
                    ],
                }),
                at: Some(TimingOffset::Seconds(0.5)),
                dur: Some(1.0),
                ease: None,
                stagger: None,
                follow_path: None,
                motion: None,
            }],
            children: Vec::new(),
        }],
    };

    let reg = ItemRegistry::v1();
    let eval_a = evaluate(&scene, 30, &reg, 30, 0.0)?; // 1.0s -> halfway through [0.5s, 1.5s]
    let eval_b = evaluate(&scene, 30, &reg, 30, 0.0)?;
    assert_eq!(eval_a, eval_b, "evaluate must be pure");

    let props = eval_a.props_by_id.get("box_a");
    assert_eq!(
        props.and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(0.5))
    );
    Ok(())
}

#[test]
fn animation_outside_scene_duration_returns_error() {
    let scene = Scene {
        id: "short".to_owned(),
        duration: 1.0,
        transition: None,
        camera: None,
        items: vec![Item {
            id: "box_a".to_owned(),
            item_type: ItemType::Rect,
            props: IndexMap::new(),
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: Some("fade_in".to_owned()),
                track: None,
                at: Some(TimingOffset::Seconds(0.8)),
                dur: Some(0.5),
                ease: None,
                stagger: None,
                follow_path: None,
                motion: None,
            }],
            children: Vec::new(),
        }],
    };

    let res = evaluate(&scene, 30, &ItemRegistry::v1(), 0, 0.0);
    assert!(matches!(res, Err(AnimError::TimeOutOfScene { .. })));
}
