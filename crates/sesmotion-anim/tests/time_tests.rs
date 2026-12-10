//! Tests for seconds-to-frames time model (P3-T1).

use sesmotion_anim::{frames_to_seconds, seconds_to_frames, FrameRange, TimeError};

#[test]
fn seconds_and_frames_roundtrip_without_drift() -> Result<(), TimeError> {
    assert_eq!(seconds_to_frames(0.0, 30)?, 0);
    assert_eq!(seconds_to_frames(0.2, 30)?, 6);
    assert_eq!(seconds_to_frames(1.5, 60)?, 90);
    assert!((frames_to_seconds(90, 60)? - 1.5).abs() < 1e-12);

    assert_eq!(seconds_to_frames(1.0, 0), Err(TimeError::InvalidFps(0)));
    assert!(seconds_to_frames(-0.1, 30).is_err());
    Ok(())
}

#[test]
fn frame_range_progress_with_subframe() -> Result<(), TimeError> {
    let range = FrameRange::from_seconds(0.5, 1.0, 30)?; // frames 15..45
    assert_eq!(range.start, 15);
    assert_eq!(range.end, 45);
    assert!((range.progress(10, 0.0)? - 0.0).abs() < 1e-12);
    assert!((range.progress(30, 0.0)? - 0.5).abs() < 1e-12);
    assert!((range.progress(45, 0.0)? - 1.0).abs() < 1e-12);
    assert!(range.progress(15, 0.5)? > 0.0);
    assert!(range.progress(15, 1.0).is_err());
    Ok(())
}
