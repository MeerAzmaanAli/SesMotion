//! Tests for unit and anchor layout resolution (P2-T1).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{Anchor, Item, ItemRegistry, ItemType, PropError, SceneTree, Unit};
use sesmotion_layout::{resolve_item_box, resolve_tree_layout, RectPx};

#[test]
fn resolve_item_box_all_anchors() {
    let canvas = RectPx {
        x: 0.0,
        y: 0.0,
        width: 1080.0,
        height: 1920.0,
    };

    let centered = resolve_item_box(
        canvas,
        Unit::Percent(50.0),
        Unit::Percent(50.0),
        Unit::Px(200.0),
        Unit::Px(100.0),
        Anchor::Center,
    );
    assert_eq!(
        centered,
        RectPx {
            x: 440.0,
            y: 910.0,
            width: 200.0,
            height: 100.0,
        }
    );

    let bottom_right = resolve_item_box(
        canvas,
        Unit::Px(1000.0),
        Unit::Px(1800.0),
        Unit::Px(200.0),
        Unit::Px(100.0),
        Anchor::BottomRight,
    );
    assert_eq!(
        bottom_right,
        RectPx {
            x: 800.0,
            y: 1700.0,
            width: 200.0,
            height: 100.0,
        }
    );
}

#[test]
fn group_layout_resolves_children_relative_to_parent_and_inherits_opacity(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut grp_props = IndexMap::new();
    grp_props.insert("x".to_owned(), json!(100));
    grp_props.insert("y".to_owned(), json!(200));
    grp_props.insert("width".to_owned(), json!(400));
    grp_props.insert("height".to_owned(), json!(300));
    grp_props.insert("anchor".to_owned(), json!("top_left"));
    grp_props.insert("opacity".to_owned(), json!(0.5));

    let mut child_props = IndexMap::new();
    child_props.insert("x".to_owned(), json!("50%"));
    child_props.insert("y".to_owned(), json!("50%"));
    child_props.insert("width".to_owned(), json!("50%"));
    child_props.insert("height".to_owned(), json!(100));
    child_props.insert("anchor".to_owned(), json!("center"));
    child_props.insert("opacity".to_owned(), json!(0.5));

    let items = vec![Item {
        id: "card".to_owned(),
        item_type: ItemType::Group,
        props: grp_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: vec![Item {
            id: "inner".to_owned(),
            item_type: ItemType::Rect,
            props: child_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        }],
    }];

    let tree = SceneTree::from_items(&items)?;
    let reg = ItemRegistry::v1();
    let boxes = resolve_tree_layout(&tree, &reg, 1080, 1920)?;

    let inner = boxes.get("inner").ok_or("missing inner")?;
    // Parent rect is (100, 200, 400, 300). Child 50% width = 200, centered at (300, 350) -> x=200, y=300.
    assert_eq!(
        inner.rect,
        RectPx {
            x: 200.0,
            y: 300.0,
            width: 200.0,
            height: 100.0,
        }
    );
    assert!((inner.transform.opacity - 0.25).abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn layout_rejects_invalid_props() {
    let mut bad_props = IndexMap::new();
    bad_props.insert("x".to_owned(), json!("invalid"));
    let items = vec![Item {
        id: "bad".to_owned(),
        item_type: ItemType::Rect,
        props: bad_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    }];
    let tree = SceneTree::from_items(&items);
    assert!(tree.is_ok());
    if let Ok(tree) = tree {
        let res = resolve_tree_layout(&tree, &ItemRegistry::v1(), 1080, 1920);
        assert!(matches!(res, Err(PropError::InvalidUnit { .. })));
    }
}
