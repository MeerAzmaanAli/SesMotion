//! Deterministic region tracking, match moving, and stabilization (`P18-T1`..`P18-T3`).

use serde::{Deserialize, Serialize};

/// Per-frame tracked transform sample (`P18-T2`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackSample {
    /// Frame index.
    pub frame: u32,
    /// Tracked X center in pixels.
    pub x: f64,
    /// Tracked Y center in pixels.
    pub y: f64,
    /// Estimated scale factor.
    pub scale: f64,
    /// Estimated rotation in degrees.
    pub rotation_deg: f64,
}

/// Stored motion track data (`P18-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionTrack {
    /// Track identifier.
    pub id: String,
    /// Per-frame samples.
    pub samples: Vec<TrackSample>,
}

impl MotionTrack {
    /// Returns the sample for `frame` (or the nearest sample if exact frame is absent).
    #[must_use]
    pub fn sample_at(&self, frame: u32) -> Option<TrackSample> {
        if self.samples.is_empty() {
            return None;
        }
        self.samples
            .iter()
            .copied()
            .min_by_key(|s| s.frame.abs_diff(frame))
    }
}

/// Tracks a `(patch_w x patch_h)` region across RGBA frames using deterministic SAD (`P18-T2`).
#[must_use]
pub fn track_region_sad(
    id: &str,
    frames: &[(&[u8], u32, u32)],
    initial_x: u32,
    initial_y: u32,
    patch_w: u32,
    patch_h: u32,
    search_radius: i32,
) -> MotionTrack {
    let mut samples = Vec::with_capacity(frames.len());
    let Some((ref_rgba, ref_w, ref_h)) = frames.first().copied() else {
        return MotionTrack {
            id: id.to_owned(),
            samples,
        };
    };

    let pw = patch_w.max(1);
    let ph = patch_h.max(1);
    let mut cx = initial_x.min(ref_w.saturating_sub(pw));
    let mut cy = initial_y.min(ref_h.saturating_sub(ph));

    samples.push(TrackSample {
        frame: 0,
        x: f64::from(cx) + f64::from(pw) * 0.5,
        y: f64::from(cy) + f64::from(ph) * 0.5,
        scale: 1.0,
        rotation_deg: 0.0,
    });

    for (frame_idx, &(rgba, w, h)) in frames.iter().enumerate().skip(1) {
        let max_x = w.saturating_sub(pw) as i32;
        let max_y = h.saturating_sub(ph) as i32;
        let min_sx = (cx as i32 - search_radius).clamp(0, max_x);
        let max_sx = (cx as i32 + search_radius).clamp(0, max_x);
        let min_sy = (cy as i32 - search_radius).clamp(0, max_y);
        let max_sy = (cy as i32 + search_radius).clamp(0, max_y);

        let mut best_sad = u64::MAX;
        let mut best_x = cx;
        let mut best_y = cy;

        for sy in min_sy..=max_sy {
            for sx in min_sx..=max_sx {
                let mut sad = 0u64;
                for py in 0..ph {
                    for px in 0..pw {
                        let r_idx = (((initial_y + py).min(ref_h - 1) * ref_w
                            + (initial_x + px).min(ref_w - 1))
                            * 4) as usize;
                        let f_idx = (((sy as u32 + py) * w + (sx as u32 + px)) * 4) as usize;
                        for c in 0..3 {
                            sad += u64::from(ref_rgba[r_idx + c].abs_diff(rgba[f_idx + c]));
                        }
                    }
                }
                if sad < best_sad {
                    best_sad = sad;
                    best_x = sx as u32;
                    best_y = sy as u32;
                }
            }
        }

        cx = best_x;
        cy = best_y;
        samples.push(TrackSample {
            frame: frame_idx as u32,
            x: f64::from(cx) + f64::from(pw) * 0.5,
            y: f64::from(cy) + f64::from(ph) * 0.5,
            scale: 1.0,
            rotation_deg: 0.0,
        });
    }

    MotionTrack {
        id: id.to_owned(),
        samples,
    }
}

/// Computes `(x, y, scale, rotation_deg)` for an item attached to `track` at `frame` (`P18-T3`).
#[must_use]
pub fn attach_item_to_track(
    track: &MotionTrack,
    frame: u32,
    offset_x: f64,
    offset_y: f64,
) -> Option<(f64, f64, f64, f64)> {
    let sample = track.sample_at(frame)?;
    Some((
        sample.x + offset_x,
        sample.y + offset_y,
        sample.scale,
        sample.rotation_deg,
    ))
}

/// Computes stabilization `(dx, dy)` offset relative to the first sample of `track` (`P18-T3`).
#[must_use]
pub fn stabilize_offset(track: &MotionTrack, frame: u32) -> Option<(f64, f64)> {
    let first = track.samples.first()?;
    let current = track.sample_at(frame)?;
    Some((first.x - current.x, first.y - current.y))
}
