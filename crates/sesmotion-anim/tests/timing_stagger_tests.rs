//! Tests for stagger and relative timing (`after_previous`, `with_previous`) (P3-T7).

use indexmap::IndexMap;
use sesmotion_anim::{evaluate, AnimError};
use sesmotion_core::{Animation, Item, ItemRegistry, ItemType, PropValue, Scene, TimingOffset};

#[test]
fn relative_timing_chains_across_siblings() -> Result<(), AnimError> {
    let scene = Scene {
        id: "seq".to_owned(),
        duration: 4.0,
        transition: None,
        camera: None,
        items: vec![
            Item {
                id: "first".to_owned(),
                item_type: ItemType::Rect,
                props: IndexMap::new(),
                z: None,
                pivot: None,
                anims: vec![Animation {
                    preset: Some("fade_in".to_owned()),
                    track: None,
                    at: Some(TimingOffset::Seconds(0.0)),
                    dur: Some(1.0),
                    ease: Some("linear".to_owned()),
                    stagger: None,
                    follow_path: None,
                    motion: None,
                }],
                children: Vec::new(),
            },
            Item {
                id: "second".to_owned(),
                item_type: ItemType::Rect,
                props: IndexMap::new(),
                z: None,
                pivot: None,
                anims: vec![Animation {
                    preset: Some("fade_in".to_owned()),
                    track: None,
                    at: Some(TimingOffset::Relative("after_previous".to_owned())),
                    dur: Some(1.0),
                    ease: Some("linear".to_owned()),
                    stagger: None,
                    follow_path: None,
                    motion: None,
                }],
                children: Vec::new(),
            },
            Item {
                id: "third".to_owned(),
                item_type: ItemType::Rect,
                props: IndexMap::new(),
                z: None,
                pivot: None,
                anims: vec![Animation {
                    preset: Some("fade_in".to_owned()),
                    track: None,
                    at: Some(TimingOffset::Relative("with_previous".to_owned())),
                    dur: Some(1.0),
                    ease: Some("linear".to_owned()),
                    stagger: None,
                    follow_path: None,
                    motion: None,
                }],
                children: Vec::new(),
            },
        ],
    };

    let reg = ItemRegistry::v1();
    // At t=1.5s (frame 45 @ 30fps): `first` is done (1.0), `second` and `third` are at 0.5.
    let eval = evaluate(&scene, 30, &reg, 45, 0.0)?;
    assert_eq!(
        eval.props_by_id.get("first").and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(1.0))
    );
    assert_eq!(
        eval.props_by_id
            .get("second")
            .and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(0.5))
    );
    assert_eq!(
        eval.props_by_id.get("third").and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(0.5))
    );
    Ok(())
}

#[test]
fn group_stagger_offsets_children() -> Result<(), AnimError> {
    let child_anim = Animation {
        preset: Some("fade_in".to_owned()),
        track: None,
        at: Some(TimingOffset::Seconds(0.0)),
        dur: Some(1.0),
        ease: Some("linear".to_owned()),
        stagger: None,
        follow_path: None,
        motion: None,
    };
    let scene = Scene {
        id: "staggered".to_owned(),
        duration: 4.0,
        transition: None,
        camera: None,
        items: vec![Item {
            id: "list".to_owned(),
            item_type: ItemType::Group,
            props: IndexMap::new(),
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: Some("fade_in".to_owned()),
                track: None,
                at: Some(TimingOffset::Seconds(0.0)),
                dur: Some(0.5),
                ease: Some("linear".to_owned()),
                stagger: Some(0.5),
                follow_path: None,
                motion: None,
            }],
            children: vec![
                Item {
                    id: "c0".to_owned(),
                    item_type: ItemType::Rect,
                    props: IndexMap::new(),
                    z: None,
                    pivot: None,
                    anims: vec![child_anim.clone()],
                    children: Vec::new(),
                },
                Item {
                    id: "c1".to_owned(),
                    item_type: ItemType::Rect,
                    props: IndexMap::new(),
                    z: None,
                    pivot: None,
                    anims: vec![child_anim],
                    children: Vec::new(),
                },
            ],
        }],
    };

    let reg = ItemRegistry::v1();
    // At t=0.5s (frame 15): c0 is at 0.5, c1 hasn't started yet (0.0).
    let eval = evaluate(&scene, 30, &reg, 15, 0.0)?;
    assert_eq!(
        eval.props_by_id.get("c0").and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(0.5))
    );
    assert_eq!(
        eval.props_by_id.get("c1").and_then(|p| p.get("opacity")),
        Some(&PropValue::Number(0.0))
    );
    Ok(())
}
