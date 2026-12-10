"""Generates a richly animated paper-cutout tropical island video (16:9, 1920x1080, 30fps, 8s)
with drifting clouds, rolling waves, swaying palm/foreground leaves, rotating sun, and flapping birds.
"""

import json
import math
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
OUT_PROJ = HERE / "tropical_cutout.ses.json"

DUR = 8.0
SKY = "#FFF1CC"
SKY_GLOW = "#FFE6A8"
SUN_RED = "#E63928"
SUN_GOLD = "#F4D35E"
SUN_CORE = "#F24C1D"
CLOUD = "#FFFFFF"
SHADOW = "#D9C79E66"
SAND = "#F3B758"
ISLAND = "#1B9977"
TRUNK = "#6D4C3D"
TEAL_DEEP = "#0D8A8C"
TEAL_MID = "#19A7A5"
TEAL_LIGHT = "#29BFBC"
LEAF_DARK = "#0E6B47"
LEAF_MID = "#16A364"
LEAF_LIGHT = "#22C57E"
BIRD_INK = "#2B3A42"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "track": {
            "prop": prop,
            "keyframes": [{"t": round(t, 3), "value": v, "ease": ease} for t, v in points],
        }
    }


def add_cloud(cmds, cid, x_start, x_end, y_pct, scale=1.0):
    cmds.append({
        "cmd": "add",
        "id": cid,
        "type": "group",
        "props": {"x": f"{x_start}%", "y": f"{y_pct}%", "width": f"{12 * scale}%", "height": f"{12 * scale}%"},
        "anims": [
            kf("x", [(0.0, f"{x_start}%"), (DUR, f"{x_end}%")], "linear"),
            kf("y", [(0.0, f"{y_pct}%"), (4.0, f"{y_pct - 0.8}%"), (DUR, f"{y_pct}%")], "in_out_cubic"),
        ],
    })
    parts = [
        ("sh", "ellipse", {"x": "52%", "y": "66%", "width": "86%", "height": "42%", "fill": SHADOW}),
        ("base", "rect", {"x": "50%", "y": "58%", "width": "72%", "height": "30%", "fill": CLOUD, "corner_radius": 24.0}),
        ("p1", "ellipse", {"x": "28%", "y": "54%", "width": "42%", "height": "48%", "fill": CLOUD}),
        ("p2", "ellipse", {"x": "52%", "y": "42%", "width": "48%", "height": "60%", "fill": CLOUD}),
        ("p3", "ellipse", {"x": "74%", "y": "55%", "width": "38%", "height": "44%", "fill": CLOUD}),
    ]
    for suf, ptype, pprops in parts:
        cmds.append({"cmd": "add", "id": f"{cid}_{suf}", "type": ptype, "parent": cid, "props": pprops})


def add_palm(cmds, pid, bx, by, scale=1.0, lean=0.0):
    cmds.append({
        "cmd": "add",
        "id": pid,
        "type": "group",
        "props": {"x": f"{bx}%", "y": f"{by}%", "width": f"{10 * scale}%", "height": f"{22 * scale}%", "rotation": lean},
        "anims": [kf("rotation", [(0.0, lean), (2.0, lean + 4.0), (4.0, lean - 1.5), (6.0, lean + 3.5), (DUR, lean)], "in_out_cubic")],
    })
    cmds.append({
        "cmd": "add",
        "id": f"{pid}_trunk",
        "type": "rect",
        "parent": pid,
        "props": {"x": "50%", "y": "64%", "width": "9%", "height": "68%", "fill": TRUNK, "corner_radius": 6.0},
    })
    for i, ang in enumerate([-65.0, -30.0, 10.0, 145.0, 185.0, 215.0]):
        flutter = 7.0 if i % 2 == 0 else -7.0
        cmds.append({
            "cmd": "add",
            "id": f"{pid}_frond_{i}",
            "type": "ellipse",
            "parent": pid,
            "props": {"x": "50%", "y": "28%", "width": "52%", "height": "14%", "fill": LEAF_DARK if i % 2 == 0 else LEAF_MID, "rotation": ang},
            "anims": [kf("rotation", [(0.0, ang), (2.0, ang + flutter), (4.0, ang - flutter * 0.5), (6.0, ang + flutter), (DUR, ang)], "in_out_cubic")],
        })


def add_bird(cmds, bid, x_start, x_end, y_base, amp_y=3.0, scale=1.0, phase=0.0):
    cmds.append({
        "cmd": "add",
        "id": bid,
        "type": "group",
        "props": {"x": f"{x_start}%", "y": f"{y_base}%", "width": f"{3.2 * scale}%", "height": f"{2.8 * scale}%"},
        "anims": [
            kf("x", [(0.0, f"{x_start}%"), (DUR, f"{x_end}%")], "linear"),
            kf("y", [
                (0.0, f"{y_base}%"),
                (2.0, f"{y_base - amp_y}%"),
                (4.0, f"{y_base + amp_y * 0.4}%"),
                (6.0, f"{y_base - amp_y * 0.8}%"),
                (DUR, f"{y_base}%"),
            ], "in_out_cubic"),
        ],
    })
    # Flapping wings (left & right)
    flap_pts_l = []
    flap_pts_r = []
    steps = 16
    for s in range(steps + 1):
        t = (s / steps) * DUR
        flap = 28.0 * math.sin(2.0 * math.pi * (t / 0.65) + phase)
        flap_pts_l.append((t, -18.0 + flap))
        flap_pts_r.append((t, 18.0 - flap))

    cmds.append({
        "cmd": "add",
        "id": f"{bid}_wl",
        "type": "ellipse",
        "parent": bid,
        "props": {"x": "30%", "y": "50%", "width": "48%", "height": "18%", "fill": BIRD_INK, "rotation": -18.0},
        "anims": [kf("rotation", flap_pts_l, "linear")],
    })
    cmds.append({
        "cmd": "add",
        "id": f"{bid}_wr",
        "type": "ellipse",
        "parent": bid,
        "props": {"x": "70%", "y": "50%", "width": "48%", "height": "18%", "fill": BIRD_INK, "rotation": 18.0},
        "anims": [kf("rotation", flap_pts_r, "linear")],
    })


def build_commands():
    cmds = [
        {"cmd": "add", "id": "sky_bg", "type": "rect", "props": {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": SKY}},
        {"cmd": "add", "id": "sky_halo", "type": "ellipse", "props": {"x": "20%", "y": "29%", "width": "36%", "height": "64%", "fill": SKY_GLOW}},
    ]

    # Sun group rotating continuously
    cmds.append({
        "cmd": "add",
        "id": "sun_group",
        "type": "group",
        "props": {"x": "20%", "y": "29%", "width": "14%", "height": "24.9%"},
        "anims": [kf("rotation", [(0.0, 0.0), (DUR, 48.0)], "linear")],
    })
    for i in range(16):
        ang = i * 22.5
        rad = math.radians(ang)
        rx = 50.0 + 38.0 * math.cos(rad)
        ry = 50.0 + 38.0 * math.sin(rad)
        cmds.append({
            "cmd": "add",
            "id": f"sun_ray_{i}",
            "type": "rect",
            "parent": "sun_group",
            "props": {
                "x": f"{rx:.1f}%",
                "y": f"{ry:.1f}%",
                "width": "18%",
                "height": "9%",
                "fill": SUN_RED if i % 2 == 0 else SUN_GOLD,
                "rotation": ang,
                "corner_radius": 3.0,
            },
        })
    cmds.append({"cmd": "add", "id": "sun_ring", "type": "ellipse", "parent": "sun_group", "props": {"x": "50%", "y": "50%", "width": "62%", "height": "62%", "fill": SUN_GOLD}})
    cmds.append({"cmd": "add", "id": "sun_core", "type": "ellipse", "parent": "sun_group", "props": {"x": "50%", "y": "50%", "width": "52%", "height": "52%", "fill": SUN_CORE}})

    # Drifting clouds across the sky
    add_cloud(cmds, "c1", 10.0, 22.0, 22.0, 0.72)
    add_cloud(cmds, "c2", 26.0, 35.0, 32.0, 0.72)
    add_cloud(cmds, "c3", 36.0, 48.0, 18.0, 0.68)
    add_cloud(cmds, "c4", 56.0, 68.0, 41.0, 0.75)
    add_cloud(cmds, "c5", 74.0, 86.0, 16.0, 0.72)

    # Big horizon cloud bank drifting gently
    add_cloud(cmds, "island_cloud", 28.0, 32.0, 65.0, 2.35)

    # Flock of 4 flying birds with flapping wings
    add_bird(cmds, "bird_1", 96.0, 8.0, 26.0, amp_y=3.5, scale=1.0, phase=0.0)
    add_bird(cmds, "bird_2", 102.0, 14.0, 29.5, amp_y=2.8, scale=0.85, phase=1.1)
    add_bird(cmds, "bird_3", 106.0, 18.0, 23.0, amp_y=3.2, scale=0.75, phase=2.2)
    add_bird(cmds, "bird_4", 88.0, 2.0, 34.0, amp_y=2.5, scale=0.65, phase=0.6)

    # Tropical island + 3 swaying palm trees
    cmds.append({"cmd": "add", "id": "island_green", "type": "ellipse", "props": {"x": "29%", "y": "79%", "width": "22%", "height": "12%", "fill": ISLAND}})
    cmds.append({"cmd": "add", "id": "island_sand", "type": "ellipse", "props": {"x": "29%", "y": "82%", "width": "25%", "height": "8%", "fill": SAND}})
    add_palm(cmds, "palm_1", 24.5, 70.0, 0.65, -8.0)
    add_palm(cmds, "palm_2", 29.5, 67.5, 0.80, 3.0)
    add_palm(cmds, "palm_3", 36.5, 72.5, 0.55, 14.0)

    # Rolling ocean waves (x swell + y bob)
    waves = [
        ("wave_back_r", 82.0, 88.0, 62.0, 34.0, TEAL_DEEP, -4.0, 4.0, 1.4),
        ("wave_back_l", 14.0, 89.0, 56.0, 32.0, TEAL_DEEP, 5.0, -4.0, 1.2),
        ("wave_mid_c", 48.0, 93.0, 68.0, 32.0, TEAL_MID, -2.0, 4.5, -1.5),
        ("wave_mid_r", 86.0, 95.0, 52.0, 28.0, TEAL_MID, 3.0, -3.5, 1.4),
        ("wave_front_l", 26.0, 100.0, 58.0, 28.0, TEAL_LIGHT, 0.0, 4.0, 1.8),
        ("wave_front_r", 74.0, 101.0, 58.0, 28.0, TEAL_LIGHT, 0.0, -4.0, -1.6),
    ]
    for wid, wx, wy, ww, wh, col, rot, dx, dy in waves:
        cmds.append({
            "cmd": "add",
            "id": wid,
            "type": "ellipse",
            "props": {
                "x": f"{wx}%",
                "y": f"{wy}%",
                "width": f"{ww}%",
                "height": f"{wh}%",
                "fill": col,
                "stroke": "#FFFFFFAA",
                "stroke_width": 2.5,
                "rotation": rot,
            },
            "anims": [
                kf("x", [(0.0, f"{wx}%"), (2.0, f"{wx + dx}%"), (4.0, f"{wx}%"), (6.0, f"{wx - dx * 0.6}%"), (DUR, f"{wx}%")], "in_out_cubic"),
                kf("y", [(0.0, f"{wy}%"), (2.0, f"{wy + dy}%"), (4.0, f"{wy - dy * 0.5}%"), (6.0, f"{wy + dy * 0.8}%"), (DUR, f"{wy}%")], "in_out_cubic"),
            ],
        })

    # Foreground left banana leaf & fern leaflets swaying in the breeze
    cmds.append({
        "cmd": "add",
        "id": "fg_banana_leaf",
        "type": "ellipse",
        "props": {"x": "6%", "y": "76%", "width": "24%", "height": "11%", "fill": LEAF_LIGHT, "rotation": -55.0},
        "anims": [kf("rotation", [(0.0, -55.0), (2.5, -49.0), (5.5, -57.0), (DUR, -55.0)], "in_out_cubic")],
    })
    cmds.append({
        "cmd": "add",
        "id": "fg_fern_group",
        "type": "group",
        "props": {"x": "4%", "y": "40%", "width": "14%", "height": "48%"},
        "anims": [kf("rotation", [(0.0, 0.0), (2.5, 5.0), (5.5, -3.5), (DUR, 0.0)], "in_out_cubic")],
    })
    for i in range(7):
        t = i / 6.0
        lx = 28.0 + t * 34.0
        ly = 85.0 - t * 72.0
        cmds.append({"cmd": "add", "id": f"fg_fern_l_{i}", "type": "ellipse", "parent": "fg_fern_group", "props": {"x": f"{lx:.1f}%", "y": f"{ly:.1f}%", "width": "24%", "height": "4%", "fill": LEAF_DARK, "rotation": -30.0}})
        cmds.append({"cmd": "add", "id": f"fg_fern_r_{i}", "type": "ellipse", "parent": "fg_fern_group", "props": {"x": f"{lx + 16.0:.1f}%", "y": f"{ly + 3.0:.1f}%", "width": "24%", "height": "4%", "fill": LEAF_MID, "rotation": 25.0}})

    # Foreground right monstera leaf swaying as a group
    cmds.append({
        "cmd": "add",
        "id": "fg_monstera_group",
        "type": "group",
        "props": {"x": "96%", "y": "38%", "width": "24%", "height": "58%"},
        "anims": [kf("rotation", [(0.0, 0.0), (3.0, -4.5), (6.0, 3.0), (DUR, 0.0)], "in_out_cubic")],
    })
    cmds.append({"cmd": "add", "id": "fg_monstera_top", "type": "ellipse", "parent": "fg_monstera_group", "props": {"x": "56%", "y": "26%", "width": "75%", "height": "48%", "fill": LEAF_LIGHT, "rotation": -15.0}})
    cmds.append({"cmd": "add", "id": "fg_monstera_bot", "type": "ellipse", "parent": "fg_monstera_group", "props": {"x": "48%", "y": "68%", "width": "84%", "height": "52%", "fill": LEAF_MID, "rotation": 10.0}})
    for idx, (sy, sw) in enumerate([(58.0, 40.0), (68.0, 44.0), (78.0, 38.0)]):
        cmds.append({"cmd": "add", "id": f"fg_slit_{idx}", "type": "rect", "parent": "fg_monstera_group", "props": {"x": "30%", "y": f"{sy}%", "width": f"{sw}%", "height": "3.2%", "fill": SKY, "corner_radius": 6.0, "rotation": -12.0}})

    return cmds


def main():
    subprocess.run([SES_EXE, "new", str(OUT_PROJ), "--ratio", "16:9", "--fps", "30", "--theme", "warm"], check=True)
    cmds = build_commands()
    for i in range(0, len(cmds), 25):
        batch = cmds[i : i + 25]
        subprocess.run([SES_EXE, "apply", str(OUT_PROJ), "--commands", json.dumps(batch)], check=True, stdout=subprocess.DEVNULL)

    proj = json.loads(OUT_PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = DUR
    OUT_PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")
    print(f"Generated {OUT_PROJ} ({len(cmds)} items, {DUR}s @ 1920x1080).")


if __name__ == "__main__":
    main()
