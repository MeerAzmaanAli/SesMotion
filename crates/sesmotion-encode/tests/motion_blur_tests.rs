#![allow(clippy::expect_used, missing_docs)]

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::apply_preset;
use sesmotion_core::{
    AspectRatio, Canvas, Item, ItemRegistry, ItemType, MotionBlurConfig, Project, Scene,
    SCHEMA_VERSION_V1,
};
use sesmotion_encode::render_project_frame;
use sesmotion_render::{Rgba8, SoftwareRenderer};
use std::time::Instant;

#[test]
fn p14_motion_blur_streak_and_animation_principles() {
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!(100));
    props.insert("y".to_owned(), json!(135));
    props.insert("width".to_owned(), json!(60));
    props.insert("height".to_owned(), json!(60));
    props.insert("fill".to_owned(), json!("#38BDF8"));

    let anims = vec![sesmotion_core::Animation {
        preset: None,
        track: Some(sesmotion_core::KeyframeTrack {
            prop: "x".to_owned(),
            keyframes: vec![
                sesmotion_core::Keyframe {
                    t: 0.0,
                    value: json!(60),
                    ease: Some("linear".to_owned()),
                },
                sesmotion_core::Keyframe {
                    t: 0.5,
                    value: json!(420),
                    ease: None,
                },
            ],
        }),
        at: None,
        dur: Some(0.5),
        ease: None,
        stagger: None,
        follow_path: None,
        motion: None,
    }];

    let mut project = Project {
        version: SCHEMA_VERSION_V1,
        canvas: Canvas {
            ratio: AspectRatio::R16x9,
            width: 480,
            height: 270,
            fps: 10,
            background: Some("#0F172A".to_owned()),
            motion_blur: None, // off by default
        },
        theme: "default_dark".to_owned(),
        scenes: vec![Scene {
            id: "main".to_owned(),
            duration: 1.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "slider".to_owned(),
                item_type: ItemType::Rect,
                props,
                z: None,
                pivot: None,
                anims,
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

    let registry = ItemRegistry::v1();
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

    let t0 = Instant::now();
    let fb_no_blur = render_project_frame(&project, &registry, &SoftwareRenderer, &theme, 2, 1.0)
        .expect("render without blur");
    let no_blur_ns = t0.elapsed().as_nanos().max(1);

    project.canvas.motion_blur = Some(MotionBlurConfig {
        enabled: true,
        shutter_angle: 180.0,
        samples: 4,
    });
    let t1 = Instant::now();
    let fb_blur = render_project_frame(&project, &registry, &SoftwareRenderer, &theme, 2, 1.0)
        .expect("render with blur");
    let blur_ns = t1.elapsed().as_nanos();

    assert_ne!(
        fb_no_blur.rgba, fb_blur.rgba,
        "motion blur must produce streak"
    );
    assert!(
        blur_ns < 250_000_000,
        "4-sample motion blur took too long: {blur_ns}ns vs {no_blur_ns}ns"
    );

    // Verify anticipation, overshoot, and squash_stretch presets
    for preset in ["anticipation", "overshoot", "squash_stretch"] {
        let mut resolved = registry
            .resolve_props(ItemType::Rect, &IndexMap::new())
            .expect("props");
        let mut raw = IndexMap::new();
        apply_preset(preset, 0.5, &mut resolved, &mut raw).expect("apply preset");
    }
}
