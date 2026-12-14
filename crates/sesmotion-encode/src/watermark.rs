//! Bottom-right `"SESMOTION"` video export watermark.

const LABEL: &[u8] = b"SESMOTION";

/// Returns the 7-row 5-bit bitmap for uppercase ASCII characters used in the watermark.
const fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        b'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        b'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        b'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        _ => [0; 7],
    }
}

/// Composites a semi-transparent `"SESMOTION"` watermark at the bottom-right corner of an RGBA buffer.
pub fn stamp_bottom_right_watermark(width: u32, height: u32, rgba: &mut [u8]) {
    let expected_len = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width < 64 || height < 24 || rgba.len() != expected_len {
        return;
    }

    let scale = (height / 360).clamp(1, 4);
    let glyph_w = 5 * scale;
    let glyph_h = 7 * scale;
    let gap = scale;
    let text_w = (LABEL.len() as u32) * (glyph_w + gap) - gap;
    let pad_x = 6 * scale;
    let pad_y = 4 * scale;
    let box_w = text_w + pad_x * 2;
    let box_h = glyph_h + pad_y * 2;
    let margin = (8 * scale).min(width / 8).min(height / 8);

    if width <= box_w + margin || height <= box_h + margin {
        return;
    }

    let box_x = width - box_w - margin;
    let box_y = height - box_h - margin;

    // Translucent dark backdrop badge for readability over bright or dark scenes.
    for py in box_y..(box_y + box_h) {
        for px in box_x..(box_x + box_w) {
            blend_pixel(rgba, width, px, py, [15, 23, 42], 0.42);
        }
    }

    let start_x = box_x + pad_x;
    let start_y = box_y + pad_y;
    for (idx, &ch) in LABEL.iter().enumerate() {
        let rows = glyph_5x7(ch);
        let gx = start_x + (idx as u32) * (glyph_w + gap);
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(
                                rgba,
                                width,
                                gx + rx * scale + sx,
                                start_y + (ry as u32) * scale + sy,
                                [248, 250, 252],
                                0.78,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[inline]
fn blend_pixel(rgba: &mut [u8], width: u32, x: u32, y: u32, rgb: [u8; 3], alpha: f32) {
    let off = ((y * width + x) * 4) as usize;
    if let Some(dst) = rgba.get_mut(off..off + 4) {
        let inv = 1.0 - alpha;
        dst[0] = (f32::from(dst[0]) * inv + f32::from(rgb[0]) * alpha).round() as u8;
        dst[1] = (f32::from(dst[1]) * inv + f32::from(rgb[1]) * alpha).round() as u8;
        dst[2] = (f32::from(dst[2]) * inv + f32::from(rgb[2]) * alpha).round() as u8;
        dst[3] = 255;
    }
}
