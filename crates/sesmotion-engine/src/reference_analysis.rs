//! Reference video shot-by-shot reverse-engineering (`P27-T0`, `P27-T1`, `P27-T2`).
//!
//! Pipeline (`P27-T0`):
//! 1. Shot boundary detection from inter-frame visual differences -> [`ShotSegment`]s.
//! 2. Dense per-shot contact sheet frame sampling -> [`dense_contact_sheet_frames`].
//! 3. Element trajectory tracking and fitting to named motions with confidence -> [`fit_track_to_motion`].

use serde::{Deserialize, Serialize};

/// A detected shot segment in a reference video (`P27-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotSegment {
    /// Zero-based shot index.
    pub shot_index: usize,
    /// Inclusive start frame.
    pub start_frame: u32,
    /// Exclusive end frame.
    pub end_frame: u32,
}

impl ShotSegment {
    /// Number of frames in this shot.
    #[must_use]
    pub fn frame_count(&self) -> u32 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

/// Detects shot cuts from normalized inter-frame difference scores `[0.0, 1.0]` (`P27-T1`).
#[must_use]
pub fn detect_shot_cuts(
    frame_diffs: &[f32],
    threshold: f32,
    min_shot_frames: u32,
) -> Vec<ShotSegment> {
    let total_frames = (frame_diffs.len() as u32) + 1;
    let min_len = min_shot_frames.max(1);
    let mut cuts = vec![0_u32];
    for (idx, &diff) in frame_diffs.iter().enumerate() {
        let frame = (idx as u32) + 1;
        let last_cut = *cuts.last().unwrap_or(&0);
        if diff >= threshold && frame.saturating_sub(last_cut) >= min_len {
            cuts.push(frame);
        }
    }
    let mut shots = Vec::with_capacity(cuts.len());
    for (i, &start) in cuts.iter().enumerate() {
        let end = cuts.get(i + 1).copied().unwrap_or(total_frames);
        shots.push(ShotSegment {
            shot_index: i,
            start_frame: start,
            end_frame: end,
        });
    }
    shots
}

/// Selects evenly spaced frame indices for a dense per-shot contact sheet (`P27-T1`).
#[must_use]
pub fn dense_contact_sheet_frames(shot: ShotSegment, max_thumbs: usize) -> Vec<u32> {
    let count = shot.frame_count();
    if count == 0 || max_thumbs == 0 {
        return Vec::new();
    }
    let n = (max_thumbs as u32).min(count) as usize;
    if n == 1 {
        return vec![shot.start_frame];
    }
    (0..n)
        .map(|i| {
            let u = (i as f64) / ((n - 1) as f64);
            shot.start_frame + ((u * f64::from(count - 1)).round() as u32)
        })
        .collect()
}

/// A single tracked element sample at `time_s` (`P27-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackSample {
    /// Timestamp in seconds.
    pub time_s: f64,
    /// Horizontal position in pixels.
    pub x: f64,
    /// Vertical position in pixels.
    pub y: f64,
    /// Uniform scale factor.
    pub scale: f64,
    /// Opacity `[0.0, 1.0]`.
    pub opacity: f64,
}

/// Result of fitting a [`TrackSample`] sequence to a named SesMotion motion (`P27-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FittedMotion {
    /// Fitted motion name (e.g. `"pop"`, `"slide"`, `"drop"`, `"drift"`).
    pub motion_name: String,
    /// Confidence score in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Estimated motion duration in seconds.
    pub dur_s: f64,
}

/// Fits a tracked element's trajectory to a named motion with confidence (`P27-T2`).
#[must_use]
pub fn fit_track_to_motion(samples: &[TrackSample]) -> FittedMotion {
    if samples.len() < 2 {
        return FittedMotion {
            motion_name: "drift".to_owned(),
            confidence: 0.2,
            dur_s: 0.0,
        };
    }
    let first = samples[0];
    let last = samples[samples.len() - 1];
    let dur_s = (last.time_s - first.time_s).max(0.0);
    let dx = (last.x - first.x).abs();
    let dy = (last.y - first.y).abs();
    let dscale = (last.scale - first.scale).abs();
    let max_scale = samples.iter().map(|s| s.scale).fold(0.0_f64, f64::max);

    if dscale > 0.3 && max_scale > last.scale + 0.03 {
        FittedMotion {
            motion_name: "pop".to_owned(),
            confidence: 0.92,
            dur_s,
        }
    } else if dy > dx && dy > 20.0 {
        FittedMotion {
            motion_name: "drop".to_owned(),
            confidence: 0.88,
            dur_s,
        }
    } else if dx > 20.0 {
        FittedMotion {
            motion_name: "slide".to_owned(),
            confidence: 0.86,
            dur_s,
        }
    } else {
        FittedMotion {
            motion_name: "drift".to_owned(),
            confidence: 0.75,
            dur_s,
        }
    }
}
