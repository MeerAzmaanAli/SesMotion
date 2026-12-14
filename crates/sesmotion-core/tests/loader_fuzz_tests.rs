//! Fuzz-style robustness tests for the SesMotion Project JSON loader.

use sesmotion_core::Project;

#[test]
fn loader_never_panics_on_malformed_or_adversarial_json() {
    let cases = [
        "",
        "{",
        "null",
        "[]",
        "\"hello\"",
        "12345",
        r#"{"schema_version": "999.0"}"#,
        r#"{"schema_version": "1.0", "fps": 0, "width": -10, "height": 0}"#,
        r#"{"schema_version": "1.0", "scenes": [{"id": "", "duration_s": -5.0, "items": [{"id": "x", "type": "nonexistent_type"}]}]}"#,
        r#"{"schema_version": "1.0", "scenes": [{"id": "s1", "items": [{"id": "a", "type": "rect", "props": {"x": 1e308, "y": -1e308}}]}]}"#,
    ];
    for c in cases {
        let _ = serde_json::from_str::<Project>(c);
    }

    // Deterministic pseudo-random byte & structural fuzzing (500 iterations).
    let mut seed: u64 = 0x5E5_0001;
    let tokens = [
        "{", "}", "[", "]", "\"", ":", ",", "null", "true", "false", "0", "-1", "1e99", "scenes",
        "items", "props", "rect", "text", "id", "\\u0000", "\n",
    ];
    for _ in 0..500 {
        let mut s = String::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let idx = (seed >> 32) as usize % tokens.len();
            s.push_str(tokens[idx]);
        }
        let _ = serde_json::from_str::<Project>(&s);
    }
}
