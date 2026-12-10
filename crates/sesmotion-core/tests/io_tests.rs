//! Tests for versioned JSON load/save and migration stub (P1-T6).

use sesmotion_core::{
    load_project_file, load_project_str, save_project_file, save_project_str, StructuredError,
};

#[test]
fn load_save_file_roundtrip() -> Result<(), StructuredError> {
    let input = r#"{
      "version": 1,
      "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 },
      "theme": "default_dark",
      "scenes": [{
        "id": "intro",
        "duration": 3.0,
        "items": [{
          "id": "title",
          "type": "text",
          "props": { "text": "Hello" }
        }]
      }]
    }"#;

    let project = load_project_str(input)?;
    let path = std::env::temp_dir().join("sesmotion_p1_t6_test.json");
    save_project_file(&path, &project)?;
    let reloaded = load_project_file(&path)?;
    let _ = std::fs::remove_file(&path);

    assert_eq!(project, reloaded);
    assert!(save_project_str(&project)?.contains("\"version\": 1"));
    Ok(())
}

#[test]
fn load_rejects_missing_and_unsupported_versions() {
    let missing = r#"{ "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 } }"#;
    let err = load_project_str(missing).err();
    assert_eq!(
        err.as_ref().map(|e| e.code.as_str()),
        Some("E_MISSING_VERSION")
    );

    let future = r#"{ "version": 99, "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 } }"#;
    let err = load_project_str(future).err();
    assert_eq!(
        err.as_ref().map(|e| e.code.as_str()),
        Some("E_UNSUPPORTED_VERSION")
    );
}

#[test]
fn load_validates_scene_tree_uniqueness() {
    let dup = r#"{
      "version": 1,
      "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 },
      "scenes": [{
        "id": "intro",
        "duration": 2.0,
        "items": [
          { "id": "dup", "type": "rect" },
          { "id": "dup", "type": "text" }
        ]
      }]
    }"#;
    let err = load_project_str(dup).err();
    assert_eq!(
        err.as_ref().map(|e| e.code.as_str()),
        Some("E_DUPLICATE_ID")
    );
}
