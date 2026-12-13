//! Tests for FFmpeg doctor check and H.264 pipe encoding (P4-T2).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene};
use sesmotion_encode::{check_ffmpeg, export_project, EncodeError, FfmpegPipeSink};
use sesmotion_render::SoftwareRenderer;

#[test]
fn doctor_and_ffmpeg_mp4_export() -> Result<(), EncodeError> {
    let report = check_ffmpeg();
    if !report.ffmpeg_found {
        assert!(report.guidance.is_some());
        return Ok(());
    }
    assert!(report.version_line.is_some());

    let mut props = IndexMap::new();
    props.insert("width".to_owned(), json!(32));
    props.insert("height".to_owned(), json!(32));
    props.insert("fill".to_owned(), json!("#22c55e"));

    let project = Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 64,
            height: 64,
            fps: 10,
            background: Some("#111111".to_owned()),
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        tools: Default::default(),
        paths: Default::default(),
        feel: None,

        pack: None,
        scenes: vec![Scene {
            id: "s1".to_owned(),
            duration: 0.5,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "sq".to_owned(),
                item_type: ItemType::Rect,
                props,
                z: None,
                pivot: None,
                anims: Vec::new(),
                children: Vec::new(),
            }],
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
    };

    let out_path = std::env::temp_dir().join("sesmotion_p4_t2_test.mp4");
    let mut sink = FfmpegPipeSink::spawn(&out_path, 64, 64, 10, 23, "ultrafast")?;
    let stats = export_project(
        &project,
        &ItemRegistry::v1(),
        &SoftwareRenderer,
        &IndexMap::new(),
        &mut sink,
        1.0,
        None,
    )?;
    assert_eq!(stats.total_frames, 5);
    assert!(out_path.exists());
    assert!(std::fs::metadata(&out_path).map_or(0, |m| m.len()) > 0);
    let _ = std::fs::remove_file(&out_path);
    Ok(())
}
