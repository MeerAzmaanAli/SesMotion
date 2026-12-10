//! Tests for `StructuredError` formatting and conversions (P1-T5).

use sesmotion_core::{ItemType, PropError, StructuredError, TreeError};

#[test]
fn tree_and_prop_errors_produce_structured_errors() {
    let tree_err = TreeError::UnknownItem("hero_title".to_owned());
    let structured = StructuredError::from(&tree_err);
    assert_eq!(structured.code, "E_UNKNOWN_ITEM");
    assert_eq!(structured.path, "items.hero_title");
    assert!(!structured.message.is_empty());
    assert!(!structured.hint.is_empty());

    let prop_err = PropError::InvalidColor {
        prop: "fill".to_owned(),
        value: "#123".to_owned(),
    };
    let structured_prop = prop_err.to_structured("hero_bg");
    assert_eq!(structured_prop.code, "E_INVALID_COLOR");
    assert_eq!(structured_prop.path, "items.hero_bg.props.fill");
    assert!(structured_prop.hint.contains("#RRGGBB"));

    let unknown_prop = PropError::UnknownProp {
        item_type: ItemType::Rect,
        prop: "bogus".to_owned(),
    }
    .to_structured("hero_bg");
    assert_eq!(unknown_prop.code, "E_UNKNOWN_PROP");
}
