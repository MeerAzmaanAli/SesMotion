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
