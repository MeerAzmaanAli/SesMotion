//! Phase 16 integration tests: video items, alpha/luma mattes, UI motion kit, and seamless loops.
#![allow(clippy::expect_used)]

use serde_json::json;
use sesmotion_core::AspectRatio;
use sesmotion_engine::{macros::MacroStore, Command, Session};
use sesmotion_render::{
    apply_matte, check_seamless_loop, compute_video_source_time, FrameBuffer, MatteMode,
};

#[test]
fn p16_video_matte_ui_kit_and_seamless_loop() {
    // P16-T1: Video source time calculation & video item creation
    assert!((compute_video_source_time(2.0, 1.0, 10.0, 1.5) - 4.0).abs() < 1e-6);
    assert!((compute_video_source_time(20.0, 1.0, 10.0, 1.5) - 10.0).abs() < 1e-6);

    let mut session = Session::new(AspectRatio::R16x9, 30, "default");
    let cmds: Vec<Command> = serde_json::from_value(json!([
        {
            "cmd": "add",
            "id": "clip1",
            "type": "video",
            "props": { "src": "missing.mp4", "trim_start": 1.0, "trim_end": 5.0, "speed": 1.0, "mute": true }
        }
    ]))
    .expect("parse video command");
    session.apply(None, &cmds).expect("add video item");
    assert!(session.project().scenes[0]
        .items
        .iter()
        .any(|i| i.id == "clip1"));

    // P16-T2: Alpha and luma mattes
    let layer = FrameBuffer {
        width: 4,
        height: 4,
        rgba: vec![200; 4 * 4 * 4],
    };
    let mut matte = FrameBuffer {
        width: 4,
        height: 4,
        rgba: vec![255; 4 * 4 * 4],
    };
    // Half-transparent / half-luma pixel at (0,0)
    matte.rgba[0] = 128;
    matte.rgba[1] = 128;
    matte.rgba[2] = 128;
    matte.rgba[3] = 128;

    let mut alpha_layer = layer.clone();
    apply_matte(&mut alpha_layer, &matte, MatteMode::Alpha);
    assert!(alpha_layer.rgba[3] < 120);

    let mut luma_layer = layer.clone();
    apply_matte(&mut luma_layer, &matte, MatteMode::Luma);
    assert!(luma_layer.rgba[3] < 80);

    // P16-T3: UI motion kit macros in 16:9 and 9:16
    let registry = MacroStore::with_builtin_components();
    for ratio in [AspectRatio::R16x9, AspectRatio::R9x16] {
        let mut ui_session = Session::new(ratio, 30, "default");
        let mut ui_cmds: Vec<Command> = Vec::new();
        for (name, prefix) in [
            ("button_press", "b1"),
            ("toggle", "t1"),
            ("loading_spinner", "s1"),
            ("screen_transition", "sc1"),
            ("list_stagger", "l1"),
        ] {
            let mut args = serde_json::Map::new();
            args.insert("id_prefix".to_owned(), json!(prefix));
            let expanded = registry
                .expand(name, &args)
                .expect("expand UI motion kit macro");
            ui_cmds.extend(expanded);
        }
        ui_session
            .apply(None, &ui_cmds)
            .expect("apply UI motion kit macros");
        assert!(ui_session.project().scenes[0]
            .items
            .iter()
            .any(|i| i.id == "b1_group"));
        assert!(ui_session.project().scenes[0]
            .items
            .iter()
            .any(|i| i.id == "l1_row3"));
    }

    // P16-T4: Seamless loop check
    let f1 = FrameBuffer {
        width: 4,
        height: 4,
        rgba: vec![100; 4 * 4 * 4],
    };
    let f2 = FrameBuffer {
        width: 4,
        height: 4,
        rgba: vec![102; 4 * 4 * 4],
    };
    assert!(check_seamless_loop(&f1, &f2, 3).is_ok());
    assert!(check_seamless_loop(&f1, &f2, 1).is_err());
}
