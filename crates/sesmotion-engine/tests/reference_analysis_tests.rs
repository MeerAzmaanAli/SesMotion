//! Tests for P27-T0..T2 reference video shot detection, contact sheets, and motion fitting.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_engine::{
    analysis_to_recipe_candidate, build_compact_storyboard, compare_motion,
    dense_contact_sheet_frames, detect_beat_markers, detect_shot_cuts, extract_dominant_palette,
    fit_track_to_motion, FittedMotion, OcrSpan, ShotSegment, TrackSample,
};

#[test]
fn p27_t1_shot_detection_and_dense_contact_sheets() {
    // 12 frames total (11 diffs), cut at frame 5 (diff[4]=0.8) and frame 9 (diff[8]=0.9)
    let mut diffs = vec![0.05_f32; 11];
    diffs[4] = 0.8;
    diffs[8] = 0.9;

    let shots = detect_shot_cuts(&diffs, 0.5, 3);
    assert_eq!(shots.len(), 3);
    assert_eq!(shots[0].start_frame, 0);
    assert_eq!(shots[0].end_frame, 5);
    assert_eq!(shots[1].start_frame, 5);
    assert_eq!(shots[1].end_frame, 9);
    assert_eq!(shots[2].start_frame, 9);
    assert_eq!(shots[2].end_frame, 12);

    let thumbs = dense_contact_sheet_frames(shots[0], 3);
    assert_eq!(thumbs, vec![0, 2, 4]);
}

#[test]
fn p27_t2_element_tracking_and_motion_fitting() {
    let pop_track = vec![
        TrackSample {
            time_s: 0.0,
            x: 540.0,
            y: 960.0,
            scale: 0.0,
            opacity: 0.0,
        },
        TrackSample {
            time_s: 0.2,
            x: 540.0,
            y: 960.0,
            scale: 1.08,
            opacity: 1.0,
        },
        TrackSample {
            time_s: 0.3,
            x: 540.0,
            y: 960.0,
            scale: 1.0,
            opacity: 1.0,
        },
    ];
    let fitted_pop = fit_track_to_motion(&pop_track);
    assert_eq!(fitted_pop.motion_name, "pop");
    assert!(fitted_pop.confidence > 0.85);

    let slide_track = vec![
        TrackSample {
            time_s: 0.0,
            x: 100.0,
            y: 500.0,
            scale: 1.0,
            opacity: 1.0,
        },
        TrackSample {
            time_s: 0.4,
            x: 540.0,
            y: 500.0,
            scale: 1.0,
            opacity: 1.0,
        },
    ];
    let fitted_slide = fit_track_to_motion(&slide_track);
    assert_eq!(fitted_slide.motion_name, "slide");
    assert!(fitted_slide.confidence > 0.80);
}

#[test]
fn p27_t3_t4_t5_t6_ocr_palette_beats_storyboard_compare_and_recipe() {
    let mut rgba = [224, 96, 64, 255].repeat(8);
    rgba.extend([32, 32, 32, 255].repeat(4));
    let palette = extract_dominant_palette(&rgba, 2);
    assert_eq!(palette.len(), 2);

    let beats = detect_beat_markers(&[0.1, 0.9, 0.2, 0.85], 0.5, 30);
    assert_eq!(beats.len(), 2);

    let shots = vec![ShotSegment {
        shot_index: 0,
        start_frame: 0,
        end_frame: 45,
    }];
    let ocr = vec![OcrSpan {
        text: "HOOK".to_owned(),
        start_s: 0.0,
        end_s: 1.5,
    }];
    let motions = vec![FittedMotion {
        motion_name: "pop".to_owned(),
        confidence: 0.9,
        dur_s: 0.3,
    }];
    let sb = build_compact_storyboard(&shots, 30, &ocr, &motions, palette, beats);
    assert_eq!(sb.shots.len(), 1);
    assert_eq!(sb.shots[0].text, vec!["HOOK"]);

    let cmp_same = compare_motion(&motions, &motions);
    assert!((cmp_same.score - 0.0).abs() < 1e-6);

    let other = vec![FittedMotion {
        motion_name: "slide".to_owned(),
        confidence: 0.8,
        dur_s: 0.6,
    }];
    let cmp_diff = compare_motion(&motions, &other);
    assert!(cmp_diff.score > 0.5);

    let recipe = analysis_to_recipe_candidate(&sb, "ref_hook");
    assert_eq!(recipe.id, "recipe:ref_hook");
    assert_eq!(recipe.slots[0].default_motion, "pop");
}
