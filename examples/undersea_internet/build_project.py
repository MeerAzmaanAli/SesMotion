"""Builds 'Your internet lives at the bottom of the ocean' (9:16, 30fps, 39.24s)
exclusively via `sesmotion.exe` CLI calls (`new`, `apply`, `validate`, `preview`).
"""

import json
import math
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
PROJ = HERE / "ocean_internet.ses.json"
ASSETS = HERE / "assets"

INK = "#171614"
OFFWHITE = "#F7F2E8"
CORAL = "#E63B2E"
MUSTARD = "#E5A93B"
KRAFT = "#C8A97E"
OLIVE = "#243326"


def kf(prop, points, ease="in_out_cubic"):
    return {
        "track": {
            "prop": prop,
            "keyframes": [{"t": round(t, 3), "value": v, "ease": ease} for t, v in points],
        }
    }


def boil_tracks(cx_pct, cy_pct, dur, fps_step=0.25):
    """Handmade 8-12fps boil jitter (+/- 0.15% ~ 1.5-2px) on mid-layer collage scraps."""
    pts_x, pts_y = [], []
    steps = max(2, int(dur / fps_step))
    for i in range(steps + 1):
        t = min(dur, i * fps_step)
        jx = 0.14 if i % 2 == 0 else -0.14
        jy = -0.12 if (i // 2) % 2 == 0 else 0.12
        pts_x.append((t, f"{cx_pct + jx:.2f}%"))
        pts_y.append((t, f"{cy_pct + jy:.2f}%"))
    return [kf("x", pts_x, "linear"), kf("y", pts_y, "linear")]


def add_item(item_id, item_type, props, parent=None, anims=None):
    cmd = {"cmd": "add", "id": item_id, "type": item_type, "props": props}
    if parent:
        cmd["parent"] = parent
    if anims:
        cmd["anims"] = anims
    return cmd


def build_shot(scene_id, dur, bg_file, hero_file, hero_w, hero_h, hero_rot,
               line1, line2, keyword_highlight, text_color, bg_is_dark=False,
               extra_hero=None, stamp_file=None, entrance="pop", shake=False):
    cmds = []
    # Layer 1: Textured background (100% canvas bounds)
    cmds.append(add_item(f"{scene_id}_bg", "image", {
        "x": "50%", "y": "50%", "width": "100%", "height": "100%",
        "src": (ASSETS / bg_file).as_posix(), "fit": "cover"
    }))

    # Layer 2: Mid collage pieces (newspaper clipping + masking tape) with handmade boil jitter
    cmds.append(add_item(f"{scene_id}_clip", "image", {
        "x": "28%", "y": "24%", "width": "38%", "height": "14%",
        "src": (ASSETS / "newspaper_clip.png").as_posix(), "fit": "contain", "rotation": -4.0
    }, anims=boil_tracks(28.0, 24.0, dur) + [{"preset": "slide_right", "at": 0.0, "dur": 0.3, "ease": "out_cubic"}]))
    cmds.append(add_item(f"{scene_id}_tape", "image", {
        "x": "74%", "y": "20%", "width": "22%", "height": "5%",
        "src": (ASSETS / "tape_strip.png").as_posix(), "fit": "contain", "rotation": 4.0
    }, anims=boil_tracks(74.0, 20.0, dur)))

    # Layer 3: Foreground Hero (40-60% frame, white sticker outline, -4..+4 deg)
    if entrance == "pop":
        hero_anims = [{"preset": "scale_pop", "at": 0.08, "dur": 0.32, "ease": "out_back"}]
    elif entrance == "slide_top":
        hero_anims = [{"preset": "slide_down", "at": 0.05, "dur": 0.32, "ease": "out_back"}]
    else:
        hero_anims = [{"preset": "slide_left", "at": 0.08, "dur": 0.35, "ease": "out_cubic"}]

    # Slow camera drift on hero + optional earthquake shake
    if shake:
        hero_anims.append(kf("x", [(0.0, "50%"), (0.1, "48.8%"), (0.2, "51.2%"), (0.3, "49.2%"), (0.4, "50.8%"), (0.55, "50%")], "linear"))
    else:
        hero_anims.append(kf("y", [(0.0, "45%"), (dur, "43.5%")], "linear"))

    cmds.append(add_item(f"{scene_id}_hero", "image", {
        "x": "50%", "y": "45%", "width": f"{hero_w}%", "height": f"{hero_h}%",
        "src": (ASSETS / hero_file).as_posix(), "fit": "contain", "rotation": hero_rot
    }, anims=hero_anims))

    if extra_hero:
        eh_file, ex, ey, ew, eh, erot = extra_hero
        cmds.append(add_item(f"{scene_id}_extra", "image", {
            "x": f"{ex}%", "y": f"{ey}%", "width": f"{ew}%", "height": f"{eh}%",
            "src": (ASSETS / eh_file).as_posix(), "fit": "contain", "rotation": erot
        }, anims=[{"preset": "scale_pop", "at": 0.22, "dur": 0.32, "ease": "out_back"}]))

    if stamp_file:
        cmds.append(add_item(f"{scene_id}_stamp", "image", {
            "x": "54%", "y": "46%", "width": "52%", "height": "14%",
            "src": (ASSETS / stamp_file).as_posix(), "fit": "contain", "rotation": -4.0
        }, anims=[{"preset": "scale_pop", "at": 0.35, "dur": 0.25, "ease": "out_back"}]))

    # Highlighter swipe behind key word in bottom safe zone (y <= 78%)
    hl_col = MUSTARD if bg_is_dark else CORAL
    cmds.append(add_item(f"{scene_id}_hl", "rect", {
        "x": "50%", "y": "74%", "width": "68%", "height": "6.5%",
        "fill": hl_col, "corner_radius": 6.0
    }, anims=[{"preset": "wipe", "at": 0.28, "dur": 0.3, "ease": "out_cubic"}]))

    # Hand-drawn underline (draw_on)
    cmds.append(add_item(f"{scene_id}_underline", "line", {
        "x": "20%", "y": "78%", "x2": "60%", "y2": "0%",
        "stroke": OFFWHITE if bg_is_dark else INK, "stroke_width": 5.0
    }, anims=[{"preset": "draw_on", "at": 0.38, "dur": 0.35, "ease": "out_cubic"}]))

    # Paper label strip behind line 1 on dark olive scenes for crisp contrast
    if bg_is_dark:
        cmds.append(add_item(f"{scene_id}_lbl_bg", "rect", {
            "x": "50%", "y": "67%", "width": "56%", "height": "5.2%",
            "fill": OFFWHITE, "corner_radius": 4.0
        }, anims=[{"preset": "wipe", "at": 0.12, "dur": 0.3, "ease": "out_cubic"}]))

    # Bottom safe-zone captions (max 6-8 words, 2 typefaces: Outfit-Bold + NothingYouCouldDo marker)
    cmds.append(add_item(f"{scene_id}_l1", "text", {
        "x": "50%", "y": "67%", "width": "82%", "height": "5.5%",
        "text": line1, "size": 46.0, "font": "NothingYouCouldDo", "fill": INK, "align": "center"
    }, anims=[
        {"preset": "per_word", "at": 0.15, "dur": 0.45, "ease": "out_cubic"},
        kf("y", [(0.0, "67%"), (dur, "66.2%")], "linear"),
    ]))
    cmds.append(add_item(f"{scene_id}_l2", "text", {
        "x": "50%", "y": "74%", "width": "84%", "height": "7%",
        "text": line2, "size": 64.0, "font": "Outfit-Bold", "weight": 700,
        "fill": INK if hl_col == MUSTARD else OFFWHITE, "align": "center"
    }, anims=[{"preset": "scale_pop", "at": 0.3, "dur": 0.32, "ease": "out_back"}]))

    return cmds


SHOTS = [
    ("s01_cloud", 2.10, "bg_kraft.png", "cloud_cutout.png", 56, 32, -3.0, "THE CLOUD?", "IT'S A LIE.", True, INK, False, None, None, "pop", False),
    ("s02_ocean", 3.27, "bg_olive_halftone.png", "globe_warm.png", 54, 30, 3.0, "SITTING AT THE", "BOTTOM OF THE OCEAN.", True, OFFWHITE, True, None, None, "slide_top", False),
    ("s03_global", 2.43, "bg_graph.png", "globe_warm.png", 56, 31, -2.0, "ALMOST ALL", "GLOBAL DATA", True, INK, False, None, None, "pop", False),
    ("s04_cables", 4.35, "bg_olive_halftone.png", "cable_cross.png", 54, 30, 4.0, "TRAVELS THROUGH", "SEABED CABLES.", True, OFFWHITE, True, None, None, "slide_left", False),
    ("s05_hose", 3.00, "bg_kraft.png", "garden_hose.png", 46, 26, -3.0, "THICK AS A", "GARDEN HOSE.", True, INK, False, ("cable_cross.png", 68, 52, 28, 16, 4.0), None, "pop", False),
    ("s06_hundreds", 2.70, "bg_offwhite_grain.png", "globe_warm.png", 58, 32, 2.0, "HUNDREDS", "AROUND THE PLANET.", True, INK, False, None, None, "slide_left", False),
    ("s07_mumbai", 2.90, "bg_kraft.png", "gateway_india.png", 52, 29, -2.0, "ASHORE IN", "MUMBAI.", True, INK, False, ("map_pin.png", 64, 34, 18, 10, 4.0), None, "pop", False),
    ("s08_door", 2.56, "bg_graph.png", "door_cutout.png", 48, 27, 3.0, "THE FRONT DOOR", "OF YOUR INTERNET.", True, INK, False, ("map_pin.png", 34, 36, 16, 9, -4.0), None, "pop", False),
    ("s09_anchors", 3.39, "bg_olive_halftone.png", "anchor.png", 50, 28, -4.0, "SHIP ANCHORS", "& FISHING NETS.", True, OFFWHITE, True, None, None, "slide_top", False),
    ("s10_quake", 1.90, "bg_kraft.png", "cracked_earth.png", 54, 30, 2.0, "SOMETIMES", "EARTHQUAKES.", True, INK, False, None, None, "pop", True),
    ("s11_shark", 2.84, "bg_offwhite_grain.png", "shark.png", 56, 31, -3.0, "SHARKS GET", "THE BLAME.", True, INK, False, None, "stamp_not_shark.png", "slide_left", False),
    ("s12_splice", 3.96, "bg_olive_halftone.png", "cable_ship.png", 54, 30, 2.0, "HAULED UP", "& SPLICED.", True, OFFWHITE, True, ("hook.png", 32, 54, 22, 13, -4.0), None, "slide_left", False),
    ("s13_reel", 3.84, "bg_kraft.png", "phone_reel.png", 48, 27, -2.0, "NEXT REEL,", "THANK A SHIP.", True, INK, False, ("cable_ship.png", 68, 52, 26, 15, 3.0), None, "pop", False),
]


def main():
    subprocess.run([SES_EXE, "new", str(PROJ), "--ratio", "9:16", "--fps", "30", "--theme", "default_light"], check=True, stdout=subprocess.DEVNULL)

    for idx, shot in enumerate(SHOTS):
        (sid, dur, bg, hero, hw, hh, hrot, l1, l2, _hl, tcol, dark, extra, stamp, ent, shake) = shot
        if idx == 0:
            scene_target = "intro"
        else:
            trans = "slide" if idx % 2 == 1 else "cut"
            tdur = 0.25 if trans == "slide" else 0.0
            subprocess.run([
                SES_EXE, "apply", str(PROJ), "--commands",
                json.dumps([{"cmd": "scene_add", "id": sid, "duration": dur, "transition": {"kind": trans, "duration": tdur}}])
            ], check=True, stdout=subprocess.DEVNULL)
            scene_target = sid

        cmds = build_shot(sid, dur, bg, hero, hw, hh, hrot, l1, l2, True, tcol, dark, extra, stamp, ent, shake)
        for i in range(0, len(cmds), 10):
            subprocess.run([
                SES_EXE, "apply", str(PROJ), "--scene", scene_target, "--commands", json.dumps(cmds[i : i + 10])
            ], check=True, stdout=subprocess.DEVNULL)

        # Preview 4 frames per scene
        t_pts = f"{0.15:.2f},{dur*0.35:.2f},{dur*0.65:.2f},{max(0.2, dur-0.15):.2f}"
        subprocess.run([
            SES_EXE, "preview", str(PROJ), "--out", str(HERE / f"prev_{sid}.png"), "--times", t_pts
        ], check=True, stdout=subprocess.DEVNULL)
        print(f"Built & previewed shot {idx+1}/13: {sid} ({dur}s)")

    # Set Shot 1 duration to 2.10s and attach voiceover.wav audio track
    proj = json.loads(PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = 2.10
    proj["audio_tracks"] = [{
        "id": "vo",
        "src": (HERE / "voiceover.wav").as_posix(),
        "start": 0.0,
        "offset": 0.0,
        "volume": 1.0,
        "fade_in": 0.05,
        "fade_out": 0.15,
    }]
    PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")

    # Run validate
    val = subprocess.run([SES_EXE, "validate", str(PROJ)], capture_output=True, text=True)
    print("VALIDATE:", val.stdout.strip())


if __name__ == "__main__":
    main()
