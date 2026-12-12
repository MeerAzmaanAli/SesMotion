#![allow(missing_docs)]
#![allow(clippy::expect_used)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::{apply_library_motion, evaluate, MotionCategory, MotionLibrary};
use sesmotion_core::{
    Animation, Item, ItemRegistry, ItemType, MotionSpec, PropValue, Scene, TimingOffset, Unit,
};

#[test]
fn p21_t1_library_loads_and_validates_all_18_entries() {
    let raw_lib = MotionLibrary::from_json_str(include_str!("../src/motion_library.json"))
        .expect("builtin JSON must parse and validate");
    assert_eq!(raw_lib.list().len(), 18);
    let lib = MotionLibrary::builtin();
    lib.validate().expect("builtin library must validate");
    let entries = lib.list();
    assert_eq!(entries.len(), 18);

    let entrances = entries
        .iter()
        .filter(|e| e.category == MotionCategory::Entrance)
        .count();
    let ambient = entries
        .iter()
        .filter(|e| e.category == MotionCategory::Ambient)
        .count();
    let exits = entries
        .iter()
        .filter(|e| e.category == MotionCategory::Exit)
        .count();
    assert_eq!(entrances, 10);
    assert_eq!(ambient, 6);
    assert_eq!(exits, 2);

    // Invalid entry tests
    let bad_dur = r#"[{"name":"bad","category":"entrance","default_dur":0.0,"easing":"linear","description":"d","spec_line":"s"}]"#;
    assert!(MotionLibrary::from_json_str(bad_dur).is_err());

    let bad_ease = r#"[{"name":"bad","category":"entrance","default_dur":0.3,"easing":"nope_curve","description":"d","spec_line":"s"}]"#;
    assert!(MotionLibrary::from_json_str(bad_ease).is_err());

    let bad_name = r#"[{"name":"BadName","category":"entrance","default_dur":0.3,"easing":"linear","description":"d","spec_line":"s"}]"#;
    assert!(MotionLibrary::from_json_str(bad_name).is_err());
}

#[test]
fn p21_t2_all_10_entrances_evaluate_at_start_middle_end() {
    let reg = ItemRegistry::v1();
    let entrances = [
        "pop",
        "slide",
        "drop",
        "stamp",
        "draw_on",
        "hilite",
        "type",
        "wipe",
        "bounce_in",
        "spin_in",
    ];
    for name in entrances {
        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!(500.0));
        props.insert("y".to_owned(), json!(500.0));
        props.insert("width".to_owned(), json!(200.0));
        props.insert("height".to_owned(), json!(80.0));
        props.insert("text".to_owned(), json!("HELLO WORLD"));
        props.insert("size".to_owned(), json!(40.0));

        let item = Item {
            id: "hero".to_owned(),
            item_type: ItemType::Text,
            props,
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: None,
                track: None,
                at: Some(TimingOffset::Seconds(0.0)),
                dur: None,  // Uses library default_dur!
                ease: None, // Uses library default easing!
                stagger: None,
                follow_path: None,
                motion: Some(MotionSpec {
                    name: name.to_owned(),
                    params: IndexMap::new(),
                }),
            }],
            children: Vec::new(),
        };
        let scene = Scene {
            id: "s1".to_owned(),
            duration: 2.0,
            transition: None,
            camera: None,
            items: vec![item],
        };
        let lib = MotionLibrary::builtin();
        let entry = lib.get(name).expect("entry exists");
        let end_frame = ((entry.default_dur * 30.0).round() as u64).max(1);
        let mid_frame = end_frame / 2;

        let e0 = evaluate(&scene, 30, &reg, 0, 0.0).expect("eval start");
        let em = evaluate(&scene, 30, &reg, mid_frame, 0.0).expect("eval mid");
        let e1 = evaluate(&scene, 30, &reg, end_frame, 0.0).expect("eval end");

        assert_ne!(
            e0.props_by_id["hero"], e1.props_by_id["hero"],
            "entrance '{name}' produced no change between start and end"
        );
        assert!(em.props_by_id.contains_key("hero"));
    }
}

#[test]
fn p21_t3_all_8_ambient_and_exits_evaluate() {
    let reg = ItemRegistry::v1();
    let motions = [
        "bob",
        "drift",
        "sway",
        "shake",
        "boil",
        "camera_push",
        "pull_off",
        "shrink_out",
    ];

    for name in motions {
        let mut resolved = reg
            .resolve_props(ItemType::Rect, &IndexMap::new())
            .expect("resolve");
        resolved.insert("x".to_owned(), PropValue::Unit(Unit::Px(500.0)));
        resolved.insert("y".to_owned(), PropValue::Unit(Unit::Px(500.0)));
        let mut raw = IndexMap::new();
        let params = IndexMap::new();

        let mut r0 = resolved.clone();
        let mut raw0 = raw.clone();
        apply_library_motion(name, 0.0, 0.0, &params, &mut r0, &mut raw0).expect("t=0");

        let mut rm = resolved.clone();
        let mut rawm = raw.clone();
        apply_library_motion(name, 0.25, 0.25, &params, &mut rm, &mut rawm).expect("t=0.25");

        let mut r1 = resolved.clone();
        apply_library_motion(name, 1.0, 1.0, &params, &mut r1, &mut raw).expect("t=1");

        match name {
            "pull_off" => {
                // Moves off-canvas without fading opacity to 0
                assert_eq!(r1["opacity"], PropValue::Number(1.0));
                assert_ne!(r0["x"], r1["x"]);
            }
            "shrink_out" => {
                assert_eq!(r1["scale"], PropValue::Number(0.0));
            }
            "bob" | "sway" | "shake" => {
                // Oscillatory/decaying motions differ at t=0.25 vs t=0
                assert_ne!(r0, rm, "'{name}' should change at t=0.25");
            }
            _ => {
                assert_ne!(r0, r1, "'{name}' should differ between t=0 and t=1");
            }
        }
    }
}
