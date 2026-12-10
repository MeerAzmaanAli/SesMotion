//! Tests for `Session` facade, `spec`, and `preview` contact sheet (P5-T1, P5-T4, P5-T5).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, ItemType};
use sesmotion_engine::{Command, HistoryAction, Session};

#[test]
fn session_apply_get_history_spec_and_preview_workflow() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::new(AspectRatio::R9x16, 30, "default_dark");

    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!("Hello SesMotion"));
    props.insert("size".to_owned(), json!(64));

    let res = session.apply(
        None,
        &[Command::Add {
            id: "headline".to_owned(),
            item_type: ItemType::Text,
            parent: None,
            z_index: None,
            props,
            z: None,
            pivot: None,
            anims: Vec::new(),
        }],
    )?;
    assert_eq!(res.summary.scenes[0].item_ids, vec!["headline"]);

    let item_json = session.get(Some("headline"))?;
    assert_eq!(item_json["id"], "headline");

    // History undo & redo.
    session.history(HistoryAction::Undo)?;
    assert!(session.summary().scenes[0].item_ids.is_empty());
    session.history(HistoryAction::Redo)?;
    assert_eq!(session.summary().scenes[0].item_ids, vec!["headline"]);

    // Spec output.
    let spec = session.spec();
    assert_eq!(spec.presets.len(), 10);
    assert!(spec.commands.contains(&"add"));

    // Preview + contact sheet.
    let sheet_path = std::env::temp_dir().join("sesmotion_p5_preview_sheet.png");
    let preview = session.preview(&[0.0, 1.5], Some(&sheet_path), Some(180))?;
    assert_eq!(preview.frames.len(), 2);
    assert!(sheet_path.exists());
    let _ = std::fs::remove_file(&sheet_path);
    Ok(())
}
