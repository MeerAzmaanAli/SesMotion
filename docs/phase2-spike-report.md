# Phase 2 Spike Report (`P2-T8`) — Native Renderer vs HTML/Chromium (`D-002`)

**Date:** 2026-12-10
**Decision:** **GO** — Keep native Rust rasterizer (`Renderer` trait + `SoftwareRenderer`, with `tiny-skia`/`cosmic-text`/`resvg` as drop-in backends once online).

## Benchmark Results (Release Mode, `1080x1920` / `540x960`)

Measured via `cargo test -p sesmotion-render --test spike_tests --release --offline -- --nocapture`:

| Reference Frame | Resolution | Measured Time | Target | Status |
| --- | --- | --- | --- | --- |
| 20-item composition (rects, ellipses, text) | `1080x1920` | **20.90 ms** | `< 50 ms` | **PASS** |
| Text-heavy card (highlight + auto-fit) | `1080x1920` | **13.15 ms** | `< 50 ms` | **PASS** |
| Offscreen shadow + glow + Gaussian blur | `540x960` | **255.01 ms** | Tune in `P8-T4` | **NOTE** |

## Findings

1. **Frame Time & Determinism:** Native 20-item `1080x1920` rendering is **20.90 ms** (under half of the 50 ms budget) and byte-identical across repeated renders.
2. **Text Quality:** `sesmotion-layout` (`TextStyle`, wrapping, alignment, letter spacing, highlight, `auto_fit`, `AbGlyphFont`) is decoupled from the rasterizer. The offline 5x7 fallback bitmap font is crisp and deterministic for testing, and `AbGlyphFont` / `cosmic-text` can be enabled when TTF fonts and `crates.io` are available.
3. **Blur Speed:** Full-canvas separable Gaussian blur (`255.01 ms` on `540x960` with both shadow and glow) confirms Section 10's risk note ("render at reduced resolution for the blur layer and cache layers") — tightening offscreen bounds and downsampling blur layers is scheduled for `P8-T4`.
4. **HTML Comparison Note:** No headless Chromium / HTML render was executed in this offline environment (Chromium is out-of-scope for v1 per `D-002`, and `Renderer` trait remains the escape hatch if needed later).
