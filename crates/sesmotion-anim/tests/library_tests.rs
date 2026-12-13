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

#[test]
fn p21_t4_match_cut_morphs_same_id_items_automatically() {
    use sesmotion_anim::{evaluate_project, TimelineSample};
    use sesmotion_core::{AspectRatio, Canvas, Project, Transition, TransitionKind};

    let reg = ItemRegistry::v1();
    let make_hero = |x: f64| {
        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!(x));
        props.insert("y".to_owned(), json!(200.0));
        props.insert("width".to_owned(), json!(100.0));
        props.insert("height".to_owned(), json!(100.0));
        Item {
            id: "hero".to_owned(),
            item_type: ItemType::Rect,
            props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        }
    };

    let proj = Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 1080,
            height: 1080,
            fps: 30,
            background: None,
            motion_blur: Default::default(),
        },
        theme: "default_dark".to_owned(),
        scenes: vec![
            Scene {
                id: "s1".to_owned(),
                duration: 1.0,
                transition: Some(Transition {
                    kind: TransitionKind::MatchCut,
                    dur: Some(0.5),
                }),
                camera: None,
                items: vec![make_hero(200.0)],
            },
            Scene {
                id: "s2".to_owned(),
                duration: 1.0,
                transition: None,
                camera: None,
                items: vec![make_hero(800.0)],
            },
        ],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
        tools: IndexMap::new(),
        paths: IndexMap::new(),
        feel: None,

        pack: None,
    };

    // Frame 22 is inside the 0.5s transition (frames 15..30)
    let sample = evaluate_project(&proj, &reg, 22, 0.5).expect("eval transition");
    match sample {
        TimelineSample::Transition {
            kind,
            from,
            to,
            progress,
        } => {
            assert_eq!(kind, TransitionKind::MatchCut);
            assert!(progress > 0.0 && progress < 1.0);
            assert_eq!(from.props_by_id["hero"]["x"], to.props_by_id["hero"]["x"]);
            assert!(
                matches!(to.props_by_id["hero"]["x"], PropValue::Unit(Unit::Px(x)) if x > 200.0 && x < 800.0),
                "expected morphed x between 200 and 800, got {:?}",
                to.props_by_id["hero"]["x"]
            );
        }
        TimelineSample::Single(_) => unreachable!("expected Transition sample"),
    }
}

#[test]
fn p21_t5_choreography_helpers() {
    use sesmotion_anim::{
        choreo_cascade, choreo_hold, choreo_on_beat, choreo_sequence, choreo_stagger,
    };
    use sesmotion_core::MarkerStub;

    assert_eq!(choreo_stagger(1.0, 0.1, 3), vec![1.0, 1.1, 1.2]);
    let casc = choreo_cascade(0.0, 0.2, 0.5, 3);
    assert_eq!(casc.len(), 3);
    assert!((casc[1] - 0.2).abs() < 1e-6);
    assert!((casc[2] - 0.3).abs() < 1e-6);

    let seq = choreo_sequence(0.0, &[0.5, 0.4, 0.3], 0.1);
    assert_eq!(seq.len(), 3);
    assert!((seq[0] - 0.0).abs() < 1e-9);
    assert!((seq[1] - 0.4).abs() < 1e-9);
    assert!((seq[2] - 0.7).abs() < 1e-9);

    let markers = vec![
        MarkerStub {
            name: "b1".to_owned(),
            at: 0.5,
            kind: Some("beat".to_owned()),
        },
        MarkerStub {
            name: "b2".to_owned(),
            at: 1.25,
            kind: Some("beat".to_owned()),
        },
    ];
    assert_eq!(choreo_on_beat(&markers, 1), Some(1.25));
    let (hold_s, hold_e) = choreo_hold(1.0, 0.3, 0.4);
    assert!((hold_s - 1.0).abs() < 1e-9);
    assert!((hold_e - 1.7).abs() < 1e-9);
}

#[test]
fn p21_t6_feel_setting_and_vocabulary_mapping() {
    use sesmotion_anim::{evaluate_with_paths_and_feel, feel_easing, lookup_motion_vocabulary};
    use sesmotion_core::Feel;

    assert_eq!(
        feel_easing(Feel::Bouncy, MotionCategory::Entrance),
        "out_back"
    );
    assert_eq!(
        feel_easing(Feel::Snappy, MotionCategory::Entrance),
        "out_cubic"
    );
    assert_eq!(
        feel_easing(Feel::Smooth, MotionCategory::Entrance),
        "in_out_cubic"
    );

    let punchy = lookup_motion_vocabulary("punchy").expect("punchy");
    assert!(punchy.overshoot > 1.0);
    assert_eq!(punchy.easing, "out_back");
    assert!(lookup_motion_vocabulary("floaty").is_some());
    assert!(lookup_motion_vocabulary("crisp").is_some());

    let reg = ItemRegistry::v1();
    let scene = Scene {
        id: "s1".to_owned(),
        duration: 1.0,
        transition: None,
        camera: None,
        items: vec![Item {
            id: "box".to_owned(),
            item_type: ItemType::Rect,
            props: IndexMap::new(),
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: None,
                track: None,
                at: Some(TimingOffset::Seconds(0.0)),
                dur: Some(0.5),
                ease: None,
                stagger: None,
                follow_path: None,
                motion: Some(MotionSpec {
                    name: "pop".to_owned(),
                    params: IndexMap::new(),
                }),
            }],
            children: Vec::new(),
        }],
    };
    let e_bouncy = evaluate_with_paths_and_feel(
        &scene,
        30,
        &reg,
        10,
        0.0,
        &[],
        0.0,
        &IndexMap::new(),
        Some(Feel::Bouncy),
    )
    .expect("bouncy");
    let e_smooth = evaluate_with_paths_and_feel(
        &scene,
        30,
        &reg,
        10,
        0.0,
        &[],
        0.0,
        &IndexMap::new(),
        Some(Feel::Smooth),
    )
    .expect("smooth");
    assert_ne!(
        e_bouncy.props_by_id["box"]["scale"],
        e_smooth.props_by_id["box"]["scale"]
    );
}
