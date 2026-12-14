#![allow(clippy::expect_used, missing_docs)]

use sesmotion_anim::{
    boil_offset, build_cutout_character_items, quantize_frame_hold, solve_skeleton_fk,
    solve_two_bone_ik, Bone, Skeleton, WordTimestamp,
};
use sesmotion_core::{Anchor, Item, ItemRegistry, ItemType, SceneTree};
use sesmotion_layout::resolve_tree_layout;

#[test]
fn p15_pivot_fk_ik_frame_hold_boil_and_cutout_character() {
    // 1. P15-T1: Pivot point resolution
    let item = Item {
        id: "arm".to_owned(),
        item_type: ItemType::Rect,
        props: Default::default(),
        z: None,
        pivot: Some(Anchor::TopLeft),
        anims: Vec::new(),
        children: Vec::new(),
    };
    let tree = SceneTree::from_items(&[item]).expect("tree");
    let layout = resolve_tree_layout(&tree, &ItemRegistry::v1(), 1000, 1000).expect("layout");
    let arm_box = layout.get("arm").expect("arm box");
    assert!((arm_box.transform.x - arm_box.rect.x).abs() < 1e-6);
    assert!((arm_box.transform.y - arm_box.rect.y).abs() < 1e-6);

    // 2. P15-T2: Skeleton FK
    let skel = Skeleton {
        root_x: 100.0,
        root_y: 100.0,
        bones: vec![
            Bone {
                id: "upper".to_owned(),
                parent: None,
                length: 80.0,
                angle_deg: 0.0,
            },
            Bone {
                id: "lower".to_owned(),
                parent: Some("upper".to_owned()),
                length: 60.0,
                angle_deg: 90.0,
            },
        ],
    };
    let solved = solve_skeleton_fk(&skel);
    let lower = solved.get("lower").expect("lower bone");
    assert!((lower.end_x - 180.0).abs() < 1e-6);
    assert!((lower.end_y - 160.0).abs() < 1e-6);

    // 3. P15-T3: Two-bone IK never exceeds l1 + l2
    let (_a1, _a2, ex, ey) = solve_two_bone_ik(0.0, 0.0, 100.0, 100.0, 500.0, 0.0, 1.0);
    let dist = (ex * ex + ey * ey).sqrt();
    assert!(
        dist <= 200.0 + 1e-6,
        "IK limb exceeded length limit: {dist}"
    );

    // 4. P15-T4: Frame hold (on twos) & deterministic boil
    assert_eq!(quantize_frame_hold(0, 2), 0);
    assert_eq!(quantize_frame_hold(1, 2), 0);
    assert_eq!(quantize_frame_hold(2, 2), 2);
    assert_eq!(quantize_frame_hold(3, 2), 2);
    assert_eq!(
        boil_offset("head", 2, 2, 3.0),
        boil_offset("head", 3, 2, 3.0)
    );

    // 5. P15-T5: Cut-out character driven by word timing
    let words = vec![
        WordTimestamp {
            word: "Hello".to_owned(),
            start: 0.2,
            end: 0.6,
            stress: false,
        },
        WordTimestamp {
            word: "SesMotion".to_owned(),
            start: 0.7,
            end: 1.2,
            stress: true,
        },
    ];
    let items = build_cutout_character_items("hero", &words);
    assert_eq!(items.len(), 4); // torso + head + 2 mouth shapes
}

#[test]
fn group_two_bone_ik_solves_child_rotations_in_scene_eval() {
    use indexmap::IndexMap;
    use serde_json::json;
    use sesmotion_anim::evaluate_project;
    use sesmotion_core::{AspectRatio, Canvas, Project, Scene, SCHEMA_VERSION_V1};

    let mut group_props = IndexMap::new();
    group_props.insert("ik_target_x".to_owned(), json!(100.0));
    group_props.insert("ik_target_y".to_owned(), json!(100.0));
    group_props.insert("ik_l1".to_owned(), json!(80.0));
    group_props.insert("ik_l2".to_owned(), json!(80.0));

    let project = Project {
        version: SCHEMA_VERSION_V1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 500,
            height: 500,
            fps: 30,
            background: None,
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        tools: Default::default(),
        paths: Default::default(),
        feel: None,
        pack: None,
        scenes: vec![Scene {
            id: "ik_scene".to_owned(),
            duration: 1.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "arm_ik".to_owned(),
                item_type: ItemType::Group,
                props: group_props,
                z: None,
                pivot: None,
                anims: Vec::new(),
                children: vec![Item {
                    id: "upper_arm".to_owned(),
                    item_type: ItemType::Group,
                    props: IndexMap::new(),
                    z: None,
                    pivot: None,
                    anims: Vec::new(),
                    children: vec![Item {
                        id: "forearm".to_owned(),
                        item_type: ItemType::Rect,
                        props: IndexMap::new(),
                        z: None,
                        pivot: None,
                        anims: Vec::new(),
                        children: Vec::new(),
                    }],
                }],
            }],
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
    };

    let sample = evaluate_project(&project, &ItemRegistry::v1(), 0, 0.0).expect("evaluate IK");
    let eval = match sample {
        sesmotion_anim::TimelineSample::Single(s) => s,
        sesmotion_anim::TimelineSample::Transition { to, .. } => to,
    };

    let upper_node = eval
        .tree
        .get("upper_arm")
        .and_then(|idx| eval.tree.node(idx))
        .expect("upper_arm node");
    let lower_node = eval
        .tree
        .get("forearm")
        .and_then(|idx| eval.tree.node(idx))
        .expect("forearm node");

    assert!(upper_node.props.contains_key("rotation"));
    assert!(lower_node.props.contains_key("rotation"));
}
