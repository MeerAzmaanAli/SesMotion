#![allow(clippy::expect_used, missing_docs)]

use sesmotion_anim::{
    build_caption_items, evaluate_with_markers, parse_srt_word_timings, parse_word_timings_json,
    seconds_to_frames, CaptionStyle,
};
use sesmotion_core::{ItemRegistry, PropValue, Scene};

#[test]
fn p11_t2_t3_t4_srt_json_word_timing_markers_and_kinetic_presets() {
    // 1. SRT import
    let srt = "1\n00:00:00,500 --> 00:00:01,500\nHello SesMotion\n\n2\n00:00:02,000 --> 00:00:03,000\nMotion Graphics\n";
    let srt_words = parse_srt_word_timings(srt).expect("parse srt");
    assert_eq!(srt_words.len(), 4);
    assert!((srt_words[0].start - 0.5).abs() < 1e-6);
    assert!((srt_words[1].start - 1.0).abs() < 1e-6);

    // 2. 20-second JSON word timing reel (Definition of Done: every word within 1 frame)
    let mut entries = Vec::new();
    for i in 0..20 {
        let start = (i as f64) + 0.25;
        let end = start + 0.6;
        let stress = i % 5 == 0;
        entries.push(format!(
            r#"{{"word":"word_{i}","start":{start},"end":{end},"stress":{stress}}}"#
        ));
    }
    let json_raw = format!("[{}]", entries.join(","));
    let words = parse_word_timings_json(&json_raw).expect("parse word timings json");
    assert_eq!(words.len(), 20);

    let (items, markers) = build_caption_items(&words, "cap", &CaptionStyle::default());
    assert_eq!(items.len(), 20);
    assert_eq!(markers.len(), 20);

    let scene = Scene {
        id: "reel".to_owned(),
        duration: 20.5,
        transition: None,
        camera: None,
        items,
    };
    let registry = ItemRegistry::v1();
    let fps = 30u32;

    for (i, w) in words.iter().enumerate() {
        let mid_s = (w.start + w.end) * 0.5;
        let frame = seconds_to_frames(mid_s, fps).expect("frame");
        let eval = evaluate_with_markers(&scene, fps, &registry, frame, 0.0, &markers, 0.0)
            .expect("evaluate frame");

        let item_id = format!("cap_{i}");
        let props = eval.props_by_id.get(&item_id).expect("caption props");
        let opacity = match props.get("opacity") {
            Some(PropValue::Number(v)) => *v,
            _ => -1.0,
        };
        assert!(
            opacity > 0.5,
            "word {i} at {mid_s}s (frame {frame}) should be visible, got opacity={opacity}"
        );
        if w.stress {
            let scale = match props.get("scale") {
                Some(PropValue::Number(v)) => *v,
                _ => 1.0,
            };
            assert!(
                scale > 1.05,
                "stressed word {i} should scale up via scale_on_stress, got {scale}"
            );
        }
    }
}
