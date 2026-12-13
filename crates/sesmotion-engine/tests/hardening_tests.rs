//! Tests for Phase 29 maturity conformance runner, unsupported policy, and gap log.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_engine::{
    log_capability_gap, rank_capability_gaps, run_conform_area, GapLogEntry, ImportReport,
    UnsupportedCode, UnsupportedFinding,
};

#[test]
fn p29_t2_conform_runner_and_regression_gate() {
    let svg_rep = run_conform_area("svg_import", 0.5);
    assert_eq!(svg_rep.total, 2);
    assert!(svg_rep.regression_ok);

    let svg_strict = run_conform_area("svg_import", 0.95);
    assert!(svg_strict.regression_ok);

    let gate_fail = run_conform_area("svg_import", 1.01);
    assert!(!gate_fail.regression_ok);

    let cmp_rep = run_conform_area("compositing_color", 1.0);
    assert!(cmp_rep.regression_ok);

    let all_rep = run_conform_area("all", 1.0);
    assert!(all_rep.total >= 18);
    assert!(all_rep.regression_ok, "all_rep: {all_rep:?}");
}

#[test]
fn p29_t3_unsupported_policy_and_import_report() {
    let report = ImportReport {
        converted: vec!["svg.rect".to_owned()],
        approximated: vec![],
        unsupported: vec![UnsupportedFinding {
            code: UnsupportedCode::EUnsupported,
            feature_key: "svg.path.arc".to_owned(),
            detail: "arc command not yet lowered".to_owned(),
            fallback: "enable Phase 30 usvg".to_owned(),
        }],
        fallback: vec![UnsupportedFinding {
            code: UnsupportedCode::WFallbackRaster,
            feature_key: "svg.filter.feGaussianBlur".to_owned(),
            detail: "kept as rasterized image".to_owned(),
            fallback: "image item".to_owned(),
        }],
    };
    let json = serde_json::to_string(&report).expect("serialize");
    assert!(json.contains("E_UNSUPPORTED"));
    assert!(json.contains("W_FALLBACK_RASTER"));
    assert!(json.contains("svg.path.arc"));
}

#[test]
fn p29_t4_capability_gap_log_ranks_by_frequency() {
    let dir = std::env::temp_dir().join("sesmotion_p29_gaps_test");
    let _ = std::fs::remove_dir_all(&dir);
    let log_path = dir.join("gaps.jsonl");

    log_capability_gap(
        &log_path,
        &GapLogEntry {
            feature_key: "svg.path.arc".to_owned(),
            code: "E_UNSUPPORTED".to_owned(),
            context: "svg_import".to_owned(),
        },
    )
    .expect("log 1");
    log_capability_gap(
        &log_path,
        &GapLogEntry {
            feature_key: "svg.path.arc".to_owned(),
            code: "E_UNSUPPORTED".to_owned(),
            context: "svg_import".to_owned(),
        },
    )
    .expect("log 2");
    log_capability_gap(
        &log_path,
        &GapLogEntry {
            feature_key: "text.script.devanagari".to_owned(),
            code: "W_APPROX".to_owned(),
            context: "text".to_owned(),
        },
    )
    .expect("log 3");

    let ranked = rank_capability_gaps(&log_path).expect("rank");
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].feature_key, "svg.path.arc");
    assert_eq!(ranked[0].count, 2);
    assert_eq!(ranked[1].feature_key, "text.script.devanagari");
    assert_eq!(ranked[1].count, 1);

    let _ = std::fs::remove_dir_all(&dir);
}
