//! Tests for `DisplayList` construction and `Renderer` trait (P2-T2).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{Item, ItemRegistry, ItemType, PropError, SceneTree};
use sesmotion_render::{
    build_display_list, DisplayList, DrawShape, FrameBuffer, Paint, RenderError, Renderer, Rgba8,
};

struct NullRenderer;

impl Renderer for NullRenderer {
    fn render(&self, list: &DisplayList) -> Result<FrameBuffer, RenderError> {
        let len = (list.width as usize)
            .checked_mul(list.height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(RenderError::InvalidDimensions {
                width: list.width,
                height: list.height,
            })?;
        Ok(FrameBuffer {
            width: list.width,
            height: list.height,
            rgba: vec![0; len],
        })
    }
}

#[test]
fn display_list_preserves_z_order_and_resolves_theme_tokens() -> Result<(), PropError> {
    let mut rect_props = IndexMap::new();
    rect_props.insert("fill".to_owned(), json!("$accent"));
    rect_props.insert("corner_radius".to_owned(), json!(12));

    let mut ellipse_props = IndexMap::new();
    ellipse_props.insert("fill".to_owned(), json!("#ff0000"));
    ellipse_props.insert("stroke".to_owned(), json!("#ffffff"));
    ellipse_props.insert("stroke_width".to_owned(), json!(3));

    let items = vec![
        Item {
            id: "bg_card".to_owned(),
            item_type: ItemType::Rect,
            props: rect_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        },
        Item {
            id: "dot".to_owned(),
            item_type: ItemType::Ellipse,
            props: ellipse_props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        },
    ];

    let tree = SceneTree::from_items(&items).unwrap_or_default();
    let mut theme = IndexMap::new();
    let accent = Rgba8 {
        r: 10,
        g: 20,
        b: 30,
        a: 255,
    };
    theme.insert("accent".to_owned(), accent);

    let list = build_display_list(&tree, &ItemRegistry::v1(), 100, 100, Rgba8::BLACK, &theme)?;
    assert_eq!(list.ops.len(), 2);
    assert_eq!(list.ops[0].item_id, "bg_card");
    assert_eq!(list.ops[1].item_id, "dot");

    if let DrawShape::Rect {
        fill,
        corner_radius,
        ..
    } = &list.ops[0].shape
    {
        assert_eq!(fill, &Some(Paint::Solid(accent)));
        assert!((corner_radius - 12.0).abs() < f64::EPSILON);
    }

    let fb = NullRenderer.render(&list);
    assert!(fb.is_ok());
    Ok(())
}
