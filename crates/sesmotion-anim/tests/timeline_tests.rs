//! Tests for multi-scene timeline and transitions (`cut`, `fade`, `slide`) (P3-T8).

use indexmap::IndexMap;
use sesmotion_anim::{evaluate_project, total_project_frames, AnimError, TimelineSample};
use sesmotion_core::{
    AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene, Transition, TransitionKind,
};

fn two_scene_project(kind: TransitionKind) -> Project {
    Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R9x16,
            width: 1080,
            height: 1920,
            fps: 30,
            background: None,
            motion_blur: None,
        },
        theme: "default_dark".to_owned(),
        tools: Default::default(),
        paths: Default::default(),
        feel: None,

        pack: None,
        scenes: vec![
            Scene {
                id: "s1".to_owned(),
                duration: 2.0,
                transition: Some(Transition {
                    kind,
                    dur: Some(0.5),
                }),
                camera: None,
                items: vec![Item {
                    id: "a".to_owned(),
                    item_type: ItemType::Rect,
                    props: IndexMap::new(),
                    z: None,
                    pivot: None,
                    anims: Vec::new(),
                    children: Vec::new(),
                }],
            },
            Scene {
                id: "s2".to_owned(),
                duration: 2.0,
                transition: None,
                camera: None,
                items: vec![Item {
                    id: "b".to_owned(),
                    item_type: ItemType::Rect,
                    props: IndexMap::new(),
                    z: None,
                    pivot: None,
                    anims: Vec::new(),
                    children: Vec::new(),
                }],
            },
        ],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
    }
}

#[test]
fn cut_fade_and_slide_transitions_evaluate_at_scene_boundaries() -> Result<(), AnimError> {
    let reg = ItemRegistry::v1();

    let cut_proj = two_scene_project(TransitionKind::Cut);
    assert_eq!(total_project_frames(&cut_proj)?, 120);
    assert!(matches!(
        evaluate_project(&cut_proj, &reg, 59, 0.0)?,
        TimelineSample::Single(s) if s.scene_id == "s1"
    ));
    assert!(matches!(
        evaluate_project(&cut_proj, &reg, 60, 0.0)?,
        TimelineSample::Single(s) if s.scene_id == "s2"
    ));

    let fade_proj = two_scene_project(TransitionKind::Fade);
    // Last 15 frames of s1 (frames 45..60) are in Fade transition.
    assert!(matches!(
        evaluate_project(&fade_proj, &reg, 52, 0.0)?,
        TimelineSample::Transition {
            kind: TransitionKind::Fade,
            ref from,
            ref to,
            progress,
        } if from.scene_id == "s1" && to.scene_id == "s2" && progress > 0.0 && progress < 1.0
    ));

    let slide_proj = two_scene_project(TransitionKind::Slide);
    assert!(matches!(
        evaluate_project(&slide_proj, &reg, 52, 0.0)?,
        TimelineSample::Transition {
            kind: TransitionKind::Slide,
            ..
        }
    ));
    Ok(())
}
