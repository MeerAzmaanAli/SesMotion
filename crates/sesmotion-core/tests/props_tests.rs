//! Tests for typed properties, unit/color/anchor parsing, and `ItemRegistry` (P1-T2).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{Anchor, Color, ItemRegistry, ItemType, PropError, PropValue, Unit};

#[test]
fn unit_parsing_and_resolution() -> Result<(), PropError> {
    let px = Unit::parse("x", &json!(120))?;
    assert_eq!(px, Unit::Px(120.0));
    assert!((px.resolve(1080.0) - 120.0).abs() < f64::EPSILON);

    let pct = Unit::parse("x", &json!("50%"))?;
    assert_eq!(pct, Unit::Percent(50.0));
    assert!((pct.resolve(1080.0) - 540.0).abs() < f64::EPSILON);

    assert!(Unit::parse("x", &json!("not_a_unit")).is_err());
    Ok(())
}

#[test]
fn color_parsing_hex_and_tokens() -> Result<(), PropError> {
    assert_eq!(
        Color::parse("fill", &json!("#112233"))?,
        Color::Rgba {
            r: 0x11,
            g: 0x22,
            b: 0x33,
            a: 255
        }
    );
    assert_eq!(
        Color::parse("fill", &json!("#11223380"))?,
        Color::Rgba {
            r: 0x11,
            g: 0x22,
            b: 0x33,
            a: 0x80
        }
    );
    assert_eq!(
        Color::parse("fill", &json!("$accent"))?,
        Color::Token("accent".to_owned())
    );
    assert!(Color::parse("fill", &json!("#123")).is_err());
    assert!(Color::parse("fill", &json!("$")).is_err());
    Ok(())
}

#[test]
fn registry_resolves_defaults_and_rejects_unknown_props() -> Result<(), PropError> {
    let reg = ItemRegistry::v1();
    let mut raw = IndexMap::new();
    raw.insert("text".to_owned(), json!("Hello"));
    raw.insert("size".to_owned(), json!(72.0));
    raw.insert("anchor".to_owned(), json!("top_left"));

    let resolved = reg.resolve_props(ItemType::Text, &raw)?;
    assert_eq!(
        resolved.get("text"),
        Some(&PropValue::Text("Hello".to_owned()))
    );
    assert_eq!(resolved.get("size"), Some(&PropValue::Number(72.0)));
    assert_eq!(
        resolved.get("anchor"),
        Some(&PropValue::Anchor(Anchor::TopLeft))
    );
    assert_eq!(resolved.get("opacity"), Some(&PropValue::Number(1.0)));

    raw.insert("nonexistent".to_owned(), json!(1));
    assert_eq!(
        reg.resolve_props(ItemType::Text, &raw),
        Err(PropError::UnknownProp {
            item_type: ItemType::Text,
            prop: "nonexistent".to_owned()
        })
    );
    Ok(())
}
