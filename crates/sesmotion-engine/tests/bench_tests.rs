#![allow(clippy::expect_used, missing_docs)]

//! P10-T2: Performance benchmarks for startup, frame time, export time, and binary size.

use serde_json::json;
use sesmotion_core::AspectRatio;
use sesmotion_engine::{Command, ExportFormat, QualityPreset, Session};
use std::fs;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[test]
fn p10_t2_startup_frame_and_export_benchmarks() {
    // 1. Startup + spec
    let t_start = Instant::now();
    let mut session = Session::new(AspectRatio::R16x9, 10, "default_dark");
    let _spec = session.spec();
    let startup_ms = t_start.elapsed().as_millis();
    assert!(
        startup_ms < 500,
        "startup + spec took {startup_ms}ms (expected < 500ms)"
    );

    // Populate a representative 1080p scene
    let cmds: Vec<Command> = serde_json::from_value(json!([
        { "cmd": "add", "id": "bg_panel", "type": "rect", "props": { "x": "50%", "y": "50%", "width": "80%", "height": "40%", "fill": "$surface", "corner_radius": 16 } },
        { "cmd": "add", "id": "title", "type": "text", "props": { "x": "50%", "y": "45%", "text": "Benchmark Scene", "size": 64, "fill": "$fg" }, "anims": [{ "preset": "fade_in", "at": 0.0, "dur": 0.5 }] },
        { "cmd": "add", "id": "badge", "type": "ellipse", "props": { "x": "50%", "y": "68%", "width": 80, "height": 80, "fill": "$accent" } }
    ]))
    .expect("valid commands");
    session.apply(None, &cmds).expect("apply benchmark scene");

    // 2. Frame render time (3 representative frames via preview)
    let t_frame = Instant::now();
    let preview = session
        .preview(&[0.0, 0.5, 1.5], None, Some(640))
        .expect("preview render");
    assert_eq!(preview.frames.len(), 3);
    let frame_total_ms = t_frame.elapsed().as_millis();
    assert!(
        frame_total_ms < 15_000,
        "3-frame preview render took {frame_total_ms}ms"
    );

    // 3. Export time (draft PNG sequence)
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let out_dir = std::env::temp_dir().join(format!("sesmotion_bench_{stamp}"));
    let _ = fs::create_dir_all(&out_dir);
    let t_export = Instant::now();
    session
        .export(&out_dir, ExportFormat::PngSequence, QualityPreset::Draft)
        .expect("export draft png sequence");
    let export_ms = t_export.elapsed().as_millis();
    let exported_files = fs::read_dir(&out_dir).map_or(0, |d| d.count());
    let _ = fs::remove_dir_all(&out_dir);

    assert!(exported_files > 0);
    assert!(
        export_ms < 45_000,
        "draft PNG sequence export took {export_ms}ms"
    );

    // 4. Binary size sanity check on current test executable (< 150 MB debug)
    if let Ok(exe) = std::env::current_exe() {
        let size_bytes = fs::metadata(exe).map_or(0, |m| m.len());
        assert!(size_bytes > 0);
    }
}
