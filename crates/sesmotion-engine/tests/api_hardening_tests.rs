//! Conformance tests for Phase 34 Layout, Scene Model, API, and Scripting Hardening (`P34-T1`..`P34-T6`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, ItemType};
use sesmotion_engine::{Command, Session};

#[test]
fn p34_t1_layout_invariants_across_ratios() {
    for ratio in [
        AspectRatio::R9x16,
        AspectRatio::R16x9,
        AspectRatio::R1x1,
        AspectRatio::R4x5,
    ] {
        let mut s = Session::new(ratio, 30, "default_dark");
        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!("50%"));
        props.insert("y".to_owned(), json!("50%"));
        props.insert("width".to_owned(), json!("80%"));
        props.insert("height".to_owned(), json!("20%"));
        props.insert("fill".to_owned(), json!("#FFFFFF"));
        s.apply(
            None,
            &[Command::Add {
                id: "box".to_owned(),
                item_type: ItemType::Rect,
                parent: None,
                z_index: None,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
            }],
        )
        .expect("add rect");
        assert_eq!(s.project().scenes[0].items.len(), 1);
    }
}

#[test]
fn p34_t2_t3_t4_command_fuzz_rollback_and_error_catalog() {
    let mut s = Session::new(AspectRatio::R9x16, 30, "default_dark");
    let before = s.project().clone();

    // Conflicting/invalid batch: second command targets missing item -> whole batch must roll back!
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!("50%"));
    props.insert("y".to_owned(), json!("50%"));
    props.insert("width".to_owned(), json!("20%"));
    props.insert("height".to_owned(), json!("20%"));
    props.insert("fill".to_owned(), json!("#FFFFFF"));

    let err = s
        .apply(
            None,
            &[
                Command::Add {
                    id: "temp_ok".to_owned(),
                    item_type: ItemType::Rect,
                    parent: None,
                    z_index: None,
                    props,
                    z: None,
                    pivot: None,
                    anims: Vec::new(),
                },
                Command::Remove {
                    id: "does_not_exist".to_owned(),
                },
            ],
        )
        .expect_err("must fail and roll back");

    assert!(!err.code.is_empty());
    assert!(!err.message.is_empty());
    assert!(!err.hint.is_empty());
    assert_eq!(s.project(), &before);

    // Missing scene error has code, message, and hint
    let scene_err = s
        .apply(
            None,
            &[Command::Remove {
                id: "missing_item".to_owned(),
            }],
        )
        .expect_err("missing scene");
    assert!(!scene_err.code.is_empty());
    assert!(!scene_err.hint.is_empty());
}

#[test]
fn p34_t5_t6_clean_scene_has_zero_false_positive_errors() {
    let mut s = Session::new(AspectRatio::R9x16, 30, "default_light");
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!("50%"));
    props.insert("y".to_owned(), json!("50%"));
    props.insert("width".to_owned(), json!("100%"));
    props.insert("height".to_owned(), json!("100%"));
    props.insert("fill".to_owned(), json!("#F8F5EE"));
    s.apply(
        None,
        &[
            Command::PackSet {
                pack: Some("pack:flat_explainer".to_owned()),
            },
            Command::Add {
                id: "bg".to_owned(),
                item_type: ItemType::Rect,
                parent: None,
                z_index: None,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
            },
        ],
    )
    .expect("apply");

    let issues = sesmotion_validate::validate_project(
        s.project(),
        &sesmotion_core::ItemRegistry::v1(),
        &sesmotion_validate::ValidationConfig::default(),
        &IndexMap::new(),
    );
    let errors: Vec<_> = issues
        .iter()
        .filter(|i| i.severity == sesmotion_validate::ValidationSeverity::Error)
        .collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn p35_t1_t2_agent_single_retry_repair_and_spec_completeness() {
    let spec = sesmotion_engine::build_spec();
    assert!(!spec.known_unsupported.is_empty());
    assert!(!spec.packs.is_empty());
    assert!(!spec.motion_library.is_empty());

    // Agent sends an invalid command, reads the error hint, and repairs on retry #1.
    let mut s = Session::new(AspectRatio::R9x16, 30, "default_dark");
    let err = s
        .apply(
            None,
            &[Command::Remove {
                id: "missing_node".to_owned(),
            }],
        )
        .expect_err("should fail cleanly");
    assert!(!err.hint.is_empty());

    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!("50%"));
    props.insert("y".to_owned(), json!("50%"));
    props.insert("width".to_owned(), json!("30%"));
    props.insert("height".to_owned(), json!("10%"));
    props.insert("fill".to_owned(), json!("#FFFFFF"));
    s.apply(
        None,
        &[
            Command::Add {
                id: "missing_node".to_owned(),
                item_type: ItemType::Rect,
                parent: None,
                z_index: None,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
            },
            Command::Remove {
                id: "missing_node".to_owned(),
            },
        ],
    )
    .expect("repaired on single retry");
    assert!(s.project().scenes[0].items.is_empty());
}
