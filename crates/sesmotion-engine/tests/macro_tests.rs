#![allow(clippy::expect_used, missing_docs)]

use serde_json::{json, Map};
use sesmotion_core::AspectRatio;
use sesmotion_engine::{MacroDef, MacroParam, Session};

#[test]
fn builtin_component_macros_run_and_create_items() {
    for (name, prefix) in [
        ("title_card", "tc"),
        ("lower_third", "lt"),
        ("stat_card", "sc"),
        ("callout", "co"),
    ] {
        let mut session = Session::new(AspectRatio::R16x9, 30, "default_dark");
        let mut args = Map::new();
        args.insert("id_prefix".to_owned(), json!(prefix));
        let res = session
            .run_macro(name, &args)
            .expect("builtin macro should run");
        assert!(!res.summary.scenes[0].item_ids.is_empty());
        assert!(!res.diff.is_empty());
    }
}

#[test]
fn custom_parameterized_macro_substitutes_and_validates() {
    let mut session = Session::new(AspectRatio::R16x9, 30, "default_dark");
    session
        .define_macro(MacroDef {
            name: "badge".to_owned(),
            description: "Simple rounded badge".to_owned(),
            params: vec![
                MacroParam {
                    name: "id".to_owned(),
                    default: None,
                },
                MacroParam {
                    name: "color".to_owned(),
                    default: Some(json!("#3B82F6")),
                },
            ],
            commands: vec![json!({
                "cmd": "add",
                "id": "{{id}}",
                "type": "rect",
                "props": { "x": "50%", "y": "50%", "width": "20%", "height": "10%", "fill": "{{color}}" }
            })],
        })
        .expect("define macro");

    let mut args = Map::new();
    args.insert("id".to_owned(), json!("my_badge"));
    let res = session.run_macro("badge", &args).expect("run badge macro");
    assert_eq!(res.summary.scenes[0].item_ids.len(), 1);

    let missing_err = session
        .run_macro("badge", &Map::new())
        .expect_err("missing required param should fail");
    assert_eq!(missing_err.code, "E_MISSING_MACRO_PARAM");
}
