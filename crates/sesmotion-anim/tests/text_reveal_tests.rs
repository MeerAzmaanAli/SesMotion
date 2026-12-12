//! Tests for text reveal presets: per_word, per_letter, typewriter, count_up (P3-T6).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::{evaluate, AnimError};
use sesmotion_core::{Animation, Item, ItemRegistry, ItemType, PropValue, Scene, TimingOffset};

fn eval_text(preset: &str, text: &str, frame: u64) -> Result<String, AnimError> {
    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!(text));
    let scene = Scene {
        id: "s1".to_owned(),
        duration: 2.0,
        transition: None,
        camera: None,
        items: vec![Item {
            id: "txt".to_owned(),
            item_type: ItemType::Text,
            props,
            z: None,
            pivot: None,
            anims: vec![Animation {
                preset: Some(preset.to_owned()),
                track: None,
                at: Some(TimingOffset::Seconds(0.0)),
                dur: Some(1.0),
                ease: Some("linear".to_owned()),
                stagger: None,
                follow_path: None,
                motion: None,
            }],
            children: Vec::new(),
        }],
    };
    let evaluated = evaluate(&scene, 30, &ItemRegistry::v1(), frame, 0.0)?;
    match evaluated.props_by_id.get("txt").and_then(|p| p.get("text")) {
        Some(PropValue::Text(s)) => Ok(s.clone()),
        _ => Ok(String::new()),
    }
}

#[test]
fn per_word_per_letter_typewriter_and_count_up() -> Result<(), AnimError> {
    assert_eq!(eval_text("per_word", "one two three four", 0)?, "");
    assert_eq!(eval_text("per_word", "one two three four", 15)?, "one two");
    assert_eq!(
        eval_text("per_word", "one two three four", 30)?,
        "one two three four"
    );

    assert_eq!(eval_text("per_letter", "ABCD", 0)?, "");
    assert_eq!(eval_text("per_letter", "ABCD", 15)?, "AB");
    assert_eq!(eval_text("per_letter", "ABCD", 30)?, "ABCD");

    assert_eq!(eval_text("typewriter", "ABCD", 0)?, "");
    assert_eq!(eval_text("typewriter", "ABCD", 15)?, "AB_");
    assert_eq!(eval_text("typewriter", "ABCD", 30)?, "ABCD");

    assert_eq!(eval_text("count_up", "$100%", 0)?, "$0%");
    assert_eq!(eval_text("count_up", "$100%", 15)?, "$50%");
    assert_eq!(eval_text("count_up", "$100%", 30)?, "$100%");
    Ok(())
}
