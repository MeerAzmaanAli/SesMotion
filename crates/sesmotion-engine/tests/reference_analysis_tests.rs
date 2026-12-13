//! Tests for P27-T0..T2 reference video shot detection, contact sheets, and motion fitting.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_engine::{
    dense_contact_sheet_frames, detect_shot_cuts, fit_track_to_motion, TrackSample,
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
