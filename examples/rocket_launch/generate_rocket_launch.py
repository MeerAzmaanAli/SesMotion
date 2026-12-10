"""Generates an animated flat-vector rocket launch (4:5, 1080x1350, 30fps, 6s)
with ignition rumble, accelerating liftoff, flickering exhaust, and procedural billowing smoke.
"""

import json
import math
import pathlib
import random
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
OUT_PROJ = HERE / "rocket_launch.ses.json"

DUR = 6.0
BG = "#F4F3F1"
BODY_L = "#F3EFE4"
BODY_R = "#C9C1C6"
RED_L = "#D11D2D"
RED_R = "#9E0B1A"
DARK = "#232B38"
GLASS = "#D5E3F0"
FLAME_OUT = "#FDE047"
FLAME_IN = "#FEF9C3"
PLUME = "#F7D7B2"
SMOKE_LIGHT = "#E2DCD5"
SMOKE_MID = "#C9C0B9"
SMOKE_DARK = "#9E948E"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "track": {
            "prop": prop,
            "keyframes": [{"t": round(t, 3), "value": v, "ease": ease} for t, v in points],
        }
    }


def rocket_y_at(t: float) -> float:
    """Pad hold/rumble 0..1.4s, then accelerating ease-in ascent 1.4..6.0s."""
    if t <= 1.4:
        return 66.0 - 0.5 * math.sin(t * 20.0) * 0.2
    u = (t - 1.4) / (DUR - 1.4)
    return 66.0 - 96.0 * (u ** 2.2)


def build_commands():
    rng = random.Random(42)
    cmds = [
        {"cmd": "add", "id": "bg", "type": "rect", "props": {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": BG}},
        {"cmd": "add", "id": "ground_line", "type": "rect", "props": {"x": "50%", "y": "98.5%", "width": "100%", "height": "3%", "fill": "#78716C"}},
    ]

    # 1. Tapered warm peach exhaust plume (narrow at nozzle, flaring into the smoke cloud)
    plume_y_pts = []
    plume_h_pts = []
    for s in range(25):
        t = (s / 24) * DUR
        ry = rocket_y_at(t)
        nozzle_y = ry + 11.5
        bottom_y = 95.0 if t < 3.0 else min(95.0, nozzle_y + 36.0)
        mid_y = (nozzle_y + bottom_y) * 0.5
        h = max(4.0, bottom_y - nozzle_y)
        plume_y_pts.append((t, f"{mid_y:.2f}%"))
        plume_h_pts.append((t, f"{h:.2f}%"))

    cmds.append({
        "cmd": "add",
        "id": "exhaust_plume",
        "type": "ellipse",
        "props": {"x": "50%", "y": "80%", "width": "14%", "height": "30%", "fill": PLUME},
        "anims": [
            kf("y", plume_y_pts, "linear"),
            kf("height", plume_h_pts, "linear"),
            kf("width", [(0.0, "6%"), (0.5, "13%"), (1.4, "16%"), (3.5, "13%"), (DUR, "9%")], "in_out_cubic"),
        ],
    })

    # 2. Dense procedural billowing smoke puffs (56 staggered puffs: cohesive pad clouds + rising trail)
    smoke_colors = [SMOKE_LIGHT, SMOKE_MID, SMOKE_DARK]
    for i in range(56):
        spawn_t = (i / 56.0) * 4.8
        life = 2.0 + (i % 3) * 0.4
        end_t = min(DUR, spawn_t + life)

        ry_spawn = rocket_y_at(spawn_t)
        nozzle_y = min(92.0, ry_spawn + 13.5)

        side = -1.0 if i % 2 == 0 else 1.0
        spread_x = side * (3.0 + (i % 6) * 5.8 + rng.uniform(0.0, 4.0))
        if spawn_t < 1.8:
            start_x = 50.0 + side * rng.uniform(0.5, 4.5)
            start_y = 93.0 + rng.uniform(-2.0, 2.0)
            end_x = 50.0 + spread_x * 1.45
            end_y = start_y - rng.uniform(2.5, 8.5)
        else:
            start_x = 50.0 + rng.uniform(-2.2, 2.2)
            start_y = nozzle_y + rng.uniform(0.0, 3.5)
            end_x = start_x + spread_x * 0.72
            end_y = min(95.0, start_y + rng.uniform(4.0, 12.0))

        w0 = rng.uniform(6.5, 9.5)
        w1 = w0 * rng.uniform(2.2, 3.1)
        h0 = w0 * 0.8
        h1 = w1 * 0.8

        col = smoke_colors[i % 3]
        if i % 6 == 0 and spawn_t > 0.2:
            col = PLUME

        fade_start = min(DUR, max(spawn_t + 0.25, end_t - 0.45))
        cmds.append({
            "cmd": "add",
            "id": f"smoke_{i}",
            "type": "ellipse",
            "props": {"x": f"{start_x:.1f}%", "y": f"{start_y:.1f}%", "width": f"{w0:.1f}%", "height": f"{h0:.1f}%", "fill": col, "opacity": 0.0},
            "anims": [
                kf("x", [(0.0, f"{start_x:.1f}%"), (spawn_t, f"{start_x:.1f}%"), (end_t, f"{end_x:.1f}%")], "out_cubic"),
                kf("y", [(0.0, f"{start_y:.1f}%"), (spawn_t, f"{start_y:.1f}%"), (end_t, f"{end_y:.1f}%")], "out_cubic"),
                kf("width", [(0.0, f"{w0:.1f}%"), (spawn_t, f"{w0:.1f}%"), (end_t, f"{w1:.1f}%")], "out_cubic"),
                kf("height", [(0.0, f"{h0:.1f}%"), (spawn_t, f"{h0:.1f}%"), (end_t, f"{h1:.1f}%")], "out_cubic"),
                kf("opacity", [(0.0, 0.0), (spawn_t, 0.0), (min(DUR, spawn_t + 0.12), 1.0), (fade_start, 1.0), (end_t, 0.0)], "in_out_cubic"),
            ],
        })

    # 3. Rocket Group (rumble on pad 0..1.4s, then smooth accelerating liftoff)
    rx_pts = []
    ry_pts = []
    for s in range(37):
        t = (s / 36) * DUR
        rumble = 0.45 * math.sin(t * 48.0) if t < 1.8 else 0.15 * math.sin(t * 30.0)
        rx_pts.append((t, f"{50.0 + rumble:.2f}%"))
        ry_pts.append((t, f"{rocket_y_at(t):.2f}%"))

    cmds.append({
        "cmd": "add",
        "id": "rocket",
        "type": "group",
        "props": {"x": "50%", "y": "66%", "width": "28%", "height": "36%"},
        "anims": [
            kf("x", rx_pts, "linear"),
            kf("y", ry_pts, "linear"),
        ],
    })

    # Flickering exhaust flame inside rocket group
    flame_h = [(s * 0.25, f"{20.0 + 6.0 * math.sin(s * 2.3):.1f}%") for s in range(25)]
    cmds.append({
        "cmd": "add",
        "id": "r_flame_out",
        "type": "ellipse",
        "parent": "rocket",
        "props": {"x": "50%", "y": "92%", "width": "16%", "height": "24%", "fill": FLAME_OUT},
        "anims": [kf("height", flame_h, "linear")],
    })
    cmds.append({
        "cmd": "add",
        "id": "r_flame_in",
        "type": "ellipse",
        "parent": "rocket",
        "props": {"x": "50%", "y": "90%", "width": "9%", "height": "15%", "fill": FLAME_IN},
    })

    # Left & Right fins + Nozzle
    cmds.append({"cmd": "add", "id": "r_fin_l", "type": "ellipse", "parent": "rocket", "props": {"x": "22%", "y": "70%", "width": "18%", "height": "32%", "fill": RED_L, "rotation": 18.0}})
    cmds.append({"cmd": "add", "id": "r_fin_r", "type": "ellipse", "parent": "rocket", "props": {"x": "78%", "y": "70%", "width": "18%", "height": "32%", "fill": RED_R, "rotation": -18.0}})
    cmds.append({"cmd": "add", "id": "r_nozzle", "type": "rect", "parent": "rocket", "props": {"x": "50%", "y": "81%", "width": "24%", "height": "6%", "fill": DARK, "corner_radius": 4.0}})

    # Split-shaded fuselage (left lit + right shadow) + sleek nose cone
    cmds.append({"cmd": "add", "id": "r_nose_l", "type": "ellipse", "parent": "rocket", "props": {"x": "50%", "y": "16%", "width": "23%", "height": "28%", "fill": RED_L}})
    cmds.append({"cmd": "add", "id": "r_nose_r", "type": "ellipse", "parent": "rocket", "props": {"x": "53%", "y": "17%", "width": "16%", "height": "25%", "fill": RED_R}})
    cmds.append({"cmd": "add", "id": "r_body_l", "type": "ellipse", "parent": "rocket", "props": {"x": "44%", "y": "48%", "width": "34%", "height": "66%", "fill": BODY_L}})
    cmds.append({"cmd": "add", "id": "r_body_r", "type": "ellipse", "parent": "rocket", "props": {"x": "56%", "y": "48%", "width": "34%", "height": "66%", "fill": BODY_R}})

    # Panel seam + Center fin + Porthole window
    cmds.append({"cmd": "add", "id": "r_seam", "type": "rect", "parent": "rocket", "props": {"x": "50%", "y": "62%", "width": "38%", "height": "1.2%", "fill": DARK}})
    cmds.append({"cmd": "add", "id": "r_fin_c", "type": "ellipse", "parent": "rocket", "props": {"x": "50%", "y": "71%", "width": "8%", "height": "28%", "fill": RED_L}})
    cmds.append({"cmd": "add", "id": "r_win_rim", "type": "ellipse", "parent": "rocket", "props": {"x": "50%", "y": "38%", "width": "22%", "height": "13.5%", "fill": DARK}})
    cmds.append({"cmd": "add", "id": "r_win_glass", "type": "ellipse", "parent": "rocket", "props": {"x": "50%", "y": "38%", "width": "15%", "height": "9.2%", "fill": GLASS}})
    cmds.append({"cmd": "add", "id": "r_win_glint", "type": "ellipse", "parent": "rocket", "props": {"x": "47%", "y": "36%", "width": "5%", "height": "3%", "fill": "#FFFFFF"}})

    return cmds


def main():
    subprocess.run([SES_EXE, "new", str(OUT_PROJ), "--ratio", "4:5", "--fps", "30", "--theme", "warm"], check=True)
    cmds = build_commands()
    for i in range(0, len(cmds), 8):
        batch = cmds[i : i + 8]
        subprocess.run([SES_EXE, "apply", str(OUT_PROJ), "--commands", json.dumps(batch)], check=True, stdout=subprocess.DEVNULL)

    proj = json.loads(OUT_PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = DUR
    OUT_PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")
    print(f"Generated {OUT_PROJ} ({len(cmds)} items, {DUR}s @ 1080x1350).")


if __name__ == "__main__":
    main()
