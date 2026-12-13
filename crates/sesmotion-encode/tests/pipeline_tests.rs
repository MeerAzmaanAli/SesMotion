//! Tests for parallel frame loop with ordered delivery and deterministic hashes (P4-T1).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{
    Animation, AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene, TimingOffset,
};
use sesmotion_encode::{export_project, EncodeError, ExportProgress, FrameSink};
use sesmotion_render::{FrameBuffer, SoftwareRenderer};

struct RecordingSink {
    frames: Vec<FrameBuffer>,
    finished: bool,
}

impl FrameSink for RecordingSink {
    fn write_frame(&mut self, frame: &FrameBuffer) -> Result<(), EncodeError> {
        self.frames.push(frame.clone());
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        self.finished = true;
        Ok(())
    }
}

fn sample_project() -> Project {
    let mut props = IndexMap::new();
    props.insert("width".to_owned(), json!(20));
    props.insert("height".to_owned(), json!(20));
    props.insert("fill".to_owned(), json!("#38bdf8"));
    Project {
        version: 1,
        canvas: Canvas {
            ratio: AspectRatio::R1x1,
            width: 64,
            height: 64,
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
            duration: 1.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "box_a".to_owned(),
                item_type: ItemType::Rect,
                props,
                z: None,
                pivot: None,
                anims: vec![Animation {
                    preset: Some("fade_in".to_owned()),
                    track: None,
                    at: Some(TimingOffset::Seconds(0.0)),
                    dur: Some(1.0),
                    ease: Some("linear".to_owned()),
                    stagger: None,
                    follow_path: None,
                    motion: None,
                }],
                children: Vec::new(),
            }],
        }],
        audio_tracks: Vec::new(),
        markers: Vec::new(),
    }
}

#[test]
fn parallel_export_delivers_ordered_frames_and_identical_hashes() -> Result<(), EncodeError> {
    let project = sample_project();
    let reg = ItemRegistry::v1();
    let theme = IndexMap::new();

    let mut sink1 = RecordingSink {
        frames: Vec::new(),
        finished: false,
    };
    let mut progress_events = Vec::new();
    let mut cb = |p: ExportProgress| progress_events.push(p);
    let stats1 = export_project(
        &project,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut sink1,
        1.0,
        Some(&mut cb),
    )?;
    assert!(sink1.finished);
    assert_eq!(stats1.total_frames, 10);
    assert_eq!(sink1.frames.len(), 10);
    assert_eq!(progress_events.len(), 10);
    assert_eq!(progress_events[0].frame, 1);
    assert_eq!(progress_events[9].frame, 10);

    let mut sink2 = RecordingSink {
        frames: Vec::new(),
        finished: false,
    };
    let stats2 = export_project(
        &project,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut sink2,
        1.0,
        None,
    )?;
    assert_eq!(stats1.frame_hashes, stats2.frame_hashes);
    assert_ne!(stats1.frame_hashes[0], stats1.frame_hashes[9]);
    Ok(())
}
