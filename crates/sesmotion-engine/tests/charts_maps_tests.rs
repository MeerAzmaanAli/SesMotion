#![allow(clippy::expect_used, missing_docs)]

use serde_json::{json, Map};
use sesmotion_core::{load_data_source, AspectRatio, ItemRegistry};
use sesmotion_encode::scene_content_hash;
use sesmotion_engine::{Command, Session};
use sesmotion_render::Rgba8;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn p12_csv_chart_reel_cache_invalidation_maps_components_and_validation() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("sesmotion_p12_{stamp}"));
    let _ = fs::create_dir_all(&dir);
    let csv_path = dir.join("sales.csv");
    fs::write(&csv_path, "label,value\nQ1,40\nQ2,80\nQ3,65\n").expect("write csv");

    let table = load_data_source(&csv_path).expect("load csv");
    assert_eq!(table.rows.len(), 3);

    let mut session = Session::new(AspectRatio::R16x9, 30, "default_dark");
    let cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "sales_bar",
            "type": "chart",
            "props": {
                "x": "50%", "y": "50%", "width": "70%", "height": "55%",
                "chart_type": "bar",
                "data_src": csv_path.to_string_lossy(),
                "label_size": 22.0,
                "bar_gap": 16.0
            },
            "anims": [{ "preset": "grow", "at": 0.0, "dur": 0.8, "ease": "out_cubic" }]
        },
        {
            "cmd": "scene_add",
            "id": "map_scene",
            "duration": 2.0
        },
        {
            "cmd": "add",
            "id": "region_map",
            "type": "map",
            "props": {
                "x": "50%", "y": "50%", "width": "60%", "height": "60%",
                "highlight": "North",
                "zoom": 1.2,
                "labels": true,
                "geojson": r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"name":"North"},"geometry":{"type":"Polygon","coordinates":[[[0,1],[1,1],[1,2],[0,2],[0,1]]]}},{"type":"Feature","properties":{"name":"South"},"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1],[0,0]]]}}]}"#
            }
        }
    ]))
    .expect("parse p12 commands");
    session.apply(None, &cmds).expect("apply p12 commands");

    // 1. Content-hash cache invalidation: changing CSV re-hashes scene 0 only, not scene 1
    let theme = indexmap::IndexMap::new();
    let bg = Rgba8 {
        r: 15,
        g: 23,
        b: 42,
        a: 255,
    };
    let h0_before = scene_content_hash(&session.project().scenes[0], 1920, 1080, 30, bg, &theme)
        .expect("hash s0 before");
    let h1_before = scene_content_hash(&session.project().scenes[1], 1920, 1080, 30, bg, &theme)
        .expect("hash s1 before");

    fs::write(&csv_path, "label,value\nQ1,40\nQ2,95\nQ3,65\n").expect("update csv");
    let h0_after = scene_content_hash(&session.project().scenes[0], 1920, 1080, 30, bg, &theme)
        .expect("hash s0 after");
    let h1_after = scene_content_hash(&session.project().scenes[1], 1920, 1080, 30, bg, &theme)
        .expect("hash s1 after");
    assert_ne!(
        h0_before, h0_after,
        "CSV change must invalidate chart scene hash"
    );
    assert_eq!(
        h1_before, h1_after,
        "unrelated map scene hash must stay identical"
    );

    // 2. Render preview cleanly
    let prev = session
        .preview(&[0.5, 3.5], None, Some(320))
        .expect("preview p12");
    assert_eq!(prev.frames.len(), 2);

    // 3. Other chart types + data-driven components (scoreboard, ranking_race, timeline)
    for m in ["scoreboard", "ranking_race", "timeline"] {
        let mut s2 = Session::new(AspectRatio::R16x9, 30, "default_dark");
        s2.run_macro(m, &Map::new()).expect("run data-driven macro");
    }

    // 4. Validation flags unreadable chart labels and overlapping bars
    let mut bad_session = Session::new(AspectRatio::R16x9, 30, "default_dark");
    let bad_cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "bad_chart",
            "type": "chart",
            "props": {
                "x": "50%", "y": "50%", "width": "60%", "height": "50%",
                "chart_type": "bar",
                "label_size": 10.0,
                "bar_gap": -5.0
            }
        }
    ]))
    .expect("bad chart cmds");
    bad_session.apply(None, &bad_cmds).expect("apply bad chart");
    let issues = bad_session.validate();
    assert!(issues.iter().any(|i| i.code == "W_CHART_UNREADABLE_LABEL"));
    assert!(issues.iter().any(|i| i.code == "W_CHART_OVERLAPPING_BARS"));

    let _ = ItemRegistry::v1();
    let _ = fs::remove_dir_all(&dir);
}
