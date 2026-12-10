//! Round-trip and JSON Schema snapshot tests for scene schema v1.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use sesmotion_core::{scene_schema_v1, Project, SCHEMA_VERSION_V1};
use std::path::Path;

#[test]
fn section_4_3_example_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let input = r##"{
      "version": 1,
      "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 },
      "theme": "default_dark",
      "scenes": [{
        "id": "intro",
        "duration": 3.0,
        "items": [{
          "id": "title",
          "type": "text",
          "props": {
            "text": "Why agents need tools",
            "x": "50%",
            "y": "40%",
            "anchor": "center",
            "size": 72,
            "weight": 700
          },
          "anims": [{
            "preset": "slide_up",
            "at": 0.2,
            "dur": 0.6,
            "ease": "out_cubic"
          }]
        }]
      }]
    }"##;

    let project: Project = serde_json::from_str(input)?;
    assert_eq!(project.version, SCHEMA_VERSION_V1);
    assert_eq!(project.scenes.len(), 1);
    assert_eq!(project.scenes[0].items[0].id, "title");

    let serialized = serde_json::to_string_pretty(&project)?;
    let roundtripped: Project = serde_json::from_str(&serialized)?;
    assert_eq!(project, roundtripped);
    Ok(())
}

#[test]
fn reserved_hooks_and_groups_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let input = r##"{
      "version": 1,
      "canvas": { "ratio": "16:9", "width": 1920, "height": 1080, "fps": 60, "background": "$bg" },
      "theme": "default_dark",
      "audio_tracks": [{ "id": "bgm" }],
      "markers": [{ "name": "beat_1", "at": 0.5 }],
      "scenes": [{
        "id": "main",
        "duration": 5.0,
        "transition": { "kind": "fade", "dur": 0.4 },
        "camera": { "zoom": 1.1 },
        "items": [{
          "id": "card_group",
          "type": "group",
          "z": 10.0,
          "pivot": "center",
          "children": [{
            "id": "bg_rect",
            "type": "rect",
            "props": { "width": "80%", "height": 200, "fill": "#112233" },
            "anims": [{
              "track": {
                "prop": "opacity",
                "keyframes": [
                  { "t": 0.0, "value": 0.0 },
                  { "t": 0.5, "value": 1.0, "ease": "out_cubic" }
                ]
              },
              "at": "with_previous"
            }]
          }]
        }]
      }]
    }"##;

    let project: Project = serde_json::from_str(input)?;
    let serialized = serde_json::to_string_pretty(&project)?;
    let roundtripped: Project = serde_json::from_str(&serialized)?;
    assert_eq!(project, roundtripped);
    Ok(())
}

#[test]
fn json_schema_v1_snapshot_matches() -> Result<(), Box<dyn std::error::Error>> {
    let schema = scene_schema_v1();
    let generated = format!("{}\n", serde_json::to_string_pretty(&schema)?);
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("schemas")
        .join("scene.v1.schema.json");

    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        if let Some(parent) = schema_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&schema_path, &generated)?;
    }

    let committed = std::fs::read_to_string(&schema_path)?;
    assert_eq!(
        committed.replace("\r\n", "\n"),
        generated.replace("\r\n", "\n"),
        "schemas/scene.v1.schema.json is out of date; run with UPDATE_SCHEMA=1"
    );
    Ok(())
}
