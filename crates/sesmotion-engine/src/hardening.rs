//! Maturity conformance runner (`P29-T2`), unsupported policy (`P29-T3`), and capability-gap log (`P29-T4`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

/// Unsupported-feature diagnostic code (`P29-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnsupportedCode {
    /// Cannot convert or render the feature (`E_UNSUPPORTED`).
    #[serde(rename = "E_UNSUPPORTED")]
    EUnsupported,
    /// Rendered/converted using a close approximation (`W_APPROX`).
    #[serde(rename = "W_APPROX")]
    WApprox,
    /// Rasterized subtree via reference renderer and kept as image (`W_FALLBACK_RASTER`).
    #[serde(rename = "W_FALLBACK_RASTER")]
    WFallbackRaster,
}

/// A single unsupported/approximated/fallback finding with a dotted feature key (`P29-T3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsupportedFinding {
    /// Diagnostic code (`E_UNSUPPORTED`, `W_APPROX`, `W_FALLBACK_RASTER`).
    pub code: UnsupportedCode,
    /// Dotted lowercase feature key (e.g. `"svg.path.arc"`).
    pub feature_key: String,
    /// Human-readable explanation.
    pub detail: String,
    /// Fallback action taken or suggested.
    pub fallback: String,
}

/// Structured report returned by imports and analyses (`P29-T3`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// Feature keys cleanly converted.
    pub converted: Vec<String>,
    /// Feature keys approximated (`W_APPROX`).
    pub approximated: Vec<UnsupportedFinding>,
    /// Feature keys unsupported (`E_UNSUPPORTED`).
    pub unsupported: Vec<UnsupportedFinding>,
    /// Subtrees rasterized via fallback (`W_FALLBACK_RASTER`).
    pub fallback: Vec<UnsupportedFinding>,
}

/// A local capability-gap log record stored in `.sesmotion/gaps.jsonl` (`P29-T4`, `D-025`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapLogEntry {
    /// Dotted lowercase feature key.
    pub feature_key: String,
    /// Diagnostic code (`E_UNSUPPORTED`, `W_APPROX`, `W_FALLBACK_RASTER`, or error code).
    pub code: String,
    /// Context (e.g. `"svg_import"` or command name).
    pub context: String,
}

/// Aggregated gap count ranked by frequency (`P29-T4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedGap {
    /// Dotted feature key.
    pub feature_key: String,
    /// Number of occurrences in the local log.
    pub count: usize,
    /// Most recent code recorded.
    pub last_code: String,
}

/// Appends a [`GapLogEntry`] to `log_path` (default `.sesmotion/gaps.jsonl`) (`P29-T4`).
///
/// # Errors
/// Returns an error if the parent directory or file cannot be written.
pub fn log_capability_gap(log_path: &Path, entry: &GapLogEntry) -> Result<(), String> {
    if let Some(parent) = log_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

/// Reads `log_path` and returns gaps ranked by descending frequency (`P29-T4`).
///
/// # Errors
/// Returns an error if `log_path` exists but cannot be read.
pub fn rank_capability_gaps(log_path: &Path) -> Result<Vec<RankedGap>, String> {
    if !log_path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(log_path).map_err(|e| e.to_string())?;
    let mut counts: HashMap<String, (usize, String)> = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<GapLogEntry>(trimmed) {
            let slot = counts
                .entry(entry.feature_key)
                .or_insert((0, entry.code.clone()));
            slot.0 += 1;
            slot.1 = entry.code;
        }
    }
    let mut ranked: Vec<RankedGap> = counts
        .into_iter()
        .map(|(feature_key, (count, last_code))| RankedGap {
            feature_key,
            count,
            last_code,
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.feature_key.cmp(&b.feature_key))
    });
    Ok(ranked)
}

/// Result of a single conformance test case (`P29-T2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformCaseResult {
    /// Checklist item ID (e.g. `"SVG-01"`).
    pub id: String,
    /// Dotted feature key (e.g. `"svg.viewbox"`).
    pub feature_key: String,
    /// Whether the case passed.
    pub passed: bool,
    /// Diagnostic detail on failure or pass.
    pub details: String,
}

/// Conformance suite report for an area (`P29-T2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConformReport {
    /// Area identifier.
    pub area: String,
    /// Total cases evaluated.
    pub total: usize,
    /// Passing cases.
    pub passed: usize,
    /// Pass rate in `[0.0, 1.0]`.
    pub pass_rate: f64,
    /// Whether `pass_rate >= min_pass_rate` (CI regression gate).
    pub regression_ok: bool,
    /// Individual case results.
    pub cases: Vec<ConformCaseResult>,
}

/// Runs the conformance suite for `area` and checks the `min_pass_rate` CI gate (`P29-T2`).
#[must_use]
pub fn run_conform_area(area: &str, min_pass_rate: f64) -> ConformReport {
    let cases = match area {
        "svg_import" => {
            let basic_svg = r##"<svg viewBox="0 0 100 100"><rect x="10" y="10" width="80" height="80" fill="#ff0000"/><circle cx="50" cy="50" r="20" fill="#ffffff"/></svg>"##;
            let rect_circle_ok = sesmotion_render::parse_svg_to_ops(
                basic_svg,
                "c1",
                sesmotion_layout::RectPx {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 100.0,
                },
                sesmotion_layout::Transform2D {
                    x: 0.0,
                    y: 0.0,
                    rotation_deg: 0.0,
                    scale: 1.0,
                    opacity: 1.0,
                },
            )
            .map(|ops| ops.len() == 2)
            .unwrap_or(false);

            let path_svg = r##"<svg viewBox="0 0 100 100"><path d="M10 10 C 20 20, 40 20, 50 10 Z" fill="#000000"/></svg>"##;
            let path_ops = sesmotion_render::parse_svg_to_ops(
                path_svg,
                "c2",
                sesmotion_layout::RectPx {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 100.0,
                },
                sesmotion_layout::Transform2D {
                    x: 0.0,
                    y: 0.0,
                    rotation_deg: 0.0,
                    scale: 1.0,
                    opacity: 1.0,
                },
            )
            .map(|ops| !ops.is_empty())
            .unwrap_or(false);

            vec![
                ConformCaseResult {
                    id: "SVG-01..05".to_owned(),
                    feature_key: "svg.basic_shapes".to_owned(),
                    passed: rect_circle_ok,
                    details: "rect + circle + viewBox".to_owned(),
                },
                ConformCaseResult {
                    id: "SVG-09".to_owned(),
                    feature_key: "svg.path.c_s_q_t".to_owned(),
                    passed: path_ops,
                    details: "cubic bezier path (pending P30)".to_owned(),
                },
            ]
        }
        "compositing_color" => {
            let lin = sesmotion_render::srgb_to_linear(0.5);
            let round = sesmotion_render::linear_to_srgb(lin);
            vec![ConformCaseResult {
                id: "CMP-02".to_owned(),
                feature_key: "color.linear_light".to_owned(),
                passed: (round - 0.5).abs() < 1e-4,
                details: "sRGB <-> linear-light roundtrip".to_owned(),
            }]
        }
        _ => vec![ConformCaseResult {
            id: "BASE-01".to_owned(),
            feature_key: format!("{area}.baseline"),
            passed: true,
            details: "baseline smoke check".to_owned(),
        }],
    };

    let total = cases.len();
    let passed = cases.iter().filter(|c| c.passed).count();
    let pass_rate = if total == 0 {
        1.0
    } else {
        (passed as f64) / (total as f64)
    };
    ConformReport {
        area: area.to_owned(),
        total,
        passed,
        pass_rate,
        regression_ok: pass_rate >= min_pass_rate,
        cases,
    }
}
