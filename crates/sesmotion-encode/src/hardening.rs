//! Phase 32 Images, Video, Audio, and Export Hardening (`P32-T1`..`P32-T6`).

/// Supported image container formats (`P32-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormatKind {
    /// PNG / APNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// WebP.
    WebP,
}

/// Validates image magic bytes and resource limits (`P32-T1`, `P32-T6`).
///
/// # Errors
/// Returns `E_IMAGE_CORRUPT` on empty/unrecognized bytes or `E_RESOURCE_LIMIT` if `bytes.len() > max_bytes`.
pub fn validate_image_bytes(bytes: &[u8], max_bytes: usize) -> Result<ImageFormatKind, String> {
    if bytes.len() > max_bytes {
        return Err(format!(
            "E_RESOURCE_LIMIT: image size {} exceeds max {} bytes",
            bytes.len(),
            max_bytes
        ));
    }
    if bytes.len() < 4 {
        return Err("E_IMAGE_CORRUPT: file too short".to_owned());
    }
    if bytes.starts_with(b"\x89PNG") {
        Ok(ImageFormatKind::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok(ImageFormatKind::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Ok(ImageFormatKind::Gif)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok(ImageFormatKind::WebP)
    } else {
        Err("E_IMAGE_CORRUPT: unrecognized image signature".to_owned())
    }
}

/// Normalizes odd video dimensions to even dimensions for `yuv420p` H.264 encoding (`P32-T2`).
#[must_use]
pub fn normalize_even_dimensions(width: u32, height: u32) -> (u32, u32) {
    let w = (width.max(2) + 1) & !1;
    let h = (height.max(2) + 1) & !1;
    (w, h)
}

/// Linearly resamples mono f32 audio from `src_hz` to `dst_hz` (`P32-T3`).
#[must_use]
pub fn resample_linear_mono(samples: &[f32], src_hz: u32, dst_hz: u32) -> Vec<f32> {
    if samples.is_empty() || src_hz == 0 || dst_hz == 0 {
        return Vec::new();
    }
    if src_hz == dst_hz {
        return samples.to_vec();
    }
    let ratio = f64::from(src_hz) / f64::from(dst_hz);
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    (0..out_len)
        .map(|i| {
            let pos = (i as f64) * ratio;
            let idx = (pos.floor() as usize).min(samples.len() - 1);
            let next = (idx + 1).min(samples.len() - 1);
            let frac = (pos - (idx as f64)) as f32;
            samples[idx] + (samples[next] - samples[idx]) * frac
        })
        .collect()
}

/// Returns standard BT.709 FFmpeg color-tag flags (`P32-T4`).
#[must_use]
pub fn ffmpeg_color_tags_bt709() -> &'static [&'static str] {
    &[
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
    ]
}

/// Inputs contributing to frame-cache invalidation (`P32-T5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKeyInput<'a> {
    /// Asset content hash.
    pub asset_hash: &'a str,
    /// Font hash.
    pub font_hash: &'a str,
    /// Effect stack hash.
    pub effect_hash: &'a str,
    /// Engine version.
    pub engine_version: &'a str,
}

/// Computes a deterministic 64-bit cache fingerprint that invalidates on any input change (`P32-T5`).
#[must_use]
pub fn compute_cache_fingerprint(input: &CacheKeyInput<'_>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [
        input.asset_hash,
        input.font_hash,
        input.effect_hash,
        input.engine_version,
    ] {
        for b in part.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h ^= 0xFF;
    }
    h
}

/// Resource limits for hostile or oversized inputs (`P32-T6`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResourceLimits {
    /// Maximum canvas width in pixels.
    pub max_width: u32,
    /// Maximum canvas height in pixels.
    pub max_height: u32,
    /// Maximum duration in seconds.
    pub max_duration_s: f64,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_width: 4096,
            max_height: 4096,
            max_duration_s: 600.0,
        }
    }
}

/// Validates canvas dimensions and duration against [`ResourceLimits`] (`P32-T6`).
///
/// # Errors
/// Returns `E_RESOURCE_LIMIT` if any limit is exceeded.
pub fn validate_resource_limits(
    width: u32,
    height: u32,
    duration_s: f64,
    limits: &ResourceLimits,
) -> Result<(), String> {
    if width > limits.max_width || height > limits.max_height {
        return Err(format!(
            "E_RESOURCE_LIMIT: {width}x{height} exceeds max {}x{}",
            limits.max_width, limits.max_height
        ));
    }
    if duration_s > limits.max_duration_s {
        return Err(format!(
            "E_RESOURCE_LIMIT: duration {duration_s:.1}s exceeds max {:.1}s",
            limits.max_duration_s
        ));
    }
    Ok(())
}
