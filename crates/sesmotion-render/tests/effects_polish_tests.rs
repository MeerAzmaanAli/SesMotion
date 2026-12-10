#![allow(missing_docs, clippy::expect_used)]

use sesmotion_render::{
    apply_alpha_mask, apply_clip_rect, composite_with_blend, gaussian_kernel_1d, BlendMode,
    ClipRect, FrameBuffer, MaskMode, Rgba8,
};

fn make_fb(width: u32, height: u32, c: Rgba8) -> FrameBuffer {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..(width * height) {
        rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
    }
    FrameBuffer {
        width,
        height,
        rgba,
    }
}

fn get_px(fb: &FrameBuffer, x: u32, y: u32) -> Rgba8 {
    let idx = ((y * fb.width + x) * 4) as usize;
    Rgba8 {
        r: fb.rgba[idx],
        g: fb.rgba[idx + 1],
        b: fb.rgba[idx + 2],
        a: fb.rgba[idx + 3],
    }
}

fn set_px(fb: &mut FrameBuffer, x: u32, y: u32, c: Rgba8) {
    let idx = ((y * fb.width + x) * 4) as usize;
    fb.rgba[idx] = c.r;
    fb.rgba[idx + 1] = c.g;
    fb.rgba[idx + 2] = c.b;
    fb.rgba[idx + 3] = c.a;
}

#[test]
fn p8_t1_clip_rect_and_alpha_mask() {
    let mut fb = make_fb(10, 10, Rgba8::WHITE);
    apply_clip_rect(
        &mut fb,
        ClipRect {
            x: 2,
            y: 2,
            width: 4,
            height: 4,
        },
    );
    assert_eq!(get_px(&fb, 0, 0), Rgba8::TRANSPARENT);
    assert_eq!(get_px(&fb, 3, 3), Rgba8::WHITE);

    let mut mask = make_fb(10, 10, Rgba8::TRANSPARENT);
    set_px(&mut mask, 3, 3, Rgba8::WHITE);

    let mut alpha_masked = fb.clone();
    apply_alpha_mask(&mut alpha_masked, &mask, MaskMode::Alpha);
    assert_eq!(get_px(&alpha_masked, 3, 3), Rgba8::WHITE);
    assert_eq!(get_px(&alpha_masked, 4, 4), Rgba8::TRANSPARENT);

    let mut inv_masked = fb;
    apply_alpha_mask(&mut inv_masked, &mask, MaskMode::InvertedAlpha);
    assert_eq!(get_px(&inv_masked, 3, 3), Rgba8::TRANSPARENT);
    assert_eq!(get_px(&inv_masked, 4, 4), Rgba8::WHITE);
}

#[test]
fn p8_t2_blend_modes_multiply_screen_overlay() {
    let mid_gray = Rgba8 {
        r: 128,
        g: 128,
        b: 128,
        a: 255,
    };
    let fg = make_fb(4, 4, mid_gray);

    let mut dst_mul = make_fb(4, 4, Rgba8::WHITE);
    composite_with_blend(&mut dst_mul, &fg, BlendMode::Multiply);
    assert_eq!(get_px(&dst_mul, 0, 0), mid_gray);

    let mut dst_scr = make_fb(4, 4, Rgba8::BLACK);
    composite_with_blend(&mut dst_scr, &fg, BlendMode::Screen);
    assert_eq!(get_px(&dst_scr, 0, 0), mid_gray);

    let mut dst_ov = make_fb(
        4,
        4,
        Rgba8 {
            r: 200,
            g: 200,
            b: 200,
            a: 255,
        },
    );
    composite_with_blend(&mut dst_ov, &fg, BlendMode::Overlay);
    let px = get_px(&dst_ov, 0, 0);
    assert!(px.r > 180, "overlay on light bg should brighten: {px:?}");
}

#[test]
fn p8_t4_kernel_cap_keeps_glow_shadow_bounded() {
    let k = gaussian_kernel_1d(100.0);
    assert!(k.len() <= 49, "kernel length should be capped: {}", k.len());
    let sum: f64 = k.iter().sum();
    assert!((sum - 1.0).abs() < 1e-6);
}
