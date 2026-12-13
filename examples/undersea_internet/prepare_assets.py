"""Prepares textured backgrounds, no-blue color-graded sticker cutouts,
and custom editorial props for 'Your internet lives at the bottom of the ocean'.
"""

import pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ASSETS = pathlib.Path(__file__).resolve().parent / "assets"
RAW = ASSETS / "raw"
FONTS = pathlib.Path(__file__).resolve().parent.parent.parent / "assets" / "fonts"


def make_backgrounds():
    rng = np.random.default_rng(7)
    w, h = 1080, 1920

    # 1. Kraft paper + grain
    noise = rng.integers(-10, 11, (h, w, 1), dtype=np.int16)
    base = np.full((h, w, 3), [200, 169, 126], dtype=np.int16)
    kraft = np.clip(base + noise, 0, 255).astype(np.uint8)
    Image.fromarray(kraft, "RGB").save(ASSETS / "bg_kraft.png")

    # 2. Off-white graph grid
    base = np.full((h, w, 3), [247, 242, 232], dtype=np.int16)
    graph = np.clip(base + noise // 2, 0, 255).astype(np.uint8)
    img = Image.fromarray(graph, "RGB")
    draw = ImageDraw.Draw(img)
    for x in range(0, w, 60):
        draw.line([(x, 0), (x, h)], fill=(223, 216, 200), width=2)
    for y in range(0, h, 60):
        draw.line([(0, y), (w, y)], fill=(223, 216, 200), width=2)
    img.save(ASSETS / "bg_graph.png")

    # 3. Dark olive-green halftone
    olive = Image.new("RGB", (w, h), (36, 51, 38))
    draw = ImageDraw.Draw(olive)
    for y in range(0, h, 28):
        off = 14 if (y // 28) % 2 else 0
        for x in range(off, w, 28):
            draw.ellipse([x - 5, y - 5, x + 5, y + 5], fill=(24, 34, 25))
    olive.save(ASSETS / "bg_olive_halftone.png")

    # 4. Off-white halftone/grain
    offw = np.clip(np.full((h, w, 3), [247, 242, 232], dtype=np.int16) + noise // 2, 0, 255).astype(np.uint8)
    img_o = Image.fromarray(offw, "RGB")
    draw_o = ImageDraw.Draw(img_o)
    for y in range(0, h, 36):
        for x in range(0, w, 36):
            draw_o.ellipse([x - 3, y - 3, x + 3, y + 3], fill=(224, 217, 204))
    img_o.save(ASSETS / "bg_offwhite_grain.png")


def strip_blue(img: Image.Image) -> Image.Image:
    """Remaps any blue/teal-dominant pixels into warm olive/charcoal/mustard."""
    arr = np.array(img.convert("RGBA"), dtype=np.int16)
    r, g, b, a = arr[:, :, 0], arr[:, :, 1], arr[:, :, 2], arr[:, :, 3]
    blue_mask = (b > r + 15) & (b >= g) & (a > 20)
    # Map blue-ish tones to dark olive-green / warm slate
    lum = (0.3 * r + 0.5 * g + 0.2 * b)
    arr[blue_mask, 0] = np.clip(lum[blue_mask] * 0.45 + 20, 0, 255)
    arr[blue_mask, 1] = np.clip(lum[blue_mask] * 0.55 + 24, 0, 255)
    arr[blue_mask, 2] = np.clip(lum[blue_mask] * 0.35 + 16, 0, 255)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def add_sticker_outline(src: Image.Image, pad=28, border=12) -> Image.Image:
    """Adds a thick off-white sticker border and soft drop shadow around a transparent cutout."""
    src = src.convert("RGBA")
    w, h = src.size
    canvas = Image.new("RGBA", (w + pad * 2, h + pad * 2), (0, 0, 0, 0))

    alpha = src.split()[3]
    # Dilate alpha for sticker outline
    outline_mask = alpha.filter(ImageFilter.MaxFilter(border * 2 + 1))
    outline_full = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    white_fill = Image.new("RGBA", src.size, (247, 242, 232, 255))
    outline_full.paste(white_fill, (pad, pad), outline_mask)

    # Soft drop shadow
    shadow = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    dark_fill = Image.new("RGBA", src.size, (23, 22, 20, 95))
    shadow.paste(dark_fill, (pad + 8, pad + 12), outline_mask)
    shadow = shadow.filter(ImageFilter.GaussianBlur(8))

    out = Image.alpha_composite(shadow, outline_full)
    out.paste(src, (pad, pad), src)
    return out


def make_custom_cutouts():
    # 1. Submarine cable cross-section
    s = 420
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    cx, cy = s // 2, s // 2
    layers = [
        (175, (23, 22, 20, 255)),      # outer black sheath
        (145, (140, 108, 70, 255)),    # steel armor
        (115, (229, 169, 59, 255)),    # mustard copper/insulation
        (75, (247, 242, 232, 255)),    # inner buffer
        (42, (230, 59, 46, 255)),      # coral fiber core
    ]
    for rad, col in layers:
        d.ellipse([cx - rad, cy - rad, cx + rad, cy + rad], fill=col)
    add_sticker_outline(im).save(ASSETS / "cable_cross.png")

    # 2. Garden hose coil
    im = Image.new("RGBA", (460, 420), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for k, (rad, col) in enumerate([(155, (52, 74, 48, 255)), (120, (74, 102, 66, 255)), (85, (52, 74, 48, 255))]):
        d.ellipse([230 - rad, 210 - rad, 230 + rad, 210 + rad], outline=col, width=26)
    d.rectangle([280, 290, 390, 325], fill=(229, 169, 59, 255))
    add_sticker_outline(im).save(ASSETS / "garden_hose.png")

    # 3. Gateway of India arch cutout
    im = Image.new("RGBA", (480, 420), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    sand = (206, 162, 108, 255)
    ink = (23, 22, 20, 255)
    d.rectangle([70, 150, 410, 360], fill=sand, outline=ink, width=5)
    d.rectangle([50, 125, 430, 155], fill=(180, 136, 86, 255), outline=ink, width=5)
    d.pieslice([175, 195, 305, 330], 180, 360, fill=(36, 51, 38, 255))
    d.rectangle([175, 260, 305, 360], fill=(36, 51, 38, 255))
    for tx in [75, 190, 290, 385]:
        d.rectangle([tx, 85, tx + 22, 125], fill=sand, outline=ink, width=4)
    add_sticker_outline(im).save(ASSETS / "gateway_india.png")

    # 4. "NOT THE SHARK" coral stamp
    im = Image.new("RGBA", (520, 180), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([12, 12, 508, 168], radius=16, outline=(230, 59, 46, 255), width=12)
    font = ImageFont.truetype(str(FONTS / "Outfit-Bold.ttf"), 52)
    d.text((260, 90), "NOT THE SHARK", fill=(230, 59, 46, 255), font=font, anchor="mm")
    im.save(ASSETS / "stamp_not_shark.png")

    # 5. Tape strip & newspaper clipping
    tape = Image.new("RGBA", (240, 70), (214, 178, 120, 220))
    tape.save(ASSETS / "tape_strip.png")

    clip = Image.new("RGBA", (420, 260), (238, 231, 216, 255))
    dc = ImageDraw.Draw(clip)
    dc.rectangle([20, 20, 400, 52], fill=(23, 22, 20, 255))
    for y in range(72, 235, 24):
        dc.rectangle([24, y, 390, y + 10], fill=(160, 152, 140, 255))
    add_sticker_outline(clip, pad=12, border=4).save(ASSETS / "newspaper_clip.png")


def process_raw_assets():
    mapping = {
        "cloud_raw.png": "cloud_cutout.png",
        "globe_raw.png": "globe_warm.png",
        "pin_raw.png": "map_pin.png",
        "door_raw.png": "door_cutout.png",
        "anchor_raw.png": "anchor.png",
        "shark_raw.png": "shark.png",
        "ship_raw.png": "cable_ship.png",
        "hook_raw.png": "hook.png",
        "phone_raw.png": "phone_reel.png",
        "earth_raw.png": "cracked_earth.png",
    }
    for src_name, dst_name in mapping.items():
        im = Image.open(RAW / src_name)
        im = strip_blue(im)
        sticker = add_sticker_outline(im, pad=28, border=12)
        sticker.save(ASSETS / dst_name)


def main():
    make_backgrounds()
    make_custom_cutouts()
    process_raw_assets()
    print("Prepared all backgrounds and sticker-outlined cutouts in", ASSETS)


if __name__ == "__main__":
    main()
