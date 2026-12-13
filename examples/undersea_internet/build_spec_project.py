"""Builds 'Undersea Cables Reel' (1080x1920, 30fps, 37.0s) strictly following
`Undersea Cables Reel SesMotion Shot Spec.md` using `sesmotion.exe` CLI calls.
"""

import json
import math
import pathlib
import random
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
PROJ = HERE / "ocean_internet_spec.ses.json"
ASSETS = HERE / "assets"

KRAFT = "#C8A27A"
PAPER = "#F1E6D3"
INK = "#1B1A17"
INK_80 = "#1B1A17CC"
CORAL = "#E8553D"
MUSTARD = "#F2B632"
OCEAN = "#2E3A2A"
HEAD_FONT = "BigShoulders-Bold"
MARKER_FONT = "NothingYouCouldDo"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "track": {
            "prop": prop,
            "keyframes": [{"t": round(t, 3), "value": v, "ease": ease} for t, v in points],
        }
    }


def add(item_id, item_type, props, z=0, parent=None, anims=None):
    cmd = {"cmd": "add", "id": item_id, "type": item_type, "z": z, "props": props}
    if parent:
        cmd["parent"] = parent
    if anims:
        cmd["anims"] = anims
    return cmd


def pop_anim(at=0.0, d=0.30):
    return {"preset": "scale_pop", "at": round(at, 3), "dur": d, "ease": "out_back"}


def slide_anim(side, x_end, y_end, rot_end, at=0.0, d=0.35, w_pct=50.0):
    off = w_pct + 50.0
    if side == "left":
        x0, y0, r0 = f"{-off * 0.5:.1f}%", f"{y_end}%", rot_end - 8.0
    elif side == "right":
        x0, y0, r0 = f"{100.0 + off * 0.5:.1f}%", f"{y_end}%", rot_end + 8.0
    elif side == "top":
        x0, y0, r0 = f"{x_end}%", "-25%", rot_end - 8.0
    else:  # bottom
        x0, y0, r0 = f"{x_end}%", "120%", rot_end + 8.0
    return [
        kf("x", [(at, x0), (at + d, f"{x_end}%")], "out_cubic"),
        kf("y", [(at, y0), (at + d, f"{y_end}%")], "out_cubic"),
        kf("rotation", [(at, r0), (at + d, rot_end)], "out_cubic"),
    ]


def stamp_anim(at=0.0, cx_pct=50.0):
    return [
        kf("opacity", [(0.0, 0.0), (at, 0.0), (at + 0.05, 1.0)], "linear"),
        kf("scale", [(at, 1.5), (at + 0.18, 1.0)], "out_cubic"),
        kf("x", [
            (at + 0.18, f"{cx_pct}%"),
            (at + 0.21, f"{cx_pct - 0.55:.2f}%"),
            (at + 0.24, f"{cx_pct + 0.55:.2f}%"),
            (at + 0.27, f"{cx_pct - 0.35:.2f}%"),
            (at + 0.30, f"{cx_pct}%"),
        ], "linear"),
    ]


def bob_y(cy_pct, amp, period, dur, start_t=0.0):
    pts = []
    steps = max(4, int((dur - start_t) / 0.15))
    for i in range(steps + 1):
        t = min(dur, start_t + i * (dur - start_t) / steps)
        y = cy_pct + amp * math.sin(2.0 * math.pi * (t - start_t) / period)
        pts.append((t, f"{y:.2f}%"))
    return kf("y", pts, "linear")


def boil_l1(cx, cy, rot, dur, seed=1):
    rng = random.Random(seed)
    px, py, pr = [], [], []
    steps = max(2, int(dur / 0.10))
    for i in range(steps + 1):
        t = min(dur, i * 0.10)
        px.append((t, f"{cx + rng.uniform(-0.14, 0.14):.2f}%"))
        py.append((t, f"{cy + rng.uniform(-0.08, 0.08):.2f}%"))
        pr.append((t, round(rot + rng.uniform(-0.6, 0.6), 2)))
    return [kf("x", px, "linear"), kf("y", py, "linear"), kf("rotation", pr, "linear")]


def add_caption(sid, dur, text):
    return [
        add(f"{sid}_cap_bg", "rect", {
            "x": "50%", "y": "78%", "width": "84%", "height": "10.0%",
            "fill": INK_80, "corner_radius": 14.0
        }, z=10),
        add(f"{sid}_cap_txt", "text", {
            "x": "50%", "y": "78%", "width": "80%", "height": "9.0%",
            "text": text, "size": 46.0, "font": HEAD_FONT, "weight": 700,
            "fill": PAPER, "align": "center"
        }, z=11, anims=[{"preset": "per_word", "at": 0.05, "dur": max(0.4, dur - 0.25), "ease": "linear"}]),
    ]


def add_paper_swipe(sid, dur):
    return [
        add(f"{sid}_swipe", "image", {
            "x": "165%", "y": "50%", "width": "130%", "height": "100%",
            "src": (ASSETS / "kraft_swipe_strip.png").as_posix(), "fit": "cover"
        }, z=20, anims=[
            kf("x", [(max(0.0, dur - 0.18), "165%"), (dur, "35%")], "in_out_cubic")
        ])
    ]


def build_shots():
    shots = []

    # Shot 1: 0.0 - 2.4s (dur 2.4s)
    d = 2.4
    s1 = [
        add("s1_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_kraft.png").as_posix(), "fit": "cover"}, z=0),
        add("s1_cloud", "image", {"x": "50%", "y": "40%", "width": "64%", "height": "36%", "rotation": -3.0, "src": (ASSETS / "cloud_cutout.png").as_posix(), "fit": "contain"}, z=2,
            anims=[pop_anim(0.0, 0.30), bob_y(40.0, 0.8, 1.2, d, 0.30)]),
        add("s1_tape", "image", {"x": "31%", "y": "27%", "width": "24%", "height": "7%", "rotation": -28.0, "src": (ASSETS / "tape_strip.png").as_posix(), "fit": "contain"}, z=3,
            anims=slide_anim("left", 31.0, 27.0, -28.0, 0.15, 0.35, 24.0)),
        add("s1_hl", "rect", {"x": "50%", "y": "14%", "width": "38%", "height": "7%", "fill": MUSTARD, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.35, "dur": 0.25, "ease": "out_cubic"}]),
        add("s1_head", "text", {"x": "50%", "y": "14%", "width": "84%", "height": "10%", "text": "THE CLOUD?", "size": 136.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.0, "dur": 0.30, "ease": "out_back"}]),
        add("s1_lie", "text", {"x": "70%", "y": "55%", "width": "44%", "height": "12%", "rotation": 12.0, "text": "LIE", "size": 170.0, "font": MARKER_FONT, "fill": CORAL, "align": "center"}, z=6,
            anims=stamp_anim(1.70, 70.0)),
    ] + add_caption("s1", d, "The cloud? It's a lie.")
    shots.append(("intro", d, "cut", 0.0, s1))

    # Shot 2: 2.4 - 5.0s (dur 2.6s) — MATCH_CUT from Shot 1
    d = 2.6
    s2 = [
        add("s2_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_olive_halftone.png").as_posix(), "fit": "cover"}, z=0),
        add("s2_sky", "image", {"x": "50%", "y": "10%", "width": "100%", "height": "21%", "src": (ASSETS / "sky_torn_strip.png").as_posix(), "fit": "cover"}, z=1),
        add("s2_cloud", "image", {"x": "50%", "y": "40%", "width": "64%", "height": "36%", "rotation": -3.0, "src": (ASSETS / "cloud_cutout.png").as_posix(), "fit": "contain"}, z=2,
            anims=[
                kf("y", [(0.0, "40%"), (0.20, "40%"), (2.0, "66%"), (d, "65.5%")], "in_out_cubic"),
                kf("width", [(0.0, "64%"), (0.20, "64%"), (2.0, "50%")], "in_out_cubic"),
                kf("height", [(0.0, "36%"), (0.20, "36%"), (2.0, "28%")], "in_out_cubic"),
                kf("rotation", [(0.0, -3.0), (0.20, -3.0), (2.0, 7.0)], "in_out_cubic"),
            ]),
    ]
    for bi, (bx, bw, bdur) in enumerate([(28, 4.5, 1.6), (36, 6.0, 1.8), (44, 5.0, 2.0), (56, 7.5, 1.7), (64, 5.5, 2.1), (72, 6.5, 1.9)]):
        st = 0.40 + bi * 0.15
        et = min(d, st + bdur)
        s2.append(add(f"s2_bub_{bi}", "ellipse", {
            "x": f"{bx}%", "y": "78%", "width": f"{bw}%", "height": f"{bw * 0.56:.2f}%",
            "fill": PAPER, "stroke": INK, "stroke_width": 4.0
        }, z=1, anims=[
            kf("y", [(0.0, "78%"), (st, "78%"), (et, "24%")], "linear"),
            kf("x", [(st, f"{bx}%"), ((st + et) * 0.5, f"{bx + (1.5 if bi % 2 == 0 else -1.5)}%"), (et, f"{bx}%")], "in_out_cubic"),
        ]))
    s2 += [
        add("s2_floor", "image", {"x": "50%", "y": "94%", "width": "120%", "height": "12%", "src": (ASSETS / "kraft_seafloor.png").as_posix(), "fit": "cover"}, z=2,
            anims=slide_anim("bottom", 50.0, 94.0, 0.0, 0.50, 0.35, 120.0)),
        add("s2_hl", "rect", {"x": "50%", "y": "9%", "width": "42%", "height": "5.5%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 1.10, "dur": 0.25, "ease": "out_cubic"}]),
        add("s2_head", "text", {"x": "50%", "y": "12%", "width": "86%", "height": "12%", "text": "AT THE BOTTOM\nOF THE OCEAN", "size": 94.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.30, "dur": 0.80, "ease": "out_back"}]),
    ] + add_paper_swipe("s2", d) + add_caption("s2", d, "Your internet is sitting at the bottom of the ocean.")
    shots.append(("s02_ocean", d, "cut", 0.0, s2))

    # Shot 3: 5.0 - 8.0s (dur 3.0s)
    d = 3.0
    s3 = [
        add("s3_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_graph.png").as_posix(), "fit": "cover"}, z=0),
        add("s3_ocean", "image", {"x": "50%", "y": "72.5%", "width": "100%", "height": "55%", "src": (ASSETS / "ocean_torn_block.png").as_posix(), "fit": "cover"}, z=1,
            anims=slide_anim("bottom", 50.0, 72.5, 0.0, 0.0, 0.30, 100.0)),
        add("s3_i1", "image", {"x": "22%", "y": "30%", "width": "26%", "height": "18%", "rotation": -6.0, "src": (ASSETS / "phone_show_reel.png").as_posix(), "fit": "contain"}, z=2, anims=[pop_anim(0.15, 0.30)]),
        add("s3_i2", "image", {"x": "50%", "y": "26%", "width": "26%", "height": "15%", "rotation": 4.0, "src": (ASSETS / "call_bubble.png").as_posix(), "fit": "contain"}, z=2, anims=[pop_anim(0.45, 0.30)]),
        add("s3_i3", "image", {"x": "78%", "y": "31%", "width": "26%", "height": "15%", "rotation": -3.0, "src": (ASSETS / "paper_folder.png").as_posix(), "fit": "contain"}, z=2, anims=[pop_anim(0.75, 0.30)]),
    ]
    for idx, (lx, lbl, at_t) in enumerate([(22, "REELS", 0.50), (50, "CALLS", 0.80), (78, "BACKUPS", 1.10)]):
        s3.append(add(f"s3_lhl_{idx}", "rect", {"x": f"{lx}%", "y": "41%", "width": "22%", "height": "4.2%", "fill": MUSTARD, "corner_radius": 4.0}, z=3,
                      anims=[{"preset": "wipe", "at": at_t, "dur": 0.25, "ease": "out_cubic"}]))
        s3.append(add(f"s3_lbl_{idx}", "text", {"x": f"{lx}%", "y": "41%", "width": "24%", "height": "4.5%", "text": lbl, "size": 52.0, "font": MARKER_FONT, "fill": INK, "align": "center"}, z=4,
                      anims=[pop_anim(at_t, 0.25)]))
    for bi, (bx, dx, at_t) in enumerate([(22, 28, 1.00), (50, 0, 1.10), (78, -28, 1.20)]):
        s3.append(add(f"s3_br_{bi}", "line", {"x": f"{bx}%", "y": "44%", "x2": f"{dx}%", "y2": "12%", "stroke": CORAL, "stroke_width": 20.0}, z=3,
                      anims=[{"preset": "draw_on", "at": at_t, "dur": 0.40, "ease": "out_cubic"}]))
    s3.append(add("s3_trunk", "line", {"x": "50%", "y": "56%", "x2": "0%", "y2": "14%", "stroke": CORAL, "stroke_width": 20.0}, z=3,
                  anims=[{"preset": "draw_on", "at": 1.50, "dur": 0.50, "ease": "out_cubic"}]))
    for di in range(6):
        dt0 = 2.00 + di * 0.15
        dt1 = min(d, dt0 + 0.90)
        s3.append(add(f"s3_dot_{di}", "ellipse", {"x": "50%", "y": "44%", "width": "3%", "height": "1.7%", "fill": MUSTARD}, z=4,
                      anims=[kf("y", [(0.0, "44%"), (dt0, "44%"), (dt1, "70%")], "linear")]))
    s3 += [
        add("s3_hl", "rect", {"x": "50%", "y": "12%", "width": "30%", "height": "6.5%", "fill": MUSTARD, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s3_head", "text", {"x": "50%", "y": "12%", "width": "86%", "height": "9%", "text": "ALMOST ALL DATA", "size": 116.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.45, "ease": "out_back"}]),
    ] + add_caption("s3", d, "Almost all international data, your reels, your calls, your backups,")
    shots.append(("s03_data", d, "slide", 0.25, s3))

    # Shot 4: 8.0 - 12.0s (dur 4.0s)
    d = 4.0
    s4 = [
        add("s4_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_kraft_corners.png").as_posix(), "fit": "cover"}, z=0),
        add("s4_map", "image", {"x": "50%", "y": "44%", "width": "96%", "height": "46%", "rotation": -2.0, "src": (ASSETS / "world_map.png").as_posix(), "fit": "contain"}, z=1,
            anims=[kf("x", [(0.0, "50%"), (d, "48%")], "linear")]),
        add("s4_t1", "image", {"x": "12%", "y": "22%", "width": "18%", "height": "5%", "rotation": -35.0, "src": (ASSETS / "tape_strip.png").as_posix(), "fit": "contain"}, z=2, anims=stamp_anim(0.10, 12.0)),
        add("s4_t2", "image", {"x": "88%", "y": "68%", "width": "18%", "height": "5%", "rotation": 30.0, "src": (ASSETS / "tape_strip.png").as_posix(), "fit": "contain"}, z=2, anims=stamp_anim(0.25, 88.0)),
    ]
    routes = [(24, 38, 22, -2), (46, 36, 26, 6), (72, 42, 12, 16), (48, 42, 4, 18), (28, 44, 6, 18)]
    for ri, (rx, ry, dx, dy) in enumerate(routes):
        s4.append(add(f"s4_rt_{ri}", "line", {"x": f"{rx}%", "y": f"{ry}%", "x2": f"{dx}%", "y2": f"{dy}%", "stroke": CORAL, "stroke_width": 12.0}, z=3,
                      anims=[{"preset": "draw_on", "at": 0.40 + ri * 0.25, "dur": 0.80, "ease": "out_cubic"}]))
    s4 += [
        add("s4_hl", "rect", {"x": "60%", "y": "12%", "width": "40%", "height": "7%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s4_head", "text", {"x": "50%", "y": "12%", "width": "86%", "height": "10%", "text": "ON THE SEABED", "size": 132.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.45, "ease": "out_back"}]),
    ] + add_paper_swipe("s4", d) + add_caption("s4", d, "travels through cables on the seabed.")
    shots.append(("s04_seabed", d, "cut", 0.0, s4))

    # Shot 5: 12.0 - 15.0s (dur 3.0s)
    d = 3.0
    s5 = [
        add("s5_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_graph.png").as_posix(), "fit": "cover"}, z=0),
        add("s5_hose", "image", {"x": "50%", "y": "36%", "width": "56%", "height": "28%", "rotation": -5.0, "src": (ASSETS / "garden_hose.png").as_posix(), "fit": "contain"}, z=2,
            anims=slide_anim("left", 50.0, 36.0, -5.0, 0.0, 0.35, 56.0)),
        add("s5_cable", "image", {"x": "50%", "y": "64%", "width": "40%", "height": "23%", "rotation": 0.0, "src": (ASSETS / "cable_cross.png").as_posix(), "fit": "contain"}, z=2,
            anims=[pop_anim(0.50, 0.30), kf("rotation", [(0.50, 0.0), (d, 8.0)], "linear")]),
        add("s5_arrow", "line", {"x": "74%", "y": "48%", "x2": "-14%", "y2": "10%", "stroke": CORAL, "stroke_width": 8.0}, z=3,
            anims=[{"preset": "draw_on", "at": 0.90, "dur": 0.30, "ease": "out_cubic"}]),
        add("s5_hl", "rect", {"x": "62%", "y": "15%", "width": "32%", "height": "5.5%", "fill": MUSTARD, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s5_head", "text", {"x": "50%", "y": "12%", "width": "86%", "height": "11%", "text": "THICK AS A\nGARDEN HOSE", "size": 98.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.45, "ease": "out_back"}]),
        add("s5_really", "text", {"x": "80%", "y": "70%", "width": "36%", "height": "8%", "rotation": -8.0, "text": "REALLY", "size": 98.0, "font": MARKER_FONT, "fill": CORAL, "align": "center"}, z=6,
            anims=stamp_anim(1.70, 80.0)),
    ] + add_caption("s5", d, "Each one is about as thick as a garden hose.")
    shots.append(("s05_hose", d, "cut", 0.0, s5))

    # Shot 6: 15.0 - 18.0s (dur 3.0s)
    d = 3.0
    s6 = [add("s6_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_olive_halftone.png").as_posix(), "fit": "cover"}, z=0)]
    for ri in range(5):
        s6.append(add(f"s6_ring_{ri}", "ellipse", {"x": "50%", "y": "46%", "width": "60%", "height": "34%", "fill": "#00000000", "stroke": "#F1E6D320", "stroke_width": 6.0}, z=1,
                      anims=[kf("scale", [(0.0, 0.6 + ri * 0.12), (d, 1.4)], "linear")]))
    s6.append(add("s6_globe", "image", {"x": "50%", "y": "46%", "width": "68%", "height": "38%", "src": (ASSETS / "globe_warm.png").as_posix(), "fit": "contain"}, z=2,
                  anims=[
                      pop_anim(0.0, 0.30),
                      kf("rotation", [(0.0, -6.0), (1.0, 6.0), (2.0, -6.0), (d, 6.0)], "in_out_cubic"),
                      kf("scale", [(d - 0.40, 1.0), (d, 3.0)], "in_cubic"),
                  ]))
    for ai in range(12):
        ang = ai * 30.0
        s6.append(add(f"s6_arc_{ai}", "line", {"x": f"{36 + (ai % 4) * 8}%", "y": f"{34 + (ai // 4) * 8}%", "x2": "16%", "y2": "6%", "stroke": CORAL, "stroke_width": 10.0, "rotation": ang}, z=3,
                      anims=[{"preset": "draw_on", "at": 0.40 + ai * 0.10, "dur": 0.50, "ease": "out_cubic"}]))
    s6 += [
        add("s6_hl", "rect", {"x": "50%", "y": "8%", "width": "52%", "height": "6.5%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s6_head", "text", {"x": "50%", "y": "11%", "width": "86%", "height": "12%", "text": "HUNDREDS\nOF THEM", "size": 116.0, "font": HEAD_FONT, "weight": 700, "fill": PAPER, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.45, "ease": "out_back"}]),
    ] + add_caption("s6", d, "Hundreds of them, wrapped around the planet.")
    shots.append(("s06_globe", d, "cut", 0.0, s6))

    # Shot 7: 18.0 - 20.6s (dur 2.6s)
    d = 2.6
    s7 = [
        add("s7_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_kraft.png").as_posix(), "fit": "cover"}, z=0),
        add("s7_map", "image", {"x": "50%", "y": "50%", "width": "82%", "height": "48%", "src": (ASSETS / "india_map.png").as_posix(), "fit": "contain"}, z=1,
            anims=[kf("y", [(0.0, "50%"), (d, "49%")], "linear"), kf("scale", [(0.0, 1.0), (d, 1.04)], "linear")]),
        add("s7_ring", "ellipse", {"x": "34%", "y": "58%", "width": "14%", "height": "8%", "fill": "#00000000", "stroke": MUSTARD, "stroke_width": 4.0}, z=2,
            anims=[kf("scale", [(0.9, 0.6), (1.9, 1.6), (d, 1.2)], "out_cubic")]),
        add("s7_pin", "image", {"x": "34%", "y": "58%", "width": "12%", "height": "7%", "rotation": -10.0, "src": (ASSETS / "map_pin.png").as_posix(), "fit": "contain"}, z=3,
            anims=[kf("y", [(0.0, "-15%"), (0.50, "-15%"), (0.90, "58%")], "out_back")]),
        add("s7_mhl", "rect", {"x": "70%", "y": "36%", "width": "32%", "height": "5.5%", "fill": MUSTARD, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 1.20, "dur": 0.25, "ease": "out_cubic"}]),
        add("s7_mlbl", "text", {"x": "70%", "y": "36%", "width": "38%", "height": "7%", "rotation": -4.0, "text": "MUMBAI", "size": 82.0, "font": MARKER_FONT, "fill": INK, "align": "center"}, z=5),
        add("s7_arr", "line", {"x": "66%", "y": "40%", "x2": "-28%", "y2": "16%", "stroke": CORAL, "stroke_width": 7.0}, z=4,
            anims=[{"preset": "draw_on", "at": 1.00, "dur": 0.40, "ease": "out_cubic"}]),
        add("s7_head", "text", {"x": "50%", "y": "12%", "width": "88%", "height": "10%", "text": "INDIA'S ENTRY POINT", "size": 106.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.45, "ease": "out_back"}]),
    ] + add_caption("s7", d, "In India, much of it comes ashore in Mumbai.")
    shots.append(("s07_mumbai", d, "cut", 0.0, s7))

    # Shot 8: 20.6 - 23.0s (dur 2.4s)
    d = 2.4
    s8 = [
        add("s8_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_mustard_corners.png").as_posix(), "fit": "cover"}, z=0),
        add("s8_tri1", "image", {"x": "6%", "y": "6%", "width": "40%", "height": "22%", "rotation": 0.0, "src": (ASSETS / "kraft_triangle.png").as_posix(), "fit": "contain"}, z=1,
            anims=slide_anim("left", 6.0, 6.0, 0.0, 0.0, 0.35, 40.0)),
        add("s8_tri2", "image", {"x": "94%", "y": "94%", "width": "40%", "height": "22%", "rotation": 180.0, "src": (ASSETS / "kraft_triangle.png").as_posix(), "fit": "contain"}, z=1,
            anims=slide_anim("right", 94.0, 94.0, 180.0, 0.0, 0.35, 40.0)),
        add("s8_gw", "image", {"x": "50%", "y": "50%", "width": "78%", "height": "42%", "src": (ASSETS / "gateway_india.png").as_posix(), "fit": "contain"}, z=2,
            anims=slide_anim("bottom", 50.0, 50.0, 0.0, 0.0, 0.40, 78.0)),
        add("s8_arch", "ellipse", {"x": "50%", "y": "60%", "width": "22%", "height": "13%", "fill": "#00000000", "stroke": CORAL, "stroke_width": 8.0}, z=3,
            anims=[{"preset": "draw_on", "at": 0.60, "dur": 0.50, "ease": "out_cubic"}]),
        add("s8_head", "text", {"x": "50%", "y": "12%", "width": "88%", "height": "10%", "text": "FRONT DOOR", "size": 144.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.35, "ease": "out_back"}]),
        add("s8_ul", "line", {"x": "22%", "y": "19%", "x2": "56%", "y2": "0%", "stroke": CORAL, "stroke_width": 8.0}, z=5,
            anims=[{"preset": "draw_on", "at": 0.50, "dur": 0.30, "ease": "out_cubic"}]),
    ] + add_caption("s8", d, "That's the front door of your internet.")
    shots.append(("s08_door", d, "cut", 0.0, s8))

    # Shot 9: 23.0 - 26.5s (dur 3.5s)
    d = 3.5
    s9 = [
        add("s9_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_olive_halftone.png").as_posix(), "fit": "cover"}, z=0),
        add("s9_sky", "image", {"x": "50%", "y": "10%", "width": "100%", "height": "21%", "src": (ASSETS / "sky_torn_strip.png").as_posix(), "fit": "cover"}, z=1),
        add("s9_floor", "image", {"x": "50%", "y": "95%", "width": "120%", "height": "10%", "src": (ASSETS / "kraft_seafloor.png").as_posix(), "fit": "cover"}, z=1),
        add("s9_cable", "line", {"x": "0%", "y": "82%", "x2": "100%", "y2": "0%", "stroke": CORAL, "stroke_width": 20.0}, z=3,
            anims=[{"preset": "draw_on", "at": 0.00, "dur": 0.30, "ease": "out_cubic"}, kf("y", [(1.10, "82%"), (1.22, "85%"), (1.42, "82%")], "out_cubic")]),
        add("s9_anchor", "image", {"x": "40%", "y": "66%", "width": "34%", "height": "20%", "src": (ASSETS / "anchor.png").as_posix(), "fit": "contain"}, z=2,
            anims=[
                kf("y", [(0.0, "-15%"), (0.60, "-15%"), (1.10, "66%")], "out_back"),
                kf("rotation", [(1.10, 0.0), (1.25, 6.0), (1.45, -4.0), (1.70, 0.0)], "out_cubic"),
            ]),
        add("s9_trawler", "image", {"x": "72%", "y": "22%", "width": "46%", "height": "16%", "rotation": 3.0, "src": (ASSETS / "trawler.png").as_posix(), "fit": "contain"}, z=2,
            anims=slide_anim("right", 72.0, 22.0, 3.0, 0.20, 0.35, 46.0) + [bob_y(22.0, 0.6, 1.4, d, 0.55)]),
        add("s9_net", "image", {"x": "74%", "y": "52%", "width": "36%", "height": "20%", "rotation": -8.0, "src": (ASSETS / "fishing_net.png").as_posix(), "fit": "contain"}, z=1,
            anims=slide_anim("top", 74.0, 52.0, -8.0, 1.00, 0.35, 36.0)),
        add("s9_snap", "text", {"x": "68%", "y": "66%", "width": "46%", "height": "12%", "rotation": 10.0, "text": "SNAP!", "size": 164.0, "font": MARKER_FONT, "fill": CORAL, "align": "center"}, z=6,
            anims=stamp_anim(1.20, 68.0)),
        add("s9_hl", "rect", {"x": "36%", "y": "11%", "width": "42%", "height": "6.5%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s9_head", "text", {"x": "50%", "y": "11%", "width": "86%", "height": "9%", "text": "ANCHORS + NETS", "size": 116.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.40, "ease": "out_back"}]),
    ] + add_caption("s9", d, "What breaks them? Mostly ship anchors and fishing nets.")
    shots.append(("s09_anchors", d, "cut", 0.0, s9))

    # Shot 10: 26.5 - 28.2s (dur 1.7s)
    d = 1.7
    s10 = [
        add("s10_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_kraft.png").as_posix(), "fit": "cover"}, z=0),
        add("s10_slab", "image", {"x": "50%", "y": "52%", "width": "86%", "height": "46%", "src": (ASSETS / "cracked_earth.png").as_posix(), "fit": "contain"}, z=2,
            anims=stamp_anim(0.0, 50.0) + [kf("x", [(0.10, "50%"), (0.18, "48.7%"), (0.26, "51.3%"), (0.34, "49.1%"), (0.42, "50.8%"), (0.60, "50%")], "linear")]),
        add("s10_crack", "line", {"x": "50%", "y": "38%", "x2": "0%", "y2": "32%", "stroke": CORAL, "stroke_width": 14.0}, z=3,
            anims=[{"preset": "draw_on", "at": 0.10, "dur": 0.25, "ease": "out_cubic"}]),
        add("s10_head", "text", {"x": "50%", "y": "12%", "width": "88%", "height": "10%", "text": "EARTHQUAKES", "size": 134.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_letter", "at": 0.00, "dur": 0.35, "ease": "out_back"}]),
    ] + add_caption("s10", d, "Sometimes earthquakes.")
    shots.append(("s10_quake", d, "cut", 0.0, s10))

    # Shot 11: 28.2 - 30.0s (dur 1.8s)
    d = 1.8
    s11 = [
        add("s11_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_olive_halftone.png").as_posix(), "fit": "cover"}, z=0),
        add("s11_shark", "image", {"x": "50%", "y": "46%", "width": "84%", "height": "44%", "rotation": -6.0, "src": (ASSETS / "shark.png").as_posix(), "fit": "contain"}, z=2,
            anims=slide_anim("right", 50.0, 46.0, -6.0, 0.0, 0.30, 84.0) + [kf("x", [(0.30, "50%"), (d, "47%")], "linear")]),
        add("s11_stamp", "text", {"x": "50%", "y": "64%", "width": "84%", "height": "10%", "rotation": -6.0, "text": "RARELY THE SHARK", "size": 96.0, "font": MARKER_FONT, "fill": CORAL, "align": "center"}, z=6,
            anims=stamp_anim(0.90, 50.0)),
        add("s11_hl", "rect", {"x": "50%", "y": "14%", "width": "48%", "height": "6%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s11_head", "text", {"x": "50%", "y": "11%", "width": "86%", "height": "12%", "text": "SHARKS GET\nTHE BLAME", "size": 106.0, "font": HEAD_FONT, "weight": 700, "fill": PAPER, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.40, "ease": "out_back"}]),
    ] + add_paper_swipe("s11", d) + add_caption("s11", d, "Sharks get the blame.")
    shots.append(("s11_shark", d, "cut", 0.0, s11))

    # Shot 12: 30.0 - 33.5s (dur 3.5s)
    d = 3.5
    s12 = [
        add("s12_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_graph.png").as_posix(), "fit": "cover"}, z=0),
        add("s12_ocean", "image", {"x": "50%", "y": "80%", "width": "100%", "height": "40%", "src": (ASSETS / "ocean_torn_block.png").as_posix(), "fit": "cover"}, z=1),
        add("s12_ship", "image", {"x": "50%", "y": "46%", "width": "78%", "height": "36%", "rotation": -2.0, "src": (ASSETS / "cable_ship.png").as_posix(), "fit": "contain"}, z=2,
            anims=slide_anim("left", 50.0, 46.0, -2.0, 0.0, 0.40, 78.0) + [bob_y(46.0, 0.8, 1.6, d, 0.40)]),
        add("s12_line", "line", {"x": "66%", "y": "54%", "x2": "0%", "y2": "30%", "stroke": CORAL, "stroke_width": 14.0}, z=3,
            anims=[{"preset": "draw_on", "at": 0.60, "dur": 0.60, "ease": "out_cubic"}, kf("y", [(1.60, "54%"), (2.40, "34%")], "in_out_cubic")]),
        add("s12_splice", "image", {"x": "50%", "y": "68%", "width": "30%", "height": "14%", "rotation": -4.0, "src": (ASSETS / "splice_sleeve.png").as_posix(), "fit": "contain"}, z=4,
            anims=[pop_anim(2.00, 0.30), kf("scale", [(2.30, 1.0), (2.45, 1.1), (2.60, 1.0)], "in_out_cubic")]),
        add("s12_circ", "ellipse", {"x": "50%", "y": "68%", "width": "38%", "height": "21%", "fill": "#00000000", "stroke": MUSTARD, "stroke_width": 6.0}, z=5,
            anims=[{"preset": "draw_on", "at": 2.30, "dur": 0.40, "ease": "out_cubic"}]),
        add("s12_hl", "rect", {"x": "66%", "y": "12%", "width": "32%", "height": "6.5%", "fill": CORAL, "corner_radius": 6.0}, z=4,
            anims=[{"preset": "wipe", "at": 0.30, "dur": 0.25, "ease": "out_cubic"}]),
        add("s12_head", "text", {"x": "50%", "y": "12%", "width": "86%", "height": "10%", "text": "FIXED BY SHIPS", "size": 124.0, "font": HEAD_FONT, "weight": 700, "fill": INK, "align": "center"}, z=5,
            anims=[{"preset": "per_word", "at": 0.00, "dur": 0.40, "ease": "out_back"}]),
    ] + add_caption("s12", d, "When one snaps, a special ship hauls it up and splices it back.")
    shots.append(("s12_repair", d, "slide", 0.25, s12))

    # Shot 13: 33.5 - 37.0s (dur 3.5s)
    d = 3.5
    s13 = [
        add("s13_bg", "image", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "src": (ASSETS / "bg_coral_corners.png").as_posix(), "fit": "cover"}, z=0),
        add("s13_phone", "image", {"x": "50%", "y": "46%", "width": "52%", "height": "42%", "rotation": 4.0, "src": (ASSETS / "phone_blank.png").as_posix(), "fit": "contain"}, z=2),
        add("s13_ring", "ellipse", {"x": "50%", "y": "44%", "width": "14%", "height": "7.9%", "fill": "#00000000", "stroke": MUSTARD, "stroke_width": 10.0}, z=3,
            anims=[kf("rotation", [(0.30, 0.0), (1.50, 540.0)], "linear"), kf("scale", [(1.50, 1.0), (1.60, 0.0)], "linear")]),
        add("s13_play", "ellipse", {"x": "50%", "y": "44%", "width": "12%", "height": "6.8%", "fill": PAPER, "stroke": INK, "stroke_width": 5.0}, z=4,
            anims=[kf("scale", [(0.0, 0.0), (1.58, 0.0), (1.85, 1.0)], "out_back")]),
        add("s13_ship", "image", {"x": "20%", "y": "70%", "width": "26%", "height": "14%", "rotation": -4.0, "src": (ASSETS / "cable_ship.png").as_posix(), "fit": "contain"}, z=5,
            anims=slide_anim("left", 20.0, 70.0, -4.0, 2.00, 0.35, 26.0) + [bob_y(70.0, 0.5, 1.6, d, 2.35)]),
        add("s13_head", "text", {"x": "50%", "y": "12%", "width": "88%", "height": "12%", "text": "THANK A SHIP", "size": 144.0, "font": HEAD_FONT, "weight": 700, "fill": PAPER, "align": "center"}, z=6,
            anims=stamp_anim(2.20, 50.0)),
    ] + add_caption("s13", d, "Next time a reel loads, thank a ship.")
    shots.append(("s13_thanks", d, "cut", 0.0, s13))

    return shots


def main():
    subprocess.run([SES_EXE, "new", str(PROJ), "--ratio", "9:16", "--fps", "30", "--theme", "default_light"], check=True, stdout=subprocess.DEVNULL)
    shots = build_shots()
    for idx, (sid, dur, trans, tdur, cmds) in enumerate(shots):
        target = "intro" if idx == 0 else sid
        if idx > 0:
            subprocess.run([
                SES_EXE, "apply", str(PROJ), "--commands",
                json.dumps([{"cmd": "scene_add", "id": sid, "duration": dur, "transition": {"kind": trans, "duration": tdur}}])
            ], check=True, stdout=subprocess.DEVNULL)
        for i in range(0, len(cmds), 8):
            subprocess.run([
                SES_EXE, "apply", str(PROJ), "--scene", target, "--commands", json.dumps(cmds[i : i + 8])
            ], check=True, stdout=subprocess.DEVNULL)
        t_pts = f"{0.15:.2f},{dur*0.35:.2f},{dur*0.65:.2f},{max(0.2, dur-0.15):.2f}"
        subprocess.run([
            SES_EXE, "preview", str(PROJ), "--out", str(HERE / f"spec_prev_{sid}.png"), "--times", t_pts
        ], check=True, stdout=subprocess.DEVNULL)
        print(f"Built & previewed shot {idx+1}/13: {sid} ({dur}s)")

    proj = json.loads(PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = 2.4
    proj["audio_tracks"] = [{
        "id": "vo",
        "src": (HERE / "voiceover.wav").as_posix(),
        "start": 0.0,
        "offset": 0.0,
        "volume": 1.0,
        "fade_in": 0.02,
        "fade_out": 0.10,
    }]
    PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")

    val = subprocess.run([SES_EXE, "validate", str(PROJ)], capture_output=True, text=True)
    print("VALIDATE ISSUES:", len(json.loads(val.stdout).get("issues", [])))


if __name__ == "__main__":
    main()
