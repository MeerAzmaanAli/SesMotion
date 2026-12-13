//! Conformance tests for Phase 32 Images, Video, Audio, and Export Hardening (`P32-T1`..`P32-T6`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use sesmotion_encode::{
    compute_cache_fingerprint, ffmpeg_color_tags_bt709, normalize_even_dimensions,
    resample_linear_mono, validate_image_bytes, validate_resource_limits, CacheKeyInput,
    ImageFormatKind, ResourceLimits,
};

#[test]
fn p32_t1_image_format_and_corrupt_rejection() {
    assert_eq!(
        validate_image_bytes(b"\x89PNG\r\n\x1a\n", 1024).expect("png"),
        ImageFormatKind::Png
    );
    assert_eq!(
        validate_image_bytes(&[0xFF, 0xD8, 0xFF, 0xE0], 1024).expect("jpeg"),
        ImageFormatKind::Jpeg
    );
    assert!(validate_image_bytes(b"BAD", 1024)
        .expect_err("corrupt")
        .contains("E_IMAGE_CORRUPT"));
}

#[test]
fn p32_t2_t3_t4_even_dims_resample_and_bt709() {
    assert_eq!(normalize_even_dimensions(719, 1281), (720, 1282));
    let resampled = resample_linear_mono(&[0.0, 1.0, 0.0, -1.0], 44100, 48000);
    assert!(resampled.len() >= 4);
    let tags = ffmpeg_color_tags_bt709();
    assert!(tags.contains(&"bt709"));
}

#[test]
fn p32_t5_t6_cache_invalidation_and_resource_limits() {
    let k1 = compute_cache_fingerprint(&CacheKeyInput {
        asset_hash: "a1",
        font_hash: "f1",
        effect_hash: "e1",
        engine_version: "3.1.0",
    });
    let k2 = compute_cache_fingerprint(&CacheKeyInput {
        asset_hash: "a2",
        font_hash: "f1",
        effect_hash: "e1",
        engine_version: "3.1.0",
    });
    assert_ne!(k1, k2);

    let limits = ResourceLimits::default();
    assert!(validate_resource_limits(1920, 1080, 60.0, &limits).is_ok());
    assert!(validate_resource_limits(8192, 1080, 60.0, &limits)
        .expect_err("oversized")
        .contains("E_RESOURCE_LIMIT"));
}
