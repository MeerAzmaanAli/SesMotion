//! Tests for PNG sequence and animated GIF export sinks (P4-T3).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene};
use sesmotion_encode::{export_project, EncodeError, GifSink, PngSequenceSink};
use sesmotion_render::SoftwareRenderer;

fn tiny_project() -> Project {
    let mut props = IndexMap::new();
    props.insert("width".to_owned(), json!(16));
    props.insert("height".to_owned(), json!(16));
    props.insert("fill".to_owned(), json!("#f43f5e"));
    Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 32,
            height: 32,
            fps: 10,
            background: Some("#000000".to_owned()),
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        tools: Default::default(),
        paths: Default::default(),
        feel: None,

        pack: None,
        scenes: vec![Scene {
            id: "s1".to_owned(),
            duration: 0.3,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "dot".to_owned(),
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
    }
}

#[test]
fn exports_png_sequence_and_animated_gif() -> Result<(), EncodeError> {
    let proj = tiny_project();
    let reg = ItemRegistry::v1();
    let theme = IndexMap::new();

    let seq_dir = std::env::temp_dir().join("sesmotion_p4_t3_seq");
    let _ = std::fs::remove_dir_all(&seq_dir);
    let mut png_sink = PngSequenceSink::new(seq_dir.clone());
    let stats = export_project(
        &proj,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut png_sink,
        1.0,
        None,
    )?;
    assert_eq!(stats.total_frames, 3);
    assert!(seq_dir.join("frame_000001.png").exists());
    assert!(seq_dir.join("frame_000003.png").exists());
    let _ = std::fs::remove_dir_all(&seq_dir);

    let gif_path = std::env::temp_dir().join("sesmotion_p4_t3_out.gif");
    let mut gif_sink = GifSink::create(&gif_path, 10, true)?;
    export_project(
        &proj,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut gif_sink,
        1.0,
        None,
    )?;
    let bytes = std::fs::read(&gif_path).map_err(|e| EncodeError::Io(e.to_string()))?;
    assert!(bytes.starts_with(b"GIF89a"));
    let _ = std::fs::remove_file(&gif_path);
    Ok(())
}
