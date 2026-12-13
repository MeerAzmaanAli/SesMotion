#![allow(clippy::expect_used, missing_docs)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{
    AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene, SCHEMA_VERSION_V1,
};
use sesmotion_encode::render_project_frame;
use sesmotion_render::{Rgba8, SoftwareRenderer};

#[test]
fn unit_px_positions_stay_centered_at_downscaled_preview_resolution() {
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!(1300));
    props.insert("y".to_owned(), json!(620));
    props.insert("width".to_owned(), json!(280));
    props.insert("height".to_owned(), json!(280));
    props.insert("fill".to_owned(), json!("#38BDF8"));

    let project = Project {
        version: SCHEMA_VERSION_V1,
        canvas: Canvas {
            ratio: AspectRatio::R16x9,
            width: 1920,
            height: 1080,
            fps: 30,
            background: Some("#0F172A".to_owned()),
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        scenes: vec![Scene {
            id: "intro".to_owned(),
            duration: 1.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "front_dot".to_owned(),
                item_type: ItemType::Ellipse,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
                children: Vec::new(),
            }],
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
        tools: IndexMap::new(),
        paths: IndexMap::new(),
        feel: None,

        pack: None,
    };

    let mut theme = IndexMap::new();
    theme.insert(
        "$bg".to_owned(),
        Rgba8 {
            r: 15,
            g: 23,
            b: 42,
            a: 255,
        },
    );

    // Render at 0.25 scale (480x270): pixel (1300, 620) in 1920x1080 maps to (325, 155) in 480x270.
    let fb = render_project_frame(
        &project,
        &ItemRegistry::v1(),
        &SoftwareRenderer,
        &theme,
        0,
        0.25,
    )
    .expect("render scaled preview frame");
    assert_eq!(fb.width, 480);
    assert_eq!(fb.height, 270);

    let px_idx = ((155 * 480 + 325) * 4) as usize;
    let r = fb.rgba[px_idx];
    let g = fb.rgba[px_idx + 1];
    let b = fb.rgba[px_idx + 2];
    assert!(
        b > 180 && g > 140 && r < 100,
        "expected #38BDF8 dot at (325, 155) in 480x270 preview, got rgba({r},{g},{b})"
    );
}
