//! Phase 2 spike benchmark & golden determinism tests (P2-T8).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{Item, ItemRegistry, ItemType, SceneTree};
use sesmotion_render::{build_display_list, Renderer, Rgba8, SoftwareRenderer};
use std::time::Instant;

fn make_20_item_scene() -> SceneTree {
    let mut items = Vec::new();
    for i in 0..16 {
        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!(format!("{}%", 10 + (i % 4) * 25)));
        props.insert("y".to_owned(), json!(format!("{}%", 15 + (i / 4) * 20)));
        props.insert("width".to_owned(), json!(180));
        props.insert("height".to_owned(), json!(180));
        if i % 3 != 0 {
            props.insert("corner_radius".to_owned(), json!(16));
        }
        props.insert(
            "fill".to_owned(),
            json!(if i % 2 == 0 { "#2563eb" } else { "#10b981" }),
        );
        items.push(Item {
            id: format!("card_{i}"),
            item_type: if i % 3 == 0 {
                ItemType::Ellipse
            } else {
                ItemType::Rect
            },
            props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        });
    }
    for i in 0..4 {
        let mut props = IndexMap::new();
        props.insert("x".to_owned(), json!("50%"));
        props.insert("y".to_owned(), json!(format!("{}%", 20 + i * 20)));
        props.insert("text".to_owned(), json!(format!("SCENE TITLE {i}")));
        props.insert("size".to_owned(), json!(56));
        props.insert("fill".to_owned(), json!("#ffffff"));
        items.push(Item {
            id: format!("title_{i}"),
            item_type: ItemType::Text,
            props,
            z: None,
            pivot: None,
            anims: Vec::new(),
            children: Vec::new(),
        });
    }
    SceneTree::from_items(&items).unwrap_or_default()
}

#[test]
fn spike_three_reference_frames_and_determinism() -> Result<(), Box<dyn std::error::Error>> {
    let reg = ItemRegistry::v1();
    let theme = IndexMap::new();

    // Reference Frame 1: 1080x1920 with 20 items.
    let tree_20 = make_20_item_scene();
    let list_20 = build_display_list(&tree_20, &reg, 1080, 1920, Rgba8::BLACK, &theme)?;
    let t0 = Instant::now();
    let fb_20_a = SoftwareRenderer.render(&list_20)?;
    let elapsed_20 = t0.elapsed();
    let fb_20_b = SoftwareRenderer.render(&list_20)?;
    assert_eq!(fb_20_a, fb_20_b, "20-item frame must be byte-identical");

    // Reference Frame 2: Text-heavy frame with highlight & auto-fit.
    let mut t_props = IndexMap::new();
    t_props.insert("text".to_owned(), json!("AGENT-FIRST MOTION ENGINE"));
    t_props.insert("width".to_owned(), json!("80%"));
    t_props.insert("height".to_owned(), json!(300));
    t_props.insert("auto_fit".to_owned(), json!(true));
    t_props.insert("highlight_start".to_owned(), json!(0));
    t_props.insert("highlight_end".to_owned(), json!(11));
    let tree_text = SceneTree::from_items(&[Item {
        id: "headline".to_owned(),
        item_type: ItemType::Text,
        props: t_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    }])?;
    let list_text = build_display_list(&tree_text, &reg, 1080, 1920, Rgba8::BLACK, &theme)?;
    let t1 = Instant::now();
    let fb_text = SoftwareRenderer.render(&list_text)?;
    let elapsed_text = t1.elapsed();
    assert_eq!(fb_text.width, 1080);

    // Reference Frame 3: Offscreen blur + shadow + glow (540x960 for fast debug/release test).
    let mut b_props = IndexMap::new();
    b_props.insert("width".to_owned(), json!(240));
    b_props.insert("height".to_owned(), json!(240));
    b_props.insert("fill".to_owned(), json!("#ffffff"));
    b_props.insert("shadow_blur".to_owned(), json!(6.0));
    b_props.insert("shadow_x".to_owned(), json!(8.0));
    b_props.insert("shadow_y".to_owned(), json!(8.0));
    b_props.insert("glow_blur".to_owned(), json!(6.0));
    b_props.insert("glow_color".to_owned(), json!("#38bdf8"));
    let tree_blur = SceneTree::from_items(&[Item {
        id: "blur_card".to_owned(),
        item_type: ItemType::Rect,
        props: b_props,
        z: None,
        pivot: None,
        anims: Vec::new(),
        children: Vec::new(),
    }])?;
    let list_blur = build_display_list(&tree_blur, &reg, 540, 960, Rgba8::BLACK, &theme)?;
    let t2 = Instant::now();
    let fb_blur = SoftwareRenderer.render(&list_blur)?;
    let elapsed_blur = t2.elapsed();
    assert_eq!(fb_blur.width, 540);

    eprintln!(
        "SPIKE_TIMINGS: frame_20_items_1080x1920={:.2}ms, frame_text_1080x1920={:.2}ms, frame_blur_540x960={:.2}ms",
        elapsed_20.as_secs_f64() * 1000.0,
        elapsed_text.as_secs_f64() * 1000.0,
        elapsed_blur.as_secs_f64() * 1000.0
    );
    Ok(())
}
