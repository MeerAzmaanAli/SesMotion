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

/// OCR text span with timing (`P27-T3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrSpan {
    /// Recognized text.
    pub text: String,
    /// Start time in seconds.
    pub start_s: f64,
    /// End time in seconds.
    pub end_s: f64,
}

/// Extracts up to `max_colors` dominant hex colors from an RGBA buffer (`P27-T3`).
#[must_use]
pub fn extract_dominant_palette(rgba: &[u8], max_colors: usize) -> Vec<String> {
    if max_colors == 0 || rgba.len() < 4 {
        return Vec::new();
    }
    let mut counts: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for px in rgba.as_chunks::<4>().0 {
        if px[3] < 16 {
            continue;
        }
        // Quantize to 32-step buckets so near-identical shades group cleanly.
        let q = [px[0] & 0xE0, px[1] & 0xE0, px[2] & 0xE0];
        *counts.entry(q).or_insert(0) += 1;
    }
    let mut items: Vec<([u8; 3], usize)> = counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
        .into_iter()
        .take(max_colors)
        .map(|(rgb, _)| format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
        .collect()
}

/// Detects beat marker timestamps (in seconds) from an energy curve (`P27-T3`).
#[must_use]
pub fn detect_beat_markers(energy_curve: &[f32], threshold: f32, fps: u32) -> Vec<f64> {
    let fps_f = f64::from(fps.max(1));
    let mut beats = Vec::new();
    for (i, &e) in energy_curve.iter().enumerate() {
        let prev = if i > 0 { energy_curve[i - 1] } else { 0.0 };
        if e >= threshold && e > prev {
            beats.push((i as f64) / fps_f);
        }
    }
    beats
}

/// Compact shot entry in a [`StoryboardSheet`] (`P27-T4`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryboardShot {
    /// Shot index.
    pub shot_index: usize,
    /// Start time in seconds.
    pub start_s: f64,
    /// Duration in seconds.
    pub dur_s: f64,
    /// On-screen text lines.
    pub text: Vec<String>,
    /// Fitted motion names.
    pub motions: Vec<String>,
}

/// Compact storyboard and timing sheet (`P27-T4`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryboardSheet {
    /// Target fps.
    pub fps: u32,
    /// Dominant hex palette.
    pub palette: Vec<String>,
    /// Beat marker timestamps in seconds.
    pub beats_s: Vec<f64>,
    /// Ordered shots.
    pub shots: Vec<StoryboardShot>,
}

/// Builds a compact [`StoryboardSheet`] from shot segments, OCR spans, motions, and beats (`P27-T4`).
#[must_use]
pub fn build_compact_storyboard(
    shots: &[ShotSegment],
    fps: u32,
    ocr: &[OcrSpan],
    motions: &[FittedMotion],
    palette: Vec<String>,
    beats_s: Vec<f64>,
) -> StoryboardSheet {
    let fps_f = f64::from(fps.max(1));
    let sb_shots = shots
        .iter()
        .map(|s| {
            let start_s = f64::from(s.start_frame) / fps_f;
            let end_s = f64::from(s.end_frame) / fps_f;
            let text = ocr
                .iter()
                .filter(|o| o.end_s >= start_s && o.start_s <= end_s)
                .map(|o| o.text.clone())
                .collect();
            let shot_motions = motions
                .get(s.shot_index)
                .map(|m| vec![m.motion_name.clone()])
                .unwrap_or_default();
            StoryboardShot {
                shot_index: s.shot_index,
                start_s,
                dur_s: (end_s - start_s).max(0.0),
                text,
                motions: shot_motions,
            }
        })
        .collect();
    StoryboardSheet {
        fps,
        palette,
        beats_s,
        shots: sb_shots,
    }
}

/// Per-element timing and motion difference (`P27-T5`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementMotionDiff {
    /// Element or shot identifier.
    pub id: String,
    /// Timing delta in seconds (`actual - expected`).
    pub timing_delta_s: f64,
    /// Whether the motion name matches.
    pub motion_matches: bool,
}

/// Result of `compare_motion` (`P27-T5`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionComparison {
    /// Aggregate motion difference score `[0.0, 1.0]` (0 = identical).
    pub score: f64,
    /// Per-element differences.
    pub diffs: Vec<ElementMotionDiff>,
}

/// Compares expected vs actual [`FittedMotion`] sequences (`P27-T5`).
#[must_use]
pub fn compare_motion(expected: &[FittedMotion], actual: &[FittedMotion]) -> MotionComparison {
    let count = expected.len().max(actual.len());
    if count == 0 {
        return MotionComparison {
            score: 0.0,
            diffs: Vec::new(),
        };
    }
    let mut diffs = Vec::with_capacity(count);
    let mut total_penalty = 0.0_f64;
    for i in 0..count {
        let exp = expected.get(i);
        let act = actual.get(i);
        let (timing_delta_s, motion_matches) = match (exp, act) {
            (Some(e), Some(a)) => (a.dur_s - e.dur_s, a.motion_name == e.motion_name),
            _ => (1.0, false),
        };
        if !motion_matches {
            total_penalty += 0.6;
        }
        total_penalty += (timing_delta_s.abs()).min(0.4);
        diffs.push(ElementMotionDiff {
            id: format!("el_{i}"),
            timing_delta_s,
            motion_matches,
        });
    }
    MotionComparison {
        score: (total_penalty / (count as f64)).clamp(0.0, 1.0),
        diffs,
    }
}

/// Converts a [`StoryboardSheet`] into a reusable [`crate::packs::Recipe`] candidate (`P27-T6`).
#[must_use]
pub fn analysis_to_recipe_candidate(sheet: &StoryboardSheet, name: &str) -> crate::packs::Recipe {
    let default_dur_s = sheet.shots.first().map_or(2.0, |s| s.dur_s.max(0.5));
    let default_motion = sheet
        .shots
        .first()
        .and_then(|s| s.motions.first())
        .cloned()
        .unwrap_or_else(|| "pop".to_owned());
    crate::packs::Recipe {
        id: format!("recipe:{name}"),
        name: name.to_owned(),
        default_dur_s,
        slots: vec![crate::packs::RecipeSlot {
            name: "headline".to_owned(),
            item_type: sesmotion_core::ItemType::Text,
            required: true,
            default_motion,
            description: "Primary headline extracted from reference".to_owned(),
        }],
        description: format!(
            "Generated from reference analysis ({} shots, {} beats)",
            sheet.shots.len(),
            sheet.beats_s.len()
        ),
    }
}
