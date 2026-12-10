"""Generates 'The Strike' (9:16, 30fps, 10s, 9 phases) for SesMotion."""

import json
import math
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
OUT_PROJ = ROOT / "examples" / "the_strike.ses.json"

# Warm no-blue palette
SKY_TOP = "#A83814"
SKY_BOT = "#E87A24"
SUN_GLOW = "#F6B352"
TURF = "#5C6B2E"
TURF_DARK = "#4A5723"
CREAM = "#FDF6E3"
BALL_WHITE = "#F5EFE0"
MAROON = "#6E1D2A"
SKIN = "#D99B66"
OUTLINE = "#23140E"
CROWD_DARK = "#2B1914"
ORANGE_ACCENT = "#F28C28"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "prop": prop,
        "keyframes": [{"at": round(t, 3), "value": v, "ease": ease} for t, v in points],
    }


def add_item(scene, item_id, item_type, props, parent=None, anims=None, tracks=None):
    cmd = {
        "cmd": "add",
        "scene": scene,
        "id": item_id,
        "type": item_type,
        "props": props,
    }
    if parent:
        cmd["parent"] = parent
    if anims:
        cmd["anims"] = anims
    if tracks:
        cmd["tracks"] = tracks
    return cmd


def backdrop(scene, prefix, sky_color=SKY_BOT, turf_y="74%", turf_h="52%", crowd_shift=0.0):
    cmds = [
        add_item(scene, f"{prefix}_sky", "rect", {
            "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": sky_color
        }),
        add_item(scene, f"{prefix}_sun", "ellipse", {
            "x": "72%", "y": "28%", "width": "38%", "height": "21.375%", "fill": SUN_GLOW
        }),
        add_item(scene, f"{prefix}_crowd", "rect", {
            "x": f"{50.0 + crowd_shift}%", "y": "46%", "width": "120%", "height": "8%",
            "fill": CROWD_DARK, "stroke": OUTLINE, "stroke_width": 4.0
        }),
        add_item(scene, f"{prefix}_turf", "rect", {
            "x": "50%", "y": turf_y, "width": "110%", "height": turf_h,
            "fill": TURF, "stroke": OUTLINE, "stroke_width": 6.0
        }),
    ]
    # Phone light dots in crowd
    for i, lx in enumerate([16, 28, 41, 57, 69, 83]):
        cmds.append(add_item(scene, f"{prefix}_light_{i}", "ellipse", {
            "x": f"{lx}%", "y": f"{44 + (i % 2) * 2}%", "width": "1.6%", "height": "0.9%",
            "fill": CREAM
        }, anims=[{"preset": "fade_in", "at": (i * 0.12) % 0.6, "dur": 0.25, "ease": "linear"}]))
    return cmds


def goal_posts(scene, prefix, gx=68.0, gy=41.0, gw=44.0, gh=16.0, slide_up=False, shake=False):
    anims = [{"preset": "slide_up", "at": 0.0, "dur": 0.55, "ease": "out_back"}] if slide_up else None
    net_anims = [{"preset": "fade_in", "at": 0.35, "dur": 0.45, "ease": "out_cubic"}] if slide_up else None
    tracks = None
    if shake:
        tracks = [kf("x", [(0.0, f"{gx}%"), (0.06, f"{gx - 0.3}%"), (0.12, f"{gx + 0.3}%"), (0.2, f"{gx}%")], "linear")]
    cmds = [
        add_item(scene, f"{prefix}_net", "rect", {
            "x": f"{gx}%", "y": f"{gy}%", "width": f"{gw}%", "height": f"{gh}%",
            "fill": "#FDF6E333", "stroke": CREAM, "stroke_width": 3.0
        }, anims=net_anims),
        add_item(scene, f"{prefix}_post_l", "rect", {
            "x": f"{gx - gw / 2}%", "y": f"{gy}%", "width": "2.2%", "height": f"{gh}%",
            "fill": CREAM, "stroke": OUTLINE, "stroke_width": 5.0
        }, anims=anims, tracks=tracks),
        add_item(scene, f"{prefix}_post_r", "rect", {
            "x": f"{gx + gw / 2}%", "y": f"{gy}%", "width": "2.2%", "height": f"{gh}%",
            "fill": CREAM, "stroke": OUTLINE, "stroke_width": 5.0
        }, anims=anims, tracks=tracks),
        add_item(scene, f"{prefix}_crossbar", "rect", {
            "x": f"{gx}%", "y": f"{gy - gh / 2}%", "width": f"{gw + 2.4}%", "height": "1.6%",
            "fill": CREAM, "stroke": OUTLINE, "stroke_width": 5.0
        }, anims=anims, tracks=tracks),
    ]
    return cmds


def striker_rig(scene, prefix, x_pct, y_pct, lean_deg=0.0, leg_r_deg=0.0, arm_deg=0.0, tracks=None, scale="100%"):
    # Group root for striker
    cmds = [
        add_item(scene, f"{prefix}_man", "group", {
            "x": f"{x_pct}%", "y": f"{y_pct}%", "width": "22%", "height": "22%",
            "rotation": lean_deg
        }, tracks=tracks),
        # Left leg (planted)
        add_item(scene, f"{prefix}_leg_l", "rect", {
            "x": "42%", "y": "76%", "width": "14%", "height": "32%",
            "fill": CREAM, "stroke": OUTLINE, "stroke_width": 6.0, "corner_radius": 8.0
        }, parent=f"{prefix}_man"),
        # Right leg (kicking)
        add_item(scene, f"{prefix}_leg_r", "rect", {
            "x": "58%", "y": "76%", "width": "14%", "height": "32%",
            "fill": CREAM, "stroke": OUTLINE, "stroke_width": 6.0, "corner_radius": 8.0,
            "rotation": leg_r_deg
        }, parent=f"{prefix}_man"),
        # Torso (maroon kit)
        add_item(scene, f"{prefix}_torso", "rect", {
            "x": "50%", "y": "46%", "width": "34%", "height": "34%",
            "fill": MAROON, "stroke": OUTLINE, "stroke_width": 6.0, "corner_radius": 12.0
        }, parent=f"{prefix}_man"),
        # Arms
        add_item(scene, f"{prefix}_arm_l", "rect", {
            "x": "26%", "y": "46%", "width": "12%", "height": "26%",
            "fill": MAROON, "stroke": OUTLINE, "stroke_width": 5.0, "corner_radius": 6.0,
            "rotation": arm_deg
        }, parent=f"{prefix}_man"),
        add_item(scene, f"{prefix}_arm_r", "rect", {
            "x": "74%", "y": "46%", "width": "12%", "height": "26%",
            "fill": MAROON, "stroke": OUTLINE, "stroke_width": 5.0, "corner_radius": 6.0,
            "rotation": -arm_deg
        }, parent=f"{prefix}_man"),
        # Head
        add_item(scene, f"{prefix}_head", "ellipse", {
            "x": "50%", "y": "18%", "width": "24%", "height": "20%",
            "fill": SKIN, "stroke": OUTLINE, "stroke_width": 6.0
        }, parent=f"{prefix}_man"),
    ]
    return cmds


def ball_item(scene, item_id, x_pct, y_pct, w_pct=7.5, h_pct=4.22, tracks=None, anims=None):
    return add_item(scene, item_id, "ellipse", {
        "x": f"{x_pct}%", "y": f"{y_pct}%", "width": f"{w_pct}%", "height": f"{h_pct}%",
        "fill": BALL_WHITE, "stroke": OUTLINE, "stroke_width": 6.0
    }, tracks=tracks, anims=anims)


def build_commands():
    cmds = []

    # P1: 0.0-1.2s Establish
    cmds += backdrop("intro", "p1", SKY_BOT)
    cmds += goal_posts("intro", "p1", gx=68.0, gy=41.0, slide_up=True)
    cmds += striker_rig("intro", "p1", 20.0, 62.0, tracks=[
        kf("y", [(0.0, "62%"), (0.3, "61.2%"), (0.6, "62%"), (0.9, "61.2%"), (1.2, "62%")], "in_out_cubic")
    ])
    cmds.append(ball_item("intro", "p1_ball", 29.0, 72.0))

    # P2: 1.2-3.0s Run-up (1.8s)
    cmds.append({"cmd": "scene_add", "id": "p2_runup", "duration": 1.8, "transition": {"kind": "fade", "duration": 0.15}})
    cmds += backdrop("p2_runup", "p2", SKY_BOT, crowd_shift=-2.0)
    cmds += goal_posts("p2_runup", "p2", gx=72.0, gy=41.0)
    # Speed lines
    for i, sy in enumerate([54, 60, 66]):
        cmds.append(add_item("p2_runup", f"p2_streak_{i}", "line", {
            "x": "10%", "y": f"{sy}%", "x2": "16%", "y2": "0%", "stroke": CREAM, "stroke_width": 4.0
        }, anims=[{"preset": "draw_on", "at": 0.1 * i, "dur": 0.5, "ease": "out_cubic"}]))
    cmds += striker_rig("p2_runup", "p2", 22.0, 62.0, lean_deg=12.0, arm_deg=30.0, tracks=[
        kf("x", [(0.0, "22%"), (1.8, "48%")], "in_out_cubic")
    ])
    cmds.append(ball_item("p2_runup", "p2_ball", 30.0, 72.0, tracks=[
        kf("x", [(0.0, "30%"), (0.9, "43%"), (1.8, "56%")], "in_out_cubic")
    ]))

    # P3: 3.0-3.6s Plant and wind-up (0.6s)
    cmds.append({"cmd": "scene_add", "id": "p3_windup", "duration": 0.6, "transition": {"kind": "cut", "duration": 0.0}})
    cmds += backdrop("p3_windup", "p3", SKY_TOP)
    cmds += goal_posts("p3_windup", "p3", gx=72.0, gy=41.0)
    cmds.append(add_item("p3_windup", "p3_dust", "ellipse", {
        "x": "48%", "y": "73%", "width": "14%", "height": "4%", "stroke": CREAM, "stroke_width": 4.0
    }, anims=[{"preset": "scale_pop", "at": 0.0, "dur": 0.5, "ease": "out_cubic"}]))
    cmds += striker_rig("p3_windup", "p3", 48.0, 62.0, lean_deg=-8.0, leg_r_deg=-70.0, arm_deg=55.0)
    cmds.append(ball_item("p3_windup", "p3_ball", 57.0, 72.0))

    # P4: 3.6-4.4s The strike (0.8s)
    cmds.append({"cmd": "scene_add", "id": "p4_strike", "duration": 0.8, "transition": {"kind": "cut", "duration": 0.0}})
    cmds += backdrop("p4_strike", "p4", SKY_TOP)
    cmds += goal_posts("p4_strike", "p4", gx=72.0, gy=41.0)
    cmds += striker_rig("p4_strike", "p4", 50.0, 62.0, lean_deg=14.0, leg_r_deg=45.0, arm_deg=-40.0)
    cmds.append(add_item("p4_strike", "p4_burst", "ellipse", {
        "x": "59%", "y": "71%", "width": "22%", "height": "12%", "fill": CREAM
    }, anims=[
        {"preset": "scale_pop", "at": 0.0, "dur": 0.12, "ease": "out_back"},
        {"preset": "fade_out", "at": 0.12, "dur": 0.15, "ease": "linear"}
    ]))
    cmds.append(ball_item("p4_strike", "p4_ball", 59.0, 71.0, tracks=[
        kf("x", [(0.0, "59%"), (0.8, "66%")], "out_cubic"),
        kf("y", [(0.0, "71%"), (0.8, "56%")], "out_cubic")
    ]))
    cmds.append(add_item("p4_strike", "p4_boom", "text", {
        "x": "50%", "y": "30%", "width": "70%", "height": "14%",
        "text": "BOOM!", "size": 110.0, "fill": CREAM, "align": "center"
    }, anims=[
        {"preset": "scale_pop", "at": 0.0, "dur": 0.25, "ease": "out_back"},
        {"preset": "fade_out", "at": 0.45, "dur": 0.35, "ease": "linear"}
    ]))

    # P5: 4.4-5.4s Flight (1.0s)
    cmds.append({"cmd": "scene_add", "id": "p5_flight", "duration": 1.0, "transition": {"kind": "cut", "duration": 0.0}})
    cmds += backdrop("p5_flight", "p5", SKY_BOT)
    cmds += goal_posts("p5_flight", "p5", gx=62.0, gy=40.0)
    cmds += striker_rig("p5_flight", "p5", 26.0, 64.0, lean_deg=8.0, leg_r_deg=20.0)
    cmds.append(add_item("p5_flight", "p5_trail", "line", {
        "x": "38%", "y": "60%", "x2": "34%", "y2": "-24%", "stroke": CREAM, "stroke_width": 8.0
    }, anims=[{"preset": "draw_on", "at": 0.0, "dur": 0.8, "ease": "out_cubic"}]))
    cmds.append(ball_item("p5_flight", "p5_ball", 40.0, 58.0, tracks=[
        kf("x", [(0.0, "40%"), (0.5, "58%"), (1.0, "76%")], "out_cubic"),
        kf("y", [(0.0, "58%"), (0.5, "42%"), (1.0, "34%")], "out_cubic"),
        kf("rotation", [(0.0, 0.0), (1.0, 720.0)], "linear"),
    ]))

    # P6: 5.4-6.2s Net hit (0.8s)
    cmds.append({"cmd": "scene_add", "id": "p6_nethit", "duration": 0.8, "transition": {"kind": "cut", "duration": 0.0}})
    cmds += backdrop("p6_nethit", "p6", SKY_TOP)
    cmds += goal_posts("p6_nethit", "p6", gx=54.0, gy=40.0, gw=56.0, gh=20.0, shake=True)
    cmds.append(add_item("p6_nethit", "p6_shockwave", "ellipse", {
        "x": "74%", "y": "33%", "width": "18%", "height": "10%", "stroke": CREAM, "stroke_width": 6.0
    }, anims=[
        {"preset": "scale_pop", "at": 0.0, "dur": 0.5, "ease": "out_cubic"},
        {"preset": "fade_out", "at": 0.35, "dur": 0.45, "ease": "linear"}
    ]))
    cmds.append(ball_item("p6_nethit", "p6_ball", 74.0, 33.0, w_pct=5.5, h_pct=3.1, tracks=[
        kf("y", [(0.0, "33%"), (0.15, "33%"), (0.8, "47%")], "out_cubic")
    ]))

    # P7: 6.2-7.4s Turn and react (1.2s)
    cmds.append({"cmd": "scene_add", "id": "p7_react", "duration": 1.2, "transition": {"kind": "fade", "duration": 0.2}})
    cmds += backdrop("p7_react", "p7", SKY_BOT)
    cmds.append(add_item("p7_react", "p7_rays", "ellipse", {
        "x": "50%", "y": "54%", "width": "68%", "height": "38%", "fill": "#F6B35244"
    }, anims=[{"preset": "scale_pop", "at": 0.0, "dur": 0.8, "ease": "out_cubic"}]))
    cmds += striker_rig("p7_react", "p7", 50.0, 58.0, arm_deg=70.0, tracks=[
        kf("y", [(0.0, "56%"), (1.2, "62%")], "in_out_cubic")
    ])

    # P8: 7.4-9.5s The "Siuuu" celebration (2.1s)
    cmds.append({"cmd": "scene_add", "id": "p8_siuuu", "duration": 2.1, "transition": {"kind": "cut", "duration": 0.0}})
    cmds += backdrop("p8_siuuu", "p8", SKY_BOT)
    cmds += striker_rig("p8_siuuu", "p8", 50.0, 62.0, arm_deg=45.0, tracks=[
        kf("y", [(0.0, "64%"), (0.55, "42%"), (1.1, "62%"), (2.1, "62%")], "in_out_cubic"),
        kf("rotation", [(0.0, 0.0), (0.3, 0.0), (0.9, 180.0), (1.1, 0.0)], "in_out_cubic")
    ])
    cmds.append(add_item("p8_siuuu", "p8_dust_land", "ellipse", {
        "x": "50%", "y": "73%", "width": "24%", "height": "5%", "stroke": CREAM, "stroke_width": 5.0
    }, anims=[{"preset": "scale_pop", "at": 1.05, "dur": 0.5, "ease": "out_cubic"}]))
    # Confetti bursts
    for i, (cx, col) in enumerate([(18, CREAM), (32, ORANGE_ACCENT), (44, MAROON), (58, CREAM), (72, ORANGE_ACCENT), (84, MAROON)]):
        cmds.append(add_item("p8_siuuu", f"p8_conf_{i}", "rect", {
            "x": f"{cx}%", "y": "24%", "width": "2.4%", "height": "1.6%", "fill": col, "stroke": OUTLINE, "stroke_width": 2.0
        }, tracks=[
            kf("y", [(1.0, "24%"), (2.1, f"{68 + (i % 3) * 6}%")], "out_cubic"),
            kf("rotation", [(1.0, 0.0), (2.1, 180.0 if i % 2 == 0 else -180.0)], "linear")
        ]))
    cmds.append(add_item("p8_siuuu", "p8_siuuu_txt", "text", {
        "x": "50%", "y": "24%", "width": "86%", "height": "14%",
        "text": "SIUUU!", "size": 116.0, "fill": CREAM, "align": "center"
    }, anims=[{"preset": "per_letter", "at": 1.0, "dur": 0.85, "ease": "out_back"}]))

    # P9: 9.5-10.0s Outro hold (0.5s)
    cmds.append({"cmd": "scene_add", "id": "p9_outro", "duration": 0.5, "transition": {"kind": "fade", "duration": 0.15}})
    cmds += backdrop("p9_outro", "p9", SKY_TOP)
    cmds += striker_rig("p9_outro", "p9", 50.0, 62.0, arm_deg=45.0)
    cmds.append(add_item("p9_outro", "p9_siuuu_hold", "text", {
        "x": "50%", "y": "24%", "width": "86%", "height": "14%",
        "text": "SIUUU!", "size": 116.0, "fill": CREAM, "align": "center"
    }))
    cmds.append(add_item("p9_outro", "p9_endcard", "text", {
        "x": "50%", "y": "84%", "width": "80%", "height": "8%",
        "text": "@SESMOTION · THE STRIKE", "size": 34.0, "fill": CREAM, "align": "center"
    }, anims=[{"preset": "fade_in", "at": 0.0, "dur": 0.35, "ease": "out_cubic"}]))

    return cmds


def main():
    subprocess.run([SES_EXE, "new", str(OUT_PROJ), "--ratio", "9:16", "--fps", "30", "--theme", "warm"], check=True)
    cmds = build_commands()
    for i in range(0, len(cmds), 25):
        batch = cmds[i : i + 25]
        subprocess.run([SES_EXE, "apply", str(OUT_PROJ), "--commands", json.dumps(batch)], check=True)
    # Set P1 Establish duration to 1.2s so total reel is exact 10.0s (300 frames)
    proj = json.loads(OUT_PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = 1.2
    OUT_PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")
    print(f"Generated {OUT_PROJ} with {len(cmds)} commands across {len(proj['scenes'])} scenes.")


if __name__ == "__main__":
    main()
