//! Tests for the arena-backed `SceneTree` (P1-T1).

use indexmap::IndexMap;
use sesmotion_core::{Item, ItemType, SceneTree, TreeError};

fn make_item(id: &str, item_type: ItemType, children: Vec<Item>) -> Item {
    Item {
        id: id.to_owned(),
        item_type,
        props: IndexMap::new(),
        z: None,
        pivot: None,
        anims: Vec::new(),
        children,
    }
}

#[test]
fn insert_and_z_order_dfs() -> Result<(), TreeError> {
    let mut tree = SceneTree::new();
    let bg = tree.insert(make_item("bg", ItemType::Rect, vec![]), None, None)?;
    let grp = tree.insert(
        make_item(
            "card",
            ItemType::Group,
            vec![make_item("title", ItemType::Text, vec![])],
        ),
        None,
        None,
    )?;
    let badge = tree.insert(make_item("badge", ItemType::Ellipse, vec![]), None, Some(1))?;

    assert_eq!(tree.roots(), &[bg, badge, grp]);
    assert_eq!(tree.len(), 4);

    let dfs_ids: Vec<&str> = tree
        .z_order_dfs()
        .into_iter()
        .filter_map(|idx| tree.node(idx).map(|n| n.id.as_str()))
        .collect();
    assert_eq!(dfs_ids, vec!["bg", "badge", "card", "title"]);
    Ok(())
}

#[test]
fn unique_id_and_snake_case_enforced() -> Result<(), TreeError> {
    let mut tree = SceneTree::new();
    tree.insert(make_item("hero_title", ItemType::Text, vec![]), None, None)?;

    let dup = tree.insert(make_item("hero_title", ItemType::Rect, vec![]), None, None);
    assert_eq!(dup, Err(TreeError::DuplicateId("hero_title".to_owned())));

    let bad = tree.insert(make_item("HeroTitle", ItemType::Rect, vec![]), None, None);
    assert_eq!(bad, Err(TreeError::InvalidId("HeroTitle".to_owned())));
    Ok(())
}

#[test]
fn move_prevents_cycles_and_non_group_parents() -> Result<(), TreeError> {
    let items = vec![
        make_item(
            "outer",
            ItemType::Group,
            vec![make_item("inner", ItemType::Group, vec![])],
        ),
        make_item("leaf", ItemType::Rect, vec![]),
    ];
    let mut tree = SceneTree::from_items(&items)?;

    let cycle = tree.move_item("outer", Some("inner"), None);
    assert_eq!(
        cycle,
        Err(TreeError::CycleDetected {
            item: "outer".to_owned(),
            target_parent: "inner".to_owned(),
        })
    );

    let not_group = tree.move_item("inner", Some("leaf"), None);
    assert_eq!(not_group, Err(TreeError::NotAGroup("leaf".to_owned())));

    tree.move_item("leaf", Some("inner"), Some(0))?;
    let exported = tree.to_items();
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].children[0].children[0].id, "leaf");
    Ok(())
}

#[test]
fn remove_frees_subtree_and_allows_id_reuse() -> Result<(), TreeError> {
    let items = vec![make_item(
        "grp",
        ItemType::Group,
        vec![make_item("child_a", ItemType::Text, vec![])],
    )];
    let mut tree = SceneTree::from_items(&items)?;
    let removed = tree.remove("grp")?;
    assert_eq!(removed.id, "grp");
    assert!(tree.is_empty());
    assert!(tree.get("child_a").is_none());

    tree.insert(make_item("child_a", ItemType::Rect, vec![]), None, None)?;
    assert_eq!(tree.len(), 1);
    Ok(())
}
