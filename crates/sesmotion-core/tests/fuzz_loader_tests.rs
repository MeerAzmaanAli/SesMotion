#![allow(clippy::expect_used, missing_docs)]

//! P10-T3: Deterministic fuzzing of the JSON project loader to ensure no panics on malformed inputs.

use sesmotion_core::load_project_str;

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn p10_t3_fuzz_json_loader_never_panics() {
    let valid_seed = r#"{
        "version": 1,
        "canvas": { "ratio": "16:9", "width": 1920, "height": 1080, "fps": 30 },
        "theme": "default_dark",
        "scenes": [{ "id": "intro", "duration": 3.0, "items": [] }]
    }"#;

    // 1. Truncations at every byte boundary
    for i in 0..=valid_seed.len() {
        if valid_seed.is_char_boundary(i) {
            let _ = load_project_str(&valid_seed[..i]);
        }
    }

    // 2. Adversarial edge cases
    let edge_cases = [
        "",
        "null",
        "[]",
        "123",
        "\"string\"",
        "{}",
        r#"{"version": 999}"#,
        r#"{"version": -1}"#,
        r#"{"version": 1, "canvas": null}"#,
        r#"{"version": 1, "canvas": {"ratio":"16:9","width":0,"height":0,"fps":0}, "scenes": []}"#,
        r#"{"version": 1, "canvas": {"ratio":"16:9","width":1920,"height":1080,"fps":30}, "scenes": [{"id":"BAD ID!","duration":-5,"items":[]}]}"#,
    ];
    for case in edge_cases {
        let _ = load_project_str(case);
    }

    // 3. 500 deterministic byte-mutated / random-JSON payloads
    let mut rng = 0xFA22_10AD_5E5D_0001u64;
    let seed_bytes = valid_seed.as_bytes();
    for _ in 0..500 {
        let mut buf = seed_bytes.to_vec();
        let mutations = (xorshift64(&mut rng) % 8) + 1;
        for _ in 0..mutations {
            let idx = (xorshift64(&mut rng) as usize) % buf.len();
            buf[idx] = (xorshift64(&mut rng) & 0x7F) as u8;
        }
        let s = String::from_utf8_lossy(&buf);
        let _ = load_project_str(&s);
    }
}
