"""Generates the animated minimalist botanical poster (4:5, 1080x1350, 30fps, 4s) in SesMotion."""

import json
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SES_EXE = str(ROOT / "target" / "release" / "sesmotion.exe")
OUT_PROJ = HERE / "botanical_poster.ses.json"

BG = "#E6D9CC"
RING = "#F7F1EB"
SUN = "#F2542D"
INK = "#0A0908"


def build_commands():
    cmds = [
        {
            "cmd": "add",
            "id": "bg_paper",
            "type": "rect",
            "props": {"x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": BG},
        }
    ]

    # 12 concentric off-white rings on upper-left
    for i in range(1, 13):
        w_pct = i * 3.8
        h_pct = w_pct * 0.8
        cmds.append({
            "cmd": "add",
            "id": f"ring_{i}",
            "type": "ellipse",
            "props": {
                "x": "30%",
                "y": "29%",
                "width": f"{w_pct:.2f}%",
                "height": f"{h_pct:.2f}%",
                "fill": "#00000000",
                "stroke": RING,
                "stroke_width": 2.5,
            },
            "anims": [
                {"preset": "scale_pop", "at": round(0.05 * i, 2), "dur": 0.65, "ease": "out_cubic"}
            ],
        })

    # Burnt-orange sun circle on upper-right
    cmds.append({
        "cmd": "add",
        "id": "sun_circle",
        "type": "ellipse",
        "props": {
            "x": "64%",
            "y": "34%",
            "width": "64%",
            "height": "51.2%",
            "fill": SUN,
        },
        "anims": [
            {"preset": "scale_pop", "at": 0.25, "dur": 0.85, "ease": "out_back"}
        ],
    })

    # Group for vase + botanical branch so they slide up together
    cmds.append({
        "cmd": "add",
        "id": "vase_group",
        "type": "group",
        "props": {"x": "50%", "y": "50%", "width": "100%", "height": "100%"},
        "anims": [{"preset": "slide_up", "at": 0.35, "dur": 0.9, "ease": "out_cubic"}],
    })

    # Organic matte-black donut vase (composed of overlapping ellipses + rect neck + bg cutout)
    vase_parts = [
        ("vase_body_main", "ellipse", {"x": "48%", "y": "83%", "width": "56%", "height": "30%", "fill": INK}),
        ("vase_lobe_right", "ellipse", {"x": "58%", "y": "81%", "width": "38%", "height": "26%", "fill": INK}),
        ("vase_lobe_left", "ellipse", {"x": "34%", "y": "84%", "width": "30%", "height": "23%", "fill": INK}),
        ("vase_neck", "rect", {"x": "40%", "y": "64%", "width": "13%", "height": "14%", "fill": INK, "corner_radius": 10.0}),
        ("vase_lip", "ellipse", {"x": "40%", "y": "57.5%", "width": "14%", "height": "2.4%", "fill": INK}),
        # Inner cutout matching warm paper background
        ("vase_hole", "ellipse", {"x": "46%", "y": "83.5%", "width": "25%", "height": "13.5%", "fill": BG}),
    ]
    for pid, ptype, pprops in vase_parts:
        cmds.append({
            "cmd": "add",
            "id": pid,
            "type": ptype,
            "parent": "vase_group",
            "props": pprops,
        })

    # Botanical main stem
    cmds.append({
        "cmd": "add",
        "id": "stem_main",
        "type": "line",
        "parent": "vase_group",
        "props": {"x": "40.5%", "y": "57%", "x2": "2.5%", "y2": "-23%", "stroke": INK, "stroke_width": 4.5},
    })

    # 7 leaves (rotated black ellipses) + burnt-orange midrib lines
    leaves = [
        # (cx, cy, w, h, rot_deg, vein_x1, vein_y1, vein_dx, vein_dy)
        ("35%", "52%", "11%", "3.6%", 38.0, "38.5%", "54.5%", "-6.5%", "-5.0%"),
        ("48%", "50%", "12%", "3.8%", -36.0, "43.5%", "53.0%", "8.0%", "-5.5%"),
        ("36%", "44%", "12%", "3.8%", 46.0, "39.5%", "47.0%", "-6.5%", "-6.0%"),
        ("49%", "42%", "12.5%", "3.8%", -42.0, "44.0%", "45.5%", "8.5%", "-6.5%"),
        ("37%", "36%", "11.5%", "3.5%", 58.0, "40.0%", "40.0%", "-5.5%", "-7.5%"),
        ("43.5%", "30.5%", "13%", "3.8%", -78.0, "42.5%", "35.5%", "2.0%", "-10.0%"),
        ("49.5%", "33.5%", "11.5%", "3.5%", -54.0, "46.0%", "37.5%", "6.0%", "-7.5%"),
    ]
    for idx, (lx, ly, lw, lh, rot, vx, vy, vdx, vdy) in enumerate(leaves):
        cmds.append({
            "cmd": "add",
            "id": f"leaf_{idx}",
            "type": "ellipse",
            "parent": "vase_group",
            "props": {"x": lx, "y": ly, "width": lw, "height": lh, "fill": INK, "rotation": rot},
        })
        cmds.append({
            "cmd": "add",
            "id": f"vein_{idx}",
            "type": "line",
            "parent": "vase_group",
            "props": {"x": vx, "y": vy, "x2": vdx, "y2": vdy, "stroke": SUN, "stroke_width": 2.5},
        })

    return cmds


def main():
    subprocess.run([SES_EXE, "new", str(OUT_PROJ), "--ratio", "4:5", "--fps", "30", "--theme", "warm"], check=True)
    cmds = build_commands()
    subprocess.run([SES_EXE, "apply", str(OUT_PROJ), "--commands", json.dumps(cmds)], check=True, stdout=subprocess.DEVNULL)

    proj = json.loads(OUT_PROJ.read_text(encoding="utf-8"))
    proj["scenes"][0]["duration"] = 4.0
    OUT_PROJ.write_text(json.dumps(proj, indent=2), encoding="utf-8")
    print(f"Generated {OUT_PROJ} ({len(cmds)} items, 4.0s @ 1080x1350).")


if __name__ == "__main__":
    main()
