//! Phase 18 integration tests: region tracking, match moving, and stabilization.
#![allow(clippy::expect_used)]

use sesmotion_anim::tracking::{
    attach_item_to_track, stabilize_offset, track_region_sad, MotionTrack,
};

fn make_frame_with_box(w: u32, h: u32, bx: u32, by: u32, size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in by..(by + size).min(h) {
        for x in bx..(bx + size).min(w) {
            let idx = ((y * w + x) * 4) as usize;
            rgba[idx] = 255;
            rgba[idx + 1] = 200;
            rgba[idx + 2] = 100;
            rgba[idx + 3] = 255;
        }
    }
    rgba
}

#[test]
fn p18_region_tracker_attach_and_stabilize() {
    let w = 32;
    let h = 32;
    let f0 = make_frame_with_box(w, h, 4, 4, 4);
    let f1 = make_frame_with_box(w, h, 9, 7, 4);
    let f2 = make_frame_with_box(w, h, 14, 10, 4);

    let track = track_region_sad(
        "box_track",
        &[(&f0, w, h), (&f1, w, h), (&f2, w, h)],
        4,
        4,
        4,
        4,
        8,
    );

    assert_eq!(track.samples.len(), 3);
    assert!((track.samples[0].x - 6.0).abs() < 1e-6);
    assert!((track.samples[1].x - 11.0).abs() <= 3.0);
    assert!((track.samples[1].y - 9.0).abs() <= 3.0);
    assert!((track.samples[2].x - 16.0).abs() <= 3.0);
    assert!((track.samples[2].y - 12.0).abs() <= 3.0);

    let (ax, ay, scale, rot) =
        attach_item_to_track(&track, 2, 0.0, -10.0).expect("attach to frame 2");
    assert!((ax - 16.0).abs() <= 3.0);
    assert!((ay - 2.0).abs() <= 3.0);
    assert!((scale - 1.0).abs() < 1e-6);
    assert!((rot - 0.0).abs() < 1e-6);

    let (sx, sy) = stabilize_offset(&track, 2).expect("stabilize frame 2");
    assert!((sx + 10.0).abs() <= 3.0);
    assert!((sy + 8.0).abs() <= 3.0);

    // Deterministic serialization round-trip
    let json = serde_json::to_string(&track).expect("serialize track");
    let decoded: MotionTrack = serde_json::from_str(&json).expect("deserialize track");
    assert_eq!(track, decoded);
}
