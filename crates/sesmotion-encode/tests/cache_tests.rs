//! Tests for scene-level content-hash frame cache (P4-T4).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_core::{AspectRatio, Canvas, Item, ItemRegistry, ItemType, Project, Scene};
use sesmotion_encode::{export_project_cached, EncodeError, FrameCache, FrameSink};
use sesmotion_render::{FrameBuffer, SoftwareRenderer};

struct CountingSink(u64);

impl FrameSink for CountingSink {
    fn write_frame(&mut self, _frame: &FrameBuffer) -> Result<(), EncodeError> {
        self.0 += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), EncodeError> {
        Ok(())
    }
}

fn two_scene_project(scene2_color: &str) -> Project {
    let mut p1 = IndexMap::new();
    p1.insert("width".to_owned(), json!(16));
    p1.insert("fill".to_owned(), json!("#ff0000"));

    let mut p2 = IndexMap::new();
    p2.insert("width".to_owned(), json!(16));
    p2.insert("fill".to_owned(), json!(scene2_color));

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
        scenes: vec![
            Scene {
                id: "s1".to_owned(),
                duration: 0.4,
                transition: None,
                camera: None,
                items: vec![Item {
                    id: "a".to_owned(),
                    item_type: ItemType::Rect,
                    props: p1,
                    z: None,
                    pivot: None,
                    anims: Vec::new(),
                    children: Vec::new(),
                }],
            },
            Scene {
                id: "s2".to_owned(),
                duration: 0.4,
                transition: None,
                camera: None,
                items: vec![Item {
                    id: "b".to_owned(),
                    item_type: ItemType::Rect,
                    props: p2,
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
fn editing_one_scene_rerenders_only_that_scene() -> Result<(), EncodeError> {
    let reg = ItemRegistry::v1();
    let theme = IndexMap::new();
    let mut cache = FrameCache::new();

    let proj1 = two_scene_project("#00ff00");
    let mut sink1 = CountingSink(0);
    let stats1 = export_project_cached(
        &proj1,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut sink1,
        &mut cache,
        1.0,
        None,
    )?;
    assert_eq!(stats1.total_frames, 8);
    assert_eq!(stats1.rendered_frames, 8);
    assert_eq!(stats1.cache_hits, 0);

    // Edit only scene 2: scene 1's 4 frames must hit cache, scene 2's 4 frames re-render.
    let proj2 = two_scene_project("#0000ff");
    let mut sink2 = CountingSink(0);
    let stats2 = export_project_cached(
        &proj2,
        &reg,
        &SoftwareRenderer,
        &theme,
        &mut sink2,
        &mut cache,
        1.0,
        None,
    )?;
    assert_eq!(stats2.total_frames, 8);
    assert_eq!(stats2.cache_hits, 4);
    assert_eq!(stats2.rendered_frames, 4);
    assert_eq!(stats1.frame_hashes[0..4], stats2.frame_hashes[0..4]);
    assert_ne!(stats1.frame_hashes[4..8], stats2.frame_hashes[4..8]);
    Ok(())
}
