//! Tests for all ten v1 presets at start, middle, and end frames (P3-T5).

use indexmap::IndexMap;
use serde_json::json;
use sesmotion_anim::{evaluate, AnimError, PRESET_NAMES};
use sesmotion_core::{Animation, Item, ItemRegistry, ItemType, Scene, TimingOffset};

#[test]
fn all_ten_presets_evaluate_at_start_middle_and_end() -> Result<(), AnimError> {
    let reg = ItemRegistry::v1();
    assert_eq!(PRESET_NAMES.len(), 10);

    for preset in PRESET_NAMES {
        let mut props = IndexMap::new();
        if preset == "draw_on" {
            props.insert("x2".to_owned(), json!(200));
        }
        let item_type = if preset == "draw_on" {
            ItemType::Line
        } else {
            ItemType::Rect
        };
        let scene = Scene {
            id: "s1".to_owned(),
            duration: 2.0,
            transition: None,
            camera: None,
            items: vec![Item {
                id: "target".to_owned(),
                item_type,
                props,
                z: None,
                pivot: None,
                anims: vec![Animation {
                    preset: Some(preset.to_owned()),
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
        };

        let start = evaluate(&scene, 30, &reg, 0, 0.0)?;
        let mid = evaluate(&scene, 30, &reg, 15, 0.0)?;
        let end = evaluate(&scene, 30, &reg, 30, 0.0)?;

        // End state at t=1.0 must settle cleanly (and differ from start or mid for bounce).
        let s_props = start.props_by_id.get("target");
        let m_props = mid.props_by_id.get("target");
        let e_props = end.props_by_id.get("target");
        assert!(s_props.is_some() && m_props.is_some() && e_props.is_some());
        if preset == "bounce" {
            assert_ne!(m_props, e_props, "bounce mid should differ from end");
        } else {
            assert_ne!(s_props, e_props, "{preset} start should differ from end");
        }
    }

    Ok(())
}
