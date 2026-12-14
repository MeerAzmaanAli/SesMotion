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

/// Output summary of `sesmotion analyze` (`rea-video` / `VIDEO.md` integration).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoAnalysisPackage {
    /// Output package directory.
    pub out_dir: String,
    /// Path to `VIDEO.md`.
    pub video_md: String,
    /// Path to `video/timeline.md`.
    pub timeline_md: String,
    /// Path to `storyboard.png`.
    pub storyboard_png: String,
    /// Path to `breakdown.json`.
    pub breakdown_json: String,
    /// Video width in pixels.
    pub width: u32,
    /// Video height in pixels.
    pub height: u32,
    /// Source frame rate.
    pub fps: f64,
    /// Video duration in seconds.
    pub duration_s: f64,
    /// Dominant hex palette.
    pub palette: Vec<String>,
    /// Detected shots.
    pub shots: Vec<ShotSegment>,
}

/// Analyzes a reference video into a `VIDEO.md` + `video/timeline.md` + `storyboard.png` package.
///
/// # Errors
/// Returns an error if `ffprobe`/`ffmpeg` fails or output files cannot be written.
pub fn analyze_video_file(
    video_path: &std::path::Path,
    out_dir: &std::path::Path,
) -> Result<VideoAnalysisPackage, String> {
    use std::process::Command as ProcCommand;

    if !video_path.exists() {
        return Err(format!("video not found: {}", video_path.display()));
    }
    std::fs::create_dir_all(out_dir.join("video")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out_dir.join("shots")).map_err(|e| e.to_string())?;

    let probe = ProcCommand::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate,duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(video_path)
        .output()
        .map_err(|e| format!("ffprobe failed: {e}"))?;
    if !probe.status.success() {
        return Err(format!(
            "ffprobe exited with {}: {}",
            probe.status,
            String::from_utf8_lossy(&probe.stderr)
        ));
    }
    let probe_txt = String::from_utf8_lossy(&probe.stdout);
    let mut width = 720_u32;
    let mut height = 1280_u32;
    let mut fps = 30.0_f64;
    let mut duration_s = 0.0_f64;
    for line in probe_txt.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "width" => width = v.trim().parse().unwrap_or(width),
                "height" => height = v.trim().parse().unwrap_or(height),
                "duration" => duration_s = v.trim().parse().unwrap_or(duration_s),
                "r_frame_rate" => {
                    if let Some((a, b)) = v.trim().split_once('/') {
                        let num: f64 = a.parse().unwrap_or(30.0);
                        let den: f64 = b.parse().unwrap_or(1.0);
                        if den > 0.0 {
                            fps = num / den;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Sample 5fps 160x90 RGB24 frames for shot-cut & palette analysis.
    let sample_fps = 5_u32;
    let sw = 160_usize;
    let sh = 90_usize;
    let frame_bytes = sw * sh * 3;
    let raw = ProcCommand::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video_path)
        .args([
            "-vf",
            "fps=5,scale=160:90",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .output()
        .map_err(|e| format!("ffmpeg raw sample failed: {e}"))?;

    let frames: Vec<&[u8]> = raw.stdout.chunks_exact(frame_bytes).collect();
    let mut diffs = Vec::new();
    for win in frames.windows(2) {
        let sum: u64 = win[0]
            .iter()
            .zip(win[1].iter())
            .map(|(&a, &b)| u64::from(a.abs_diff(b)))
            .sum();
        diffs.push((sum as f32) / ((frame_bytes * 255) as f32));
    }
    let sample_shots = detect_shot_cuts(&diffs, 0.14, sample_fps);
    let shots: Vec<ShotSegment> = sample_shots
        .into_iter()
        .map(|s| ShotSegment {
            shot_index: s.shot_index,
            start_frame: ((f64::from(s.start_frame) / f64::from(sample_fps)) * fps).round() as u32,
            end_frame: ((f64::from(s.end_frame) / f64::from(sample_fps)) * fps).round() as u32,
        })
        .collect();

    let mut rgba_sample = Vec::new();
    let sample_step = (frames.len() / 16).max(1);
    for frame in frames.iter().step_by(sample_step) {
        for rgb in frame.as_chunks::<3>().0 {
            rgba_sample.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let palette = extract_dominant_palette(&rgba_sample, 5);

    let storyboard_path = out_dir.join("storyboard.png");
    let _ = ProcCommand::new("ffmpeg")
        .args(["-y", "-v", "error", "-i"])
        .arg(video_path)
        .args(["-vf", "fps=5,scale=270:-1,tile=10x12", "-frames:v", "1"])
        .arg(&storyboard_path)
        .output();

    for shot in &shots {
        let mid_s = (f64::from(shot.start_frame + shot.end_frame) * 0.5) / fps.max(1.0);
        let shot_png = out_dir
            .join("shots")
            .join(format!("shot_{:02}.png", shot.shot_index + 1));
        let _ = ProcCommand::new("ffmpeg")
            .args(["-y", "-v", "error", "-ss", &format!("{mid_s:.2}"), "-i"])
            .arg(video_path)
            .args(["-frames:v", "1", "-vf", "scale=480:-1"])
            .arg(&shot_png)
            .output();
    }

    let mut timeline_lines = Vec::with_capacity(shots.len());
    for shot in &shots {
        let t0 = f64::from(shot.start_frame) / fps.max(1.0);
        let t1 = f64::from(shot.end_frame) / fps.max(1.0);
        let dur = (t1 - t0).max(0.0);
        let inferred_pack = if dur < 1.5 {
            "pack:kinetic_type"
        } else {
            "pack:flat_explainer"
        };
        timeline_lines.push(format!(
            "shot_{:02} | {:.2}s-{:.2}s | dur={:.2}s | made~=2d_vector | remake={inferred_pack}+svg_assets",
            shot.shot_index + 1,
            t0,
            t1,
            dur
        ));
    }

    let timeline_md_path = out_dir.join("video").join("timeline.md");
    let timeline_body = format!(
        "---\nformat: videomd\nversion: 1\ntopic: timeline\nshots: {}\n---\n\n```videomd-timeline\n{}\n```\n",
        shots.len(),
        timeline_lines.join("\n")
    );
    std::fs::write(&timeline_md_path, timeline_body).map_err(|e| e.to_string())?;

    let video_md_path = out_dir.join("VIDEO.md");
    let video_md_body = format!(
        "---\nformat: videomd\nversion: 1\nsource: {}\nresolution: {}x{}\nfps: {:.2}\nduration_s: {:.2}\nshots: {}\npalette: [{}]\n---\n\n# Reference Video Breakdown\n\n- `video/timeline.md` | {} shots\n- `storyboard.png` | 5fps contact sheet\n- `shots/shot_XX.png` | per-shot midpoint keyframes\n- `breakdown.json` | structured JSON\n",
        video_path.display(),
        width,
        height,
        fps,
        duration_s,
        shots.len(),
        palette.join(", "),
        shots.len()
    );
    std::fs::write(&video_md_path, video_md_body).map_err(|e| e.to_string())?;

    let breakdown_path = out_dir.join("breakdown.json");
    let pkg = VideoAnalysisPackage {
        out_dir: out_dir.display().to_string(),
        video_md: video_md_path.display().to_string(),
        timeline_md: timeline_md_path.display().to_string(),
        storyboard_png: storyboard_path.display().to_string(),
        breakdown_json: breakdown_path.display().to_string(),
        width,
        height,
        fps,
        duration_s,
        palette,
        shots,
    };
    let json_txt = serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())?;
    std::fs::write(&breakdown_path, json_txt).map_err(|e| e.to_string())?;

    Ok(pkg)
}
