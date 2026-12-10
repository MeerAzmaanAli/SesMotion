//! Tests for atomic transactions, rollback, undo/redo, diff, and random command sequences (P1-T4).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{ItemRegistry, ItemType, SceneTree, TreeError};
use sesmotion_engine::{Command, CommandError, DiffEntry, TransactionHistory};

fn add_rect(id: &str) -> Command {
    let mut props = IndexMap::new();
    props.insert("width".to_owned(), json!(100));
    Command::Add {
        id: id.to_owned(),
        item_type: ItemType::Rect,
        parent: None,
        z_index: None,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
    }
}

#[test]
fn atomic_batch_rolls_back_on_error() {
    let mut history = TransactionHistory::new(SceneTree::new(), ItemRegistry::v1());

    let res = history.apply_batch(&[
        add_rect("first"),
        add_rect("second"),
        Command::Set {
            id: "does_not_exist".to_owned(),
            props: IndexMap::new(),
        },
    ]);

    assert_eq!(
        res,
        Err(CommandError::Tree(TreeError::UnknownItem(
            "does_not_exist".to_owned()
        )))
    );
    assert!(history.tree().is_empty());
    assert_eq!(history.snapshot_count(), 1);
}

#[test]
fn undo_redo_and_diff_work() -> Result<(), CommandError> {
    let mut history = TransactionHistory::new(SceneTree::new(), ItemRegistry::v1());

    let diff1 = history.apply_batch(&[add_rect("box_a"), add_rect("box_b")])?;
    assert_eq!(
        diff1,
        vec![
            DiffEntry::Added {
                id: "box_a".to_owned(),
                item_type: ItemType::Rect,
            },
            DiffEntry::Added {
                id: "box_b".to_owned(),
                item_type: ItemType::Rect,
            },
        ]
    );
    assert_eq!(history.tree().len(), 2);

    let mut set_props = IndexMap::new();
    set_props.insert("opacity".to_owned(), json!(0.5));
    let diff2 = history.apply_batch(&[Command::Set {
        id: "box_a".to_owned(),
        props: set_props,
    }])?;
    assert_eq!(
        diff2,
        vec![DiffEntry::Modified {
            id: "box_a".to_owned(),
            changed_props: vec!["opacity".to_owned()],
            parent_changed: false,
            z_order_changed: false,
        }]
    );

    assert!(history.undo());
    assert_eq!(history.cursor(), 1);
    assert!(history.redo());
    assert_eq!(history.cursor(), 2);

    // Undo once and apply a new batch: redo history should be truncated.
    assert!(history.undo());
    history.apply_batch(&[Command::Remove {
        id: "box_b".to_owned(),
    }])?;
    assert_eq!(history.snapshot_count(), 3);
    assert!(!history.redo());
    assert_eq!(history.tree().len(), 1);

    let full_diff = history.diff_snapshots(0, 2);
    assert_eq!(
        full_diff,
        Some(vec![DiffEntry::Added {
            id: "box_a".to_owned(),
            item_type: ItemType::Rect,
        }])
    );
    Ok(())
}

#[test]
fn random_command_sequences_never_panic_and_leave_valid_tree() {
    let mut history = TransactionHistory::new(SceneTree::new(), ItemRegistry::v1());
    let ids = ["alpha", "beta", "gamma", "delta", "grp_1", "grp_2"];
    let mut seed: u64 = 0x5E50_1107_CAFE_BABE;

    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    for _ in 0..500 {
        let id = ids[(next_u64() as usize) % ids.len()];
        let target = ids[(next_u64() as usize) % ids.len()];
        let cmd = match next_u64() % 6 {
            0 => add_rect(id),
            1 => {
                let mut props = IndexMap::new();
                props.insert("opacity".to_owned(), json!(0.75));
                Command::Set {
                    id: id.to_owned(),
                    props,
                }
            }
            2 => Command::Remove { id: id.to_owned() },
            3 => Command::Move {
                id: id.to_owned(),
                parent: Some(target.to_owned()),
                z_index: None,
            },
            4 => Command::Group {
                id: id.to_owned(),
                items: vec![target.to_owned()],
                parent: None,
                z_index: None,
            },
            _ => {
                if next_u64() % 2 == 0 {
                    history.undo();
                } else {
                    history.redo();
                }
                continue;
            }
        };

        let _ = history.apply_batch(&[cmd]);
        let exported = history.tree().to_items();
        assert!(SceneTree::from_items(&exported).is_ok());
    }
}
