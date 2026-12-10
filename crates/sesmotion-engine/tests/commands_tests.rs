//! Success and failure tests for `add`, `set`, `remove`, `move`, and `group` commands (P1-T3).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{ItemRegistry, ItemType, PropError, SceneTree, TreeError};
use sesmotion_engine::{apply_command, Command, CommandError};

#[test]
fn add_set_move_group_remove_lifecycle() -> Result<(), CommandError> {
    let mut tree = SceneTree::new();
    let reg = ItemRegistry::v1();

    let mut rect_props = IndexMap::new();
    rect_props.insert("width".to_owned(), json!("80%"));
    rect_props.insert("fill".to_owned(), json!("#112233"));
    apply_command(
        &mut tree,
        &reg,
        &Command::Add {
            id: "card_bg".to_owned(),
            item_type: ItemType::Rect,
            parent: None,
            z_index: None,
            props: rect_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
        },
    )?;

    let mut title_props = IndexMap::new();
    title_props.insert("text".to_owned(), json!("Hello"));
    apply_command(
        &mut tree,
        &reg,
        &Command::Add {
            id: "card_title".to_owned(),
            item_type: ItemType::Text,
            parent: None,
            z_index: None,
            props: title_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
        },
    )?;

    // `set` updates props on existing item.
    let mut update_props = IndexMap::new();
    update_props.insert("size".to_owned(), json!(64));
    apply_command(
        &mut tree,
        &reg,
        &Command::Set {
            id: "card_title".to_owned(),
            props: update_props,
        },
    )?;
    let title_idx = tree
        .get("card_title")
        .ok_or_else(|| TreeError::UnknownItem("card_title".to_owned()))?;
    assert_eq!(
        tree.node(title_idx).and_then(|n| n.props.get("size")),
        Some(&json!(64))
    );

    // `group` wraps both items into a new group.
    apply_command(
        &mut tree,
        &reg,
        &Command::Group {
            id: "hero_card".to_owned(),
            items: vec!["card_bg".to_owned(), "card_title".to_owned()],
            parent: None,
            z_index: None,
        },
    )?;
    let exported = tree.to_items();
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].id, "hero_card");
    assert_eq!(exported[0].children.len(), 2);

    // `move` reorders child to index 0.
    apply_command(
        &mut tree,
        &reg,
        &Command::Move {
            id: "card_title".to_owned(),
            parent: Some("hero_card".to_owned()),
            z_index: Some(0),
        },
    )?;
    let exported = tree.to_items();
    assert_eq!(exported[0].children[0].id, "card_title");

    // `remove` deletes the group and its children.
    apply_command(
        &mut tree,
        &reg,
        &Command::Remove {
            id: "hero_card".to_owned(),
        },
    )?;
    assert!(tree.is_empty());
    Ok(())
}

#[test]
fn command_failure_paths() {
    let mut tree = SceneTree::new();
    let reg = ItemRegistry::v1();

    // Unknown prop rejected on `add`.
    let mut bad_props = IndexMap::new();
    bad_props.insert("bogus".to_owned(), json!(1));
    let res = apply_command(
        &mut tree,
        &reg,
        &Command::Add {
            id: "item_a".to_owned(),
            item_type: ItemType::Rect,
            parent: None,
            z_index: None,
            props: bad_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
        },
    );
    assert_eq!(
        res,
        Err(CommandError::Prop(PropError::UnknownProp {
            item_type: ItemType::Rect,
            prop: "bogus".to_owned(),
        }))
    );

    // Unknown item rejected on `set` and `remove`.
    assert_eq!(
        apply_command(
            &mut tree,
            &reg,
            &Command::Set {
                id: "missing".to_owned(),
                props: IndexMap::new(),
            },
        ),
        Err(CommandError::Tree(TreeError::UnknownItem(
            "missing".to_owned()
        )))
    );
    assert_eq!(
        apply_command(
            &mut tree,
            &reg,
            &Command::Remove {
                id: "missing".to_owned(),
            },
        ),
        Err(CommandError::Tree(TreeError::UnknownItem(
            "missing".to_owned()
        )))
    );

    // Empty group rejected.
    assert_eq!(
        apply_command(
            &mut tree,
            &reg,
            &Command::Group {
                id: "empty_grp".to_owned(),
                items: vec![],
                parent: None,
                z_index: None,
            },
        ),
        Err(CommandError::EmptyGroup("empty_grp".to_owned()))
    );
}
