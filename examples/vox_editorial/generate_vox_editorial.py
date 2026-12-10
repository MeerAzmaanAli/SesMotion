"""Generates a 14-second, 9:16 (1080x1920, 30fps) Vox/Editorial kinetic reel
matching the reference video's tight typography, polarity flips, tilted grid, and tactile collage props.
"""

import json
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
OUT_PROJ = HERE / "vox_editorial.ses.json"
ASSETS = HERE / "assets"

PAPER = "#FBF7F0"
DARK = "#080808"
GRID_LINE = "#E8E1D5"
INK = "#161514"
MUTED = "#78716C"
RED = "#EF2B2D"
RIBBON = "#C7C3BB"
PURPLE = "#9333EA"
TAPE = "#C59B57"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "track": {
            "prop": prop,
            "keyframes": [{"t": round(t, 3), "value": v, "ease": ease} for t, v in points],
        }
    }


def add_item(scene, item_id, item_type, props, parent=None, anims=None):
    cmd = {"cmd": "add", "scene": scene, "id": item_id, "type": item_type, "props": props}
    if parent:
        cmd["parent"] = parent
    if anims:
        cmd["anims"] = anims
    return cmd


def add_hud(scene, prefix):
    cmds = []
    # Upper-right barcode
    bars = [0.6, 0.3, 1.1, 0.4, 0.8, 0.3, 0.5, 1.2, 0.4, 0.7, 0.3, 0.9]
    bx = 60.0
    for i, bw in enumerate(bars):
        cmds.append(add_item(scene, f"{prefix}_bar_{i}", "rect", {
            "x": f"{bx:.1f}%", "y": "18%", "width": f"{bw}%", "height": "4.2%", "fill": INK
        }))
        bx += bw + 0.75
    # Bottom 4K editorial stamp
    cmds.append(add_item(scene, f"{prefix}_hud_box", "rect", {
        "x": "60%", "y": "86%", "width": "28%", "height": "2.2%",
        "fill": PAPER, "stroke": MUTED, "stroke_width": 1.5, "corner_radius": 4.0
    }))
    cmds.append(add_item(scene, f"{prefix}_hud_txt", "text", {
        "x": "60%", "y": "86%", "width": "26%", "height": "1.8%",
        "text": "HD | EDITORIAL · 4K", "size": 17.0, "font": "JetBrainsMono", "fill": MUTED, "align": "center"
    }))
    return cmds


def add_grid(scene, prefix, rot=0.0):
    cmds = []
    cmds.append(add_item(scene, f"{prefix}_grid", "group", {
        "x": "50%", "y": "50%", "width": "54%", "height": "30.4%", "rotation": rot
    }))
    for i in range(6):
        p = i * 20.0
        cmds.append(add_item(scene, f"{prefix}_gv_{i}", "line", {
            "x": f"{p:.1f}%", "y": "0%", "x2": "0%", "y2": "100%", "stroke": GRID_LINE, "stroke_width": 1.5
        }, parent=f"{prefix}_grid"))
        cmds.append(add_item(scene, f"{prefix}_gh_{i}", "line", {
            "x": "0%", "y": f"{p:.1f}%", "x2": "100%", "y2": "0%", "stroke": GRID_LINE, "stroke_width": 1.5
        }, parent=f"{prefix}_grid"))
    return cmds


def build_commands():
    cmds = []

    # ------------------------------------------------------------------
    # SCENE 1 (0.0 - 2.2s): "You've got the ideas" + 3D-shaded lightbulb
    # ------------------------------------------------------------------
    cmds.append(add_item("intro", "s1_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": PAPER}))
    cmds += add_grid("intro", "s1")
    cmds += add_hud("intro", "s1")

    # Left-cropped 3D lightbulb + fluttering 3D butterfly
    cmds.append(add_item("intro", "s1_bulb", "image", {
        "x": "14%", "y": "58%", "width": "58%", "height": "38%",
        "src": (ASSETS / "lightbulb.png").as_posix(), "fit": "contain"
    }, anims=[{"preset": "slide_right", "at": 0.0, "dur": 0.5, "ease": "out_cubic"}]))

    # Tight lockup
    cmds.append(add_item("intro", "s1_t1", "text", {
        "x": "58%", "y": "39%", "width": "64%", "height": "7%",
        "text": "You've got the", "size": 58.0, "font": "Outfit", "fill": INK, "align": "left"
    }, anims=[{"preset": "per_word", "at": 0.15, "dur": 0.55, "ease": "out_cubic"}]))
    cmds.append(add_item("intro", "s1_t2", "text", {
        "x": "58%", "y": "45%", "width": "64%", "height": "11%",
        "text": "ideas", "size": 116.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "left"
    }, anims=[{"preset": "scale_pop", "at": 0.55, "dur": 0.4, "ease": "out_back"}]))
    cmds.append(add_item("intro", "s1_butterfly", "image", {
        "x": "74%", "y": "50%", "width": "14%", "height": "8%",
        "src": (ASSETS / "butterfly.png").as_posix(), "fit": "contain"
    }, anims=[
        kf("x", [(0.6, "74%"), (1.4, "78%"), (2.2, "75%")], "in_out_cubic"),
        kf("y", [(0.6, "52%"), (1.4, "46%"), (2.2, "48%")], "in_out_cubic"),
    ]))

    # ------------------------------------------------------------------
    # SCENE 2 (2.2 - 4.2s): POLARITY FLIP TO BLACK — "But your growth?"
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s2_invert", "duration": 2.0, "transition": {"kind": "cut", "duration": 0.0}})
    cmds.append(add_item("s2_invert", "s2_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": DARK}))
    # Suit silhouette + tie
    cmds.append(add_item("s2_invert", "s2_suit", "ellipse", {
        "x": "50%", "y": "68%", "width": "62%", "height": "46%", "fill": "#1C1917", "stroke": "#44403C", "stroke_width": 3.0
    }, anims=[{"preset": "slide_up", "at": 0.0, "dur": 0.45, "ease": "out_cubic"}]))
    cmds.append(add_item("s2_invert", "s2_shirt", "rect", {
        "x": "50%", "y": "53%", "width": "14%", "height": "16%", "fill": "#F5F5F4"
    }, anims=[{"preset": "fade_in", "at": 0.05, "dur": 0.35, "ease": "out_cubic"}]))
    cmds.append(add_item("s2_invert", "s2_tie", "rect", {
        "x": "50%", "y": "57%", "width": "4%", "height": "18%", "fill": "#292524", "corner_radius": 4.0
    }))
    # White circle head holding the tight headline
    cmds.append(add_item("s2_invert", "s2_head", "ellipse", {
        "x": "50%", "y": "30%", "width": "54%", "height": "30.4%", "fill": "#FFFFFF"
    }, anims=[{"preset": "scale_pop", "at": 0.05, "dur": 0.45, "ease": "out_back"}]))
    cmds.append(add_item("s2_invert", "s2_t1", "text", {
        "x": "50%", "y": "26.5%", "width": "48%", "height": "6%",
        "text": "But your", "size": 56.0, "font": "Outfit", "fill": INK, "align": "center"
    }, anims=[{"preset": "fade_in", "at": 0.25, "dur": 0.35, "ease": "out_cubic"}]))
    cmds.append(add_item("s2_invert", "s2_t2", "text", {
        "x": "50%", "y": "33%", "width": "48%", "height": "9%",
        "text": "growth?", "size": 86.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.45, "dur": 0.4, "ease": "out_back"}]))
    cmds.append(add_item("s2_invert", "s2_still", "text", {
        "x": "28%", "y": "84%", "width": "34%", "height": "7%",
        "text": "still...", "size": 68.0, "font": "Outfit-Bold", "fill": "#A8A29E", "align": "left"
    }, anims=[{"preset": "fade_in", "at": 0.85, "dur": 0.4, "ease": "out_cubic"}]))

    # ------------------------------------------------------------------
    # SCENE 3 (4.2 - 6.2s): TILTED RIBBON — "is just noise"
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s3_noise", "duration": 2.0, "transition": {"kind": "cut", "duration": 0.0}})
    cmds.append(add_item("s3_noise", "s3_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": PAPER}))
    cmds.append(add_item("s3_noise", "s3_ribbon", "ellipse", {
        "x": "18%", "y": "50%", "width": "84%", "height": "115%", "fill": "#00000000", "stroke": RIBBON, "stroke_width": 66.0
    }))
    cmds += add_grid("s3_noise", "s3", rot=-8.0)
    # Tilted -8 deg lockup
    cmds.append(add_item("s3_noise", "s3_lockup", "group", {
        "x": "50%", "y": "46%", "width": "86%", "height": "18%", "rotation": -8.0
    }))
    cmds.append(add_item("s3_noise", "s3_t1", "text", {
        "x": "28%", "y": "35%", "width": "40%", "height": "45%",
        "text": "is just", "size": 62.0, "font": "Outfit", "fill": INK, "align": "right"
    }, parent="s3_lockup", anims=[{"preset": "fade_in", "at": 0.1, "dur": 0.35, "ease": "out_cubic"}]))
    cmds.append(add_item("s3_noise", "s3_t2", "text", {
        "x": "72%", "y": "35%", "width": "46%", "height": "60%",
        "text": "noise", "size": 112.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "left"
    }, parent="s3_lockup", anims=[{"preset": "scale_pop", "at": 0.3, "dur": 0.4, "ease": "out_back"}]))
    # 3D clown emoji on ribbon
    cmds.append(add_item("s3_noise", "s3_clown", "image", {
        "x": "50%", "y": "58%", "width": "34%", "height": "19%",
        "src": (ASSETS / "clown.png").as_posix(), "fit": "contain"
    }, anims=[{"preset": "scale_pop", "at": 0.2, "dur": 0.45, "ease": "out_back"}]))

    # ------------------------------------------------------------------
    # SCENE 4 (6.2 - 8.0s): TACTILE PINNED CARD — "Value"
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s4_pin", "duration": 1.8, "transition": {"kind": "fade", "duration": 0.2}})
    cmds.append(add_item("s4_pin", "s4_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "#FFFFFF"}))
    cmds.append(add_item("s4_pin", "s4_card_sh", "rect", {
        "x": "51.5%", "y": "51%", "width": "32%", "height": "22%", "fill": "#0000001A", "corner_radius": 4.0
    }))
    cmds.append(add_item("s4_pin", "s4_card", "rect", {
        "x": "50%", "y": "50%", "width": "32%", "height": "22%", "fill": "#D4D4D8", "corner_radius": 4.0
    }, anims=[{"preset": "scale_pop", "at": 0.0, "dur": 0.45, "ease": "out_back"}]))
    cmds.append(add_item("s4_pin", "s4_pin_img", "image", {
        "x": "53%", "y": "38.5%", "width": "10%", "height": "6%",
        "src": (ASSETS / "pushpin.png").as_posix(), "fit": "contain"
    }, anims=[{"preset": "scale_pop", "at": 0.2, "dur": 0.35, "ease": "out_back"}]))
    cmds.append(add_item("s4_pin", "s4_val", "text", {
        "x": "50%", "y": "44%", "width": "28%", "height": "6%",
        "text": "Value", "size": 58.0, "font": "Outfit-Bold", "weight": 700, "fill": "#FFFFFF", "align": "center"
    }))
    cmds.append(add_item("s4_pin", "s4_line", "rect", {
        "x": "50%", "y": "49%", "width": "22%", "height": "0.6%", "fill": "#A1A1AA"
    }))

    # ------------------------------------------------------------------
    # SCENE 5 (8.0 - 10.0s): STARK CONTRAST — "Creators don't reward effort"
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s5_effort", "duration": 2.0, "transition": {"kind": "cut", "duration": 0.0}})
    cmds.append(add_item("s5_effort", "s5_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": PAPER}))
    cmds.append(add_item("s5_effort", "s5_hero", "text", {
        "x": "50%", "y": "44.5%", "width": "88%", "height": "13%",
        "text": "Creators", "size": 128.0, "font": "Lora-BoldItalic", "weight": 700, "fill": PURPLE, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.05, "dur": 0.45, "ease": "out_back"}]))
    cmds.append(add_item("s5_effort", "s5_w1", "text", {
        "x": "22%", "y": "53.5%", "width": "26%", "height": "6%",
        "text": "don't", "size": 50.0, "font": "Outfit", "fill": INK, "align": "right"
    }, anims=[{"preset": "fade_in", "at": 0.25, "dur": 0.3, "ease": "out_cubic"}]))
    cmds.append(add_item("s5_effort", "s5_w2", "text", {
        "x": "53%", "y": "53%", "width": "38%", "height": "8%",
        "text": "reward", "size": 84.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.45, "dur": 0.4, "ease": "out_back"}]))
    cmds.append(add_item("s5_effort", "s5_w3", "text", {
        "x": "80%", "y": "53.5%", "width": "24%", "height": "6%",
        "text": "effort", "size": 50.0, "font": "Outfit", "fill": MUTED, "align": "left"
    }, anims=[{"preset": "fade_in", "at": 0.65, "dur": 0.3, "ease": "out_cubic"}]))

    # ------------------------------------------------------------------
    # SCENE 6 (10.0 - 12.0s): TIGHT LOCKUP — "It rewards strategy"
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s6_strategy", "duration": 2.0, "transition": {"kind": "cut", "duration": 0.0}})
    cmds.append(add_item("s6_strategy", "s6_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": PAPER}))
    cmds.append(add_item("s6_strategy", "s6_t1", "text", {
        "x": "50%", "y": "44.5%", "width": "72%", "height": "6%",
        "text": "It rewards", "size": 62.0, "font": "Outfit", "fill": INK, "align": "center"
    }, anims=[{"preset": "fade_in", "at": 0.1, "dur": 0.35, "ease": "out_cubic"}]))
    cmds.append(add_item("s6_strategy", "s6_t2", "text", {
        "x": "50%", "y": "51.5%", "width": "88%", "height": "14%",
        "text": "strategy", "size": 134.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.35, "dur": 0.45, "ease": "out_back"}]))

    # ------------------------------------------------------------------
    # SCENE 7 (12.0 - 14.0s): TACTILE KEYBOARD + MASKING TAPE + HUD
    # ------------------------------------------------------------------
    cmds.append({"cmd": "scene_add", "id": "s7_keyboard", "duration": 2.0, "transition": {"kind": "slide", "duration": 0.25}})
    cmds.append(add_item("s7_keyboard", "s7_bg", "rect", {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": PAPER}))
    cmds += add_hud("s7_keyboard", "s7")
    cmds.append(add_item("s7_keyboard", "s7_t1", "text", {
        "x": "50%", "y": "33%", "width": "80%", "height": "7%",
        "text": "Make every frame", "size": 58.0, "font": "Outfit", "fill": INK, "align": "center"
    }, anims=[{"preset": "per_word", "at": 0.1, "dur": 0.5, "ease": "out_cubic"}]))
    cmds.append(add_item("s7_keyboard", "s7_t2", "text", {
        "x": "50%", "y": "40%", "width": "80%", "height": "11%",
        "text": "COUNT.", "size": 116.0, "font": "Outfit-Bold", "weight": 700, "fill": RED, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.45, "dur": 0.4, "ease": "out_back"}]))

    # Tilted 3D keyboard + kraft masking tape
    cmds.append(add_item("s7_keyboard", "s7_kb", "image", {
        "x": "66%", "y": "68%", "width": "74%", "height": "36%", "rotation": 18.0,
        "src": (ASSETS / "keyboard.png").as_posix(), "fit": "contain"
    }, anims=[{"preset": "slide_up", "at": 0.05, "dur": 0.5, "ease": "out_cubic"}]))
    cmds.append(add_item("s7_keyboard", "s7_tape", "rect", {
        "x": "34%", "y": "72%", "width": "12%", "height": "7%", "fill": TAPE, "rotation": -18.0
    }))
    cmds.append(add_item("s7_keyboard", "s7_cool", "image", {
        "x": "22%", "y": "62%", "width": "18%", "height": "10%",
        "src": (ASSETS / "cool.png").as_posix(), "fit": "contain"
    }, anims=[{"preset": "scale_pop", "at": 0.55, "dur": 0.4, "ease": "out_back"}]))

    return cmds


def main():
    subprocess.run([SES_EXE, "new", str(OUT_PROJ), "--ratio", "9:16", "--fps", "30", "--theme", "light"], check=True)
    cmds = build_commands()
    scene_batches = []
    current_scene = "intro"
    current_cmds = []
    for c in cmds:
        if c["cmd"] == "scene_add":
            if current_cmds:
                scene_batches.append((current_scene, current_cmds))
            subprocess.run([SES_EXE, "apply", str(OUT_PROJ), "--commands", json.dumps([c])], check=True, stdout=subprocess.DEVNULL)
            current_scene = c["id"]
            current_cmds = []
        else:
            current_cmds.append({k: v for k, v in c.items() if k != "scene"})
    if current_cmds:
        scene_batches.append((current_scene, current_cmds))

    for scene_id, scmds in scene_batches:
        for i in range(0, len(scmds), 15):
            batch = scmds[i : i + 15]
            subprocess.run(
                [SES_EXE, "apply", str(OUT_PROJ), "--scene", scene_id, "--commands", json.dumps(batch)],
                check=True,
                stdout=subprocess.DEVNULL,
            )

    proj = json.loads(OUT_PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = 2.2
    OUT_PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")
    total_dur = sum(s["duration"] for s in proj["scenes"])
    print(f"Generated {OUT_PROJ} ({len(proj['scenes'])} scenes, {total_dur}s total).")


if __name__ == "__main__":
    main()
