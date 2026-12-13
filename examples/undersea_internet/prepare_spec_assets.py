"""Prepares all exact textures, torn-paper strips, and 14px-sticker cutouts
matching 'Undersea Cables Reel: SesMotion Shot Spec.md'.
"""

import math
import pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ASSETS = pathlib.Path(__file__).resolve().parent / "assets"
RAW = ASSETS / "raw"

KRAFT = (200, 162, 122)     # #C8A27A
PAPER = (241, 230, 211)     # #F1E6D3
INK = (27, 26, 23)          # #1B1A17
CORAL = (232, 85, 61)       # #E8553D
MUSTARD = (242, 182, 50)    # #F2B632
OCEAN = (46, 58, 42)        # #2E3A2A
OCEAN_DOT = (74, 91, 68)    # #4A5B44


def add_grain(arr: np.ndarray, amp=8, seed=7) -> np.ndarray:
    rng = np.random.default_rng(seed)
    noise = rng.integers(-amp, amp + 1, (arr.shape[0], arr.shape[1], 1), dtype=np.int16)
    return np.clip(arr.astype(np.int16) + noise, 0, 255).astype(np.uint8)


def make_backgrounds():
    w, h = 1080, 1920

    # 1. Kraft paper with grain
    kraft_arr = add_grain(np.full((h, w, 3), KRAFT, dtype=np.uint8), amp=10, seed=1)
    Image.fromarray(kraft_arr, "RGB").save(ASSETS / "bg_kraft.png")

    # 2. Kraft paper with ink halftone dots in the four corners (Shot 4)
    im_k4 = Image.fromarray(kraft_arr.copy(), "RGB")
    d = ImageDraw.Draw(im_k4)
    for cx, cy in [(0, 0), (w, 0), (0, h), (w, h)]:
        for y in range(max(0, cy - 380), min(h, cy + 380), 22):
            for x in range(max(0, cx - 380), min(w, cx + 380), 22):
                if math.hypot(x - cx, y - cy) < 360:
                    d.ellipse([x - 4, y - 4, x + 4, y + 4], fill=INK)
    im_k4.save(ASSETS / "bg_kraft_corners.png")

    # 3. Ocean with 14px halftone dots (#2E3A2A + #4A5B44)
    ocean_arr = add_grain(np.full((h, w, 3), OCEAN, dtype=np.uint8), amp=5, seed=2)
    im_o = Image.fromarray(ocean_arr, "RGB")
    do = ImageDraw.Draw(im_o)
    for y in range(0, h, 14):
        off = 7 if (y // 14) % 2 else 0
        for x in range(off, w, 14):
            do.ellipse([x - 2, y - 2, x + 2, y + 2], fill=OCEAN_DOT)
    im_o.save(ASSETS / "bg_olive_halftone.png")

    # 4. Paper with 60px graph grid (ink at 10% opacity)
    paper_arr = add_grain(np.full((h, w, 3), PAPER, dtype=np.uint8), amp=6, seed=3)
    im_g = Image.fromarray(paper_arr, "RGB").convert("RGBA")
    grid_ov = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    dg = ImageDraw.Draw(grid_ov)
    for x in range(0, w, 60):
        dg.line([(x, 0), (x, h)], fill=(*INK, 26), width=2)
    for y in range(0, h, 60):
        dg.line([(0, y), (w, y)], fill=(*INK, 26), width=2)
    Image.alpha_composite(im_g, grid_ov).convert("RGB").save(ASSETS / "bg_graph.png")

    # 5. Flat mustard with ink halftone at 8% opacity in corners (Shot 8)
    m_arr = add_grain(np.full((h, w, 3), MUSTARD, dtype=np.uint8), amp=5, seed=4)
    im_m = Image.fromarray(m_arr, "RGB").convert("RGBA")
    ov = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    dm = ImageDraw.Draw(ov)
    for cx, cy in [(0, 0), (w, 0), (0, h), (w, h)]:
        for y in range(max(0, cy - 380), min(h, cy + 380), 22):
            for x in range(max(0, cx - 380), min(w, cx + 380), 22):
                if math.hypot(x - cx, y - cy) < 360:
                    dm.ellipse([x - 4, y - 4, x + 4, y + 4], fill=(*INK, 20))
    Image.alpha_composite(im_m, ov).convert("RGB").save(ASSETS / "bg_mustard_corners.png")

    # 6. Flat coral with ink halftone at 10% opacity in corners (Shot 13)
    c_arr = add_grain(np.full((h, w, 3), CORAL, dtype=np.uint8), amp=5, seed=5)
    im_c = Image.fromarray(c_arr, "RGB").convert("RGBA")
    ovc = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    dc = ImageDraw.Draw(ovc)
    for cx, cy in [(0, 0), (w, 0), (0, h), (w, h)]:
        for y in range(max(0, cy - 380), min(h, cy + 380), 22):
            for x in range(max(0, cx - 380), min(w, cx + 380), 22):
                if math.hypot(x - cx, y - cy) < 360:
                    dc.ellipse([x - 4, y - 4, x + 4, y + 4], fill=(*INK, 26))
    Image.alpha_composite(im_c, ovc).convert("RGB").save(ASSETS / "bg_coral_corners.png")


def strip_blue(img: Image.Image) -> Image.Image:
    arr = np.array(img.convert("RGBA"), dtype=np.int16)
    r, g, b, a = arr[:, :, 0], arr[:, :, 1], arr[:, :, 2], arr[:, :, 3]
    blue_mask = (b > r + 12) & (b >= g) & (a > 20)
    lum = 0.3 * r + 0.5 * g + 0.2 * b
    arr[blue_mask, 0] = np.clip(lum[blue_mask] * 0.40 + 22, 0, 255)
    arr[blue_mask, 1] = np.clip(lum[blue_mask] * 0.52 + 26, 0, 255)
    arr[blue_mask, 2] = np.clip(lum[blue_mask] * 0.34 + 18, 0, 255)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def add_sticker(src: Image.Image, pad=40, outline_px=14) -> Image.Image:
    """Section 2 STICKER: 14px paper-white outline, drop shadow (10,14)px, blur 18px, ink 35%."""
    src = src.convert("RGBA")
    w, h = src.size
    canvas = Image.new("RGBA", (w + pad * 2, h + pad * 2), (0, 0, 0, 0))
    alpha = src.split()[3]
    outline_mask = alpha.filter(ImageFilter.MaxFilter(outline_px * 2 + 1))

    outline_layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    outline_layer.paste(Image.new("RGBA", src.size, (*PAPER, 255)), (pad, pad), outline_mask)

    shadow = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    shadow.paste(Image.new("RGBA", src.size, (*INK, 89)), (pad + 10, pad + 14), outline_mask)
    shadow = shadow.filter(ImageFilter.GaussianBlur(18))

    out = Image.alpha_composite(shadow, outline_layer)
    out.paste(src, (pad, pad), src)
    return out


def make_torn_strips_and_custom_assets():
    rng = np.random.default_rng(11)

    # 1. Torn-paper sky strip (y 0..20% -> 1080x390)
    sky = Image.new("RGBA", (1080, 410), (0, 0, 0, 0))
    pts = [(0, 0), (1080, 0)]
    for x in range(1080, -1, -24):
        pts.append((x, 365 + int(rng.integers(-14, 15))))
    ImageDraw.Draw(sky).polygon(pts, fill=(*PAPER, 255))
    sky.save(ASSETS / "sky_torn_strip.png")

    # 2. Torn kraft seafloor strip (120% width -> 1300x240)
    sf = Image.new("RGBA", (1300, 240), (0, 0, 0, 0))
    pts = []
    for x in range(0, 1301, 24):
        pts.append((x, 28 + int(rng.integers(-12, 13))))
    pts.extend([(1300, 240), (0, 240)])
    ImageDraw.Draw(sf).polygon(pts, fill=(*KRAFT, 255))
    sf.save(ASSETS / "kraft_seafloor.png")

    # 3. Ocean block with torn top edge (1080x1080)
    ob = Image.new("RGBA", (1080, 1080), (0, 0, 0, 0))
    pts = []
    for x in range(0, 1081, 24):
        pts.append((x, 28 + int(rng.integers(-14, 15))))
    pts.extend([(1080, 1080), (0, 1080)])
    do = ImageDraw.Draw(ob)
    do.polygon(pts, fill=(*OCEAN, 255))
    for y in range(40, 1080, 14):
        off = 7 if (y // 14) % 2 else 0
        for x in range(off, 1080, 14):
            do.ellipse([x - 2, y - 2, x + 2, y + 2], fill=(*OCEAN_DOT, 255))
    ob.save(ASSETS / "ocean_torn_block.png")

    # 4. PAPER_SWIPE kraft strip with torn left edge (1404x1920)
    sw = Image.new("RGBA", (1404, 1920), (0, 0, 0, 0))
    pts = []
    for y in range(0, 1921, 28):
        pts.append((32 + int(rng.integers(-18, 19)), y))
    pts.extend([(1404, 1920), (1404, 0)])
    ImageDraw.Draw(sw).polygon(pts, fill=(*KRAFT, 255))
    sw.save(ASSETS / "kraft_swipe_strip.png")

    # 5. Kraft corner triangle (440x440)
    tri = Image.new("RGBA", (440, 440), (0, 0, 0, 0))
    ImageDraw.Draw(tri).polygon([(0, 0), (440, 0), (0, 440)], fill=(*KRAFT, 255))
    tri.save(ASSETS / "kraft_triangle.png")

    # 6. India map scrap (stylized peninsula on kraft/paper)
    im_in = Image.new("RGBA", (620, 680), (0, 0, 0, 0))
    di = ImageDraw.Draw(im_in)
    india_poly = [
        (260, 40), (340, 70), (360, 150), (470, 190), (540, 175), (565, 225),
        (490, 275), (420, 290), (390, 385), (330, 480), (295, 620), (255, 580),
        (210, 460), (185, 360), (120, 280), (165, 220), (215, 160), (230, 85),
    ]
    di.polygon(india_poly, fill=(*PAPER, 255), outline=(*INK, 255), width=6)
    di.ellipse([195, 385, 219, 409], fill=(*CORAL, 255))  # Mumbai dot
    add_sticker(im_in).save(ASSETS / "india_map.png")

    # 7. Fishing trawler cutout
    im_tr = Image.new("RGBA", (500, 320), (0, 0, 0, 0))
    dt = ImageDraw.Draw(im_tr)
    dt.polygon([(60, 200), (440, 200), (390, 270), (100, 270)], fill=(*INK, 255))
    dt.rectangle([150, 125, 280, 200], fill=(*PAPER, 255), outline=(*INK, 255), width=5)
    dt.rectangle([210, 80, 235, 125], fill=(*CORAL, 255), outline=(*INK, 255), width=4)
    dt.line([(330, 200), (380, 60)], fill=(*INK, 255), width=8)
    add_sticker(im_tr).save(ASSETS / "trawler.png")

    # 8. Fishing net cutout
    im_net = Image.new("RGBA", (400, 420), (0, 0, 0, 0))
    dn = ImageDraw.Draw(im_net)
    for i in range(0, 360, 40):
        dn.line([(40 + i, 40), (80 + i // 2, 370)], fill=(*INK, 255), width=5)
        dn.line([(40, 40 + i), (360 - i // 4, 60 + i)], fill=(*INK, 255), width=5)
    add_sticker(im_net, pad=30, outline_px=10).save(ASSETS / "fishing_net.png")

    # 9. Splice sleeve joining two cable ends
    im_sp = Image.new("RGBA", (460, 220), (0, 0, 0, 0))
    ds = ImageDraw.Draw(im_sp)
    ds.line([(20, 110), (130, 110)], fill=(*CORAL, 255), width=22)
    ds.line([(330, 110), (440, 110)], fill=(*CORAL, 255), width=22)
    ds.rounded_rectangle([120, 65, 340, 155], radius=22, fill=(*MUSTARD, 255), outline=(*INK, 255), width=7)
    ds.line([(160, 85), (160, 135)], fill=(*INK, 255), width=5)
    ds.line([(300, 85), (300, 135)], fill=(*INK, 255), width=5)
    add_sticker(im_sp).save(ASSETS / "splice_sleeve.png")

    # 10. Phone with blank screen (Shot 13)
    im_ph = Image.new("RGBA", (420, 760), (0, 0, 0, 0))
    dp = ImageDraw.Draw(im_ph)
    dp.rounded_rectangle([30, 30, 390, 730], radius=52, fill=(*INK, 255))
    dp.rounded_rectangle([54, 68, 366, 692], radius=34, fill=(*PAPER, 255))
    dp.rounded_rectangle([165, 44, 255, 58], radius=7, fill=(60, 58, 52, 255))
    add_sticker(im_ph).save(ASSETS / "phone_blank.png")

    # 11. Phone showing a reel (Shot 3)
    im_pr = im_ph.copy()
    dpr = ImageDraw.Draw(im_pr)
    dpr.rounded_rectangle([84, 150, 336, 560], radius=20, fill=(*CORAL, 255))
    dpr.polygon([(185, 310), (185, 400), (265, 355)], fill=(*PAPER, 255))
    add_sticker(im_pr).save(ASSETS / "phone_show_reel.png")


def reprocess_stickers():
    mapping = {
        "cloud_raw.png": "cloud_cutout.png",
        "globe_raw.png": "globe_warm.png",
        "pin_raw.png": "map_pin.png",
        "anchor_raw.png": "anchor.png",
        "shark_raw.png": "shark.png",
        "ship_raw.png": "cable_ship.png",
        "earth_raw.png": "cracked_earth.png",
        "phone_call_raw.png": "call_bubble.png",
        "folder_raw.png": "paper_folder.png",
        "world_map_raw.png": "world_map.png",
    }
    for src_name, dst_name in mapping.items():
        p = RAW / src_name
        if p.exists():
            im = strip_blue(Image.open(p))
            add_sticker(im, pad=40, outline_px=14).save(ASSETS / dst_name)


def main():
    make_backgrounds()
    make_torn_strips_and_custom_assets()
    reprocess_stickers()
    print("Prepared all Shot Spec assets in", ASSETS)


if __name__ == "__main__":
    main()
