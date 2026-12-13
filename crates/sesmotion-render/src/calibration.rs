//! 12-scene visual calibration suite (`P23-T4`) and blind comparison benchmark protocol (`P23-T5`).

/// A single calibration scene specification mirrored against After Effects (`P23-T4`).
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationScene {
    /// Unique scene identifier.
    pub id: String,
    /// Visual feature category being calibrated.
    pub category: String,
    /// Maximum allowed normalized RMSE (`[0.0, 1.0]`).
    pub max_rmse_threshold: f64,
    /// Maximum allowed per-channel 8-bit delta (`0..=255`).
    pub max_channel_delta: u8,
}

/// Result of comparing a rendered RGBA buffer against a reference buffer (`P23-T4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationResult {
    /// Whether both RMSE and max channel delta are within thresholds.
    pub passed: bool,
    /// Normalized root-mean-square error (`[0.0, 1.0]`).
    pub rmse: f64,
    /// Maximum absolute per-channel 8-bit difference.
    pub max_delta: u8,
}

/// Returns the 12 canonical calibration scenes (`P23-T4`).
#[must_use]
pub fn calibration_suite_12() -> Vec<CalibrationScene> {
    let specs = [
        ("cal_01_solid_over_linear", "linear_compositing", 0.005, 2),
        ("cal_02_gradient_dither", "dithering", 0.008, 3),
        ("cal_03_aa_diagonal_edge", "antialiasing", 0.015, 8),
        ("cal_04_text_kerning_av", "text_shaping", 0.020, 10),
        ("cal_05_gaussian_blur_s8", "blur", 0.010, 4),
        ("cal_06_glow_additive", "glow", 0.012, 5),
        ("cal_07_drop_shadow", "shadow", 0.010, 4),
        ("cal_08_motion_blur_180", "motion_blur", 0.020, 10),
        ("cal_09_matte_luma_invert", "matte", 0.008, 3),
        ("cal_10_blend_multiply", "blend_mode", 0.006, 2),
        ("cal_11_blend_screen", "blend_mode", 0.006, 2),
        ("cal_12_premult_alpha_edge", "alpha_compositing", 0.010, 4),
    ];
    specs
        .into_iter()
        .map(
            |(id, category, max_rmse_threshold, max_channel_delta)| CalibrationScene {
                id: id.to_owned(),
                category: category.to_owned(),
                max_rmse_threshold,
                max_channel_delta,
            },
        )
        .collect()
}

/// Compares `actual` and `reference` 8-bit RGBA buffers against `max_rmse` and `max_delta` (`P23-T4`).
#[must_use]
pub fn compare_frame_buffers(
    actual: &[u8],
    reference: &[u8],
    max_rmse: f64,
    max_delta_limit: u8,
) -> CalibrationResult {
    let len = actual.len().min(reference.len());
    if len == 0 {
        return CalibrationResult {
            passed: actual.is_empty() && reference.is_empty(),
            rmse: 0.0,
            max_delta: 0,
        };
    }
    let mut sum_sq = 0.0_f64;
    let mut max_delta = 0_u8;
    for (&a, &b) in actual.iter().zip(reference.iter()) {
        let diff = a.abs_diff(b);
        if diff > max_delta {
            max_delta = diff;
        }
        let norm = f64::from(diff) / 255.0;
        sum_sq += norm * norm;
    }
    let rmse = (sum_sq / (len as f64)).sqrt();
    CalibrationResult {
        passed: rmse <= max_rmse && max_delta <= max_delta_limit,
        rmse,
        max_delta,
    }
}

/// Blind A/B comparison vote (`P23-T5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlindWinner {
    /// Option A preferred.
    A,
    /// Option B preferred.
    B,
    /// Indistinguishable / tie.
    Tie,
}

/// A single blind A/B pair in the benchmark reel protocol (`P23-T5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlindPair {
    /// Pair identifier.
    pub pair_id: String,
    /// Hidden label for A (e.g. `"sesmotion"` or `"reference"`).
    pub label_a: String,
    /// Hidden label for B.
    pub label_b: String,
    /// Reviewer's blind vote.
    pub winner: BlindWinner,
}

/// Summary of a blind benchmark reel evaluation (`P23-T5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlindSummary {
    /// Total pairs evaluated.
    pub total: usize,
    /// Wins for `sesmotion`.
    pub sesmotion_wins: usize,
    /// Wins for `reference`.
    pub reference_wins: usize,
    /// Ties.
    pub ties: usize,
}

/// Benchmark reel protocol for blind visual parity evaluation (`P23-T5`).
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkReelProtocol {
    /// Reel name.
    pub reel_name: String,
    /// Target frame rate.
    pub fps: u32,
    /// Duration in seconds.
    pub duration_s: f64,
    /// Blind A/B pairs.
    pub pairs: Vec<BlindPair>,
}

impl BenchmarkReelProtocol {
    /// Summarizes blind A/B votes by unblinding `label_a` / `label_b` (`P23-T5`).
    #[must_use]
    pub fn summarize(&self) -> BlindSummary {
        let mut sesmotion_wins = 0;
        let mut reference_wins = 0;
        let mut ties = 0;
        for pair in &self.pairs {
            match pair.winner {
                BlindWinner::Tie => ties += 1,
                BlindWinner::A => {
                    if pair.label_a == "sesmotion" {
                        sesmotion_wins += 1;
                    } else {
                        reference_wins += 1;
                    }
                }
                BlindWinner::B => {
                    if pair.label_b == "sesmotion" {
                        sesmotion_wins += 1;
                    } else {
                        reference_wins += 1;
                    }
                }
            }
        }
        BlindSummary {
            total: self.pairs.len(),
            sesmotion_wins,
            reference_wins,
            ties,
        }
    }
}
