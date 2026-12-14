#![allow(clippy::expect_used, missing_docs)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene};
use sesmotion_encode::{
    check_ffmpeg, export_project, watermark::stamp_bottom_right_watermark, EncodeError,
    FfmpegPipeSink,
};
use sesmotion_render::SoftwareRenderer;
use std::process::Command;

#[test]
fn watermark_stamps_bottom_right_and_leaves_top_left_untouched() {
    let w = 320u32;
    let h = 180u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    stamp_bottom_right_watermark(w, h, &mut rgba);

    // Top-left must remain transparent black.
    assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);

    // Bottom-right region must have stamped watermark pixels.
    let mut non_zero = 0usize;
    for y in (h - 32)..h {
        for x in (w - 100)..w {
            let off = ((y * w + x) * 4) as usize;
            if rgba[off + 3] > 0 {
                non_zero += 1;
            }
        }
    }
    assert!(
        non_zero > 50,
        "expected watermark pixels in bottom-right corner"
    );
}

#[test]
fn mp4_export_embeds_sesmotion_metadata() -> Result<(), EncodeError> {
    if !check_ffmpeg().ffmpeg_found {
        return Ok(());
    }
    let dir = std::env::temp_dir().join("sesmotion_watermark_meta_test");
    std::fs::create_dir_all(&dir).map_err(|e| EncodeError::Io(e.to_string()))?;
    let out = dir.join("out.mp4");

    let mut props = IndexMap::new();
    props.insert("width".to_owned(), json!(64));
    props.insert("height".to_owned(), json!(64));
    props.insert("fill".to_owned(), json!("#38bdf8"));

    let project = Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 320,
            height: 240,
            fps: 10,
            background: Some("#0f172a".to_owned()),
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
                id: "box".to_owned(),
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

    let registry = ItemRegistry::v1();
    let mut sink = FfmpegPipeSink::spawn(&out, 320, 240, 10, 23, "veryfast")?;
    export_project(
        &project,
        &registry,
        &SoftwareRenderer,
        &IndexMap::new(),
        &mut sink,
        1.0,
        None,
    )?;

    if let Ok(probe) = Command::new("ffprobe")
        .args(["-v", "quiet", "-print_format", "json", "-show_format"])
        .arg(&out)
        .output()
    {
        if probe.status.success() {
            let stdout = String::from_utf8_lossy(&probe.stdout);
            assert!(
                stdout.contains("SesMotion"),
                "expected SesMotion metadata in ffprobe output, got: {stdout}"
            );
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
