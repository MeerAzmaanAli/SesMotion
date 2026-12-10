---
name: sesmotion
description: Create deterministic, multi-scene motion graphics, 9:16 reels, data-driven explainers, UI demos, and 2D/3D animations using the SesMotion engine and CLI.
---

# SesMotion Agent Skill

Use this skill whenever building motion graphics, explainer reels, kinetic typography, data visualizations, UI demos, or 2D/3D animations with **SesMotion**.

---

## 1. Core Workflow

1. **Create a project**:
   ```powershell
   sesmotion new project.ses.json --ratio 9:16 --fps 30 --theme midnight
   ```
   Supported ratios: `16:9` (1920×1080), `9:16` (1080×1920), `1:1` (1080×1080), `4:5` (1080×1350).
2. **Apply a command batch** (add scenes, items, animations, themes):
   ```powershell
   sesmotion apply project.ses.json --commands '<json-array>'
   ```
   > **PowerShell 5.1 Tip**: PowerShell strips embedded quotes when passing multi-line JSON to native binaries. Either pass single-line escaped JSON or invoke via Python:
   > `python -c "import subprocess, pathlib; subprocess.run(['target/release/sesmotion.exe', 'apply', 'project.ses.json', '--commands', pathlib.Path('cmds.json').read_text()], check=True)"`
3. **Validate before exporting**:
   ```powershell
   sesmotion validate project.ses.json
   ```
   Check for `W_SAFE_ZONE` (platform safe margins), `E_UNKNOWN_PROP`, `W_OVERLAP`, or timing errors.
4. **Preview key timestamps** (fast sanity check before full encode):
   ```powershell
   sesmotion preview project.ses.json --out preview.png --times 0.5,2.0,4.5
   ```
5. **Export**:
   ```powershell
   sesmotion export project.ses.json --out output.mp4 --quality final
   # Or positional output / explicit format:
   sesmotion export project.ses.json output.gif --format gif --quality draft
   ```
   Run `sesmotion doctor` if FFmpeg is missing or fails.

---

## 2. Item Types & Exact Property Contracts

Always run `sesmotion spec` if unsure, and avoid these common pitfalls:

| Item Type | Required / Key Props | Common Pitfalls to Avoid |
|---|---|---|
| `rect` | `x`, `y`, `width`, `height`, `fill`, `corner_radius`, `stroke`, `stroke_width` | Use `corner_radius` (**NOT** `radius`). |
| `ellipse` | `x`, `y`, `width`, `height`, `fill`, `stroke`, `stroke_width` | For circles in `9:16`, set `width: "10%"` and `height: "5.625%"` (or `px`) so aspect ratio stays 1:1. |
| `line` | `x`, `y`, `x2`, `y2`, `stroke`, `stroke_width` | `x2`/`y2` are offsets from `(x, y)`. Pair with `"preset": "draw_on"`. |
| `text` | `x`, `y`, `width`, `height`, `text`, `size`, `fill`, `align` | Always set `width`/`height` large enough to avoid clipping; `align` is `"left"`, `"center"`, or `"right"`. |
| `chart` | `x`, `y`, `width`, `height`, `chart_type`, `data`, `fill` | `chart_type` is `"bar"`, `"line"`, `"pie"`, `"donut"`, `"progress_ring"`, or `"counter"`. `data` MUST be a **JSON-encoded string** like `"[0.22, 0.85, 0.94]"` (NOT a raw array). Do **NOT** pass `stroke` or `labels`. |
| `image` | `x`, `y`, `width`, `height`, `src`, `fit` | `fit`: `"contain"` or `"cover"`. |
| `svg` | `x`, `y`, `width`, `height`, `src` | Rendered via `resvg` vector rasterizer. |
| `video` | `x`, `y`, `width`, `height`, `src`, `trim_start`, `trim_end`, `speed`, `mute`, `fit` | Decoded frame-by-frame via FFmpeg. |
| `group` | `x`, `y`, `width`, `height`, `pivot` | Children use `parent: "<group_id>"` and inherit group transforms/animations. |

---

## 3. Animation Presets, Text Reveals & Transitions

- **Motion Presets**: `fade_in`, `fade_out`, `slide_up`, `slide_down`, `slide_left`, `slide_right`, `scale_pop`, `wipe`, `draw_on`, `bounce`.
- **Text Reveals**: `per_word`, `per_letter`, `typewriter`, `count_up`.
- **Easings**: `linear`, `out_cubic`, `in_out_cubic`, `out_back` (best for `scale_pop`), `spring`.
- **Relative Timing & Stagger**: Use `at` (seconds) and `dur` (seconds), or stagger consecutive items by `+0.10s` to `+0.15s` for crisp rhythm.
- **Scene Transitions**: Add scenes with `scene_add` and `"transition": { "kind": "fade" | "slide" | "cut", "duration": 0.4 }`.

---

## 4. Creative Tricks & Hacks

### Hack 1: Fake Neon / Soft Bloom Without Heavy Blur
Gaussian glow on 1080×1920 frames is CPU-heavy. Instead, stack a slightly larger semi-transparent `ellipse` (`width: "14%"`, `fill: "#00E5FF33"`) behind a crisp core `ellipse` (`width: "10%"`, `fill: "#00E5FF"`). It renders 10× faster and looks crisp.

### Hack 2: 9:16 Reels Safe-Zone Rule
Keep all critical text, badges, and charts inside `x: "50%"`, `width: "82%"`, and `y` between `"16%"` and `"78%"`. This avoids TikTok/Reels/Shorts UI overlays and keeps `sesmotion validate` clean.

### Hack 3: Write Once, Render Any Aspect Ratio
Use `%` units (`"50%"`, `"84%"`) for `x`, `y`, `width`, and `height` instead of hardcoded `px`. The same command batch will adapt cleanly between `16:9`, `9:16`, and `1:1`.

### Hack 4: Instant UI & Product Demos with Built-In Macros
Expand `button_press`, `toggle`, `loading_spinner`, `screen_transition`, and `list_stagger` from `MacroStore::with_builtin_components()` to scaffold interactive app flows in seconds.

### Hack 5: Custom Procedural Layouts with QuickJS Scripts (`extend`)
When you need 20+ items (e.g., particle fields, radial clocks, grids, or staggered text walls), define a sandboxed QuickJS tool via `sesmotion extend define` instead of hand-writing 20 `add` commands.

### Hack 6: Cut-Out & Stop-Motion Feel
Use `quantize_frame_hold` (animate on twos) + deterministic `boil_offset` in `sesmotion-anim::rigging`, and drive character mouth shapes (`open`, `wide`, `round`, `closed`) from `WordTimestamp`s.

### Hack 7: Deterministic 3D & Match Moving
- Enable `--features 3d` on `sesmotion-render` to render `Mesh3D::cube`, `Mesh3D::extruded_text`, or glTF models with `turntable_camera` / `orbit_camera` into a `FrameBuffer` and composite with 2D text.
- Use `track_region_sad` + `attach_item_to_track` in `sesmotion-anim::tracking` to lock callout labels to moving subjects within 3 pixels.

---

## 5. Example Use Cases

### Use Case 1: 9:16 Tech Explainer Reel ("How Neural Networks Learn")
A 4-scene, 12-second vertical reel (`1080×1920`, `30 fps`):
- **Scene 1 (`intro`, 0–3s)**: `draw_on` synapse lines + `scale_pop` (`out_back`) nodes + `per_word` headline.
- **Scene 2 (`forward_pass`, 3–6.5s, `fade`)**: `slide_down` pill badge + `chart` (`chart_type: "bar"`, `data: "[0.22, 0.85, 0.48, 0.94]"`) with `slide_up` + `per_word` caption.
- **Scene 3 (`backprop`, 6.5–9.5s, `slide`)**: `chart` (`chart_type: "line"`, `data: "[0.95, 0.62, 0.35, 0.14, 0.04]"`) loss curve + `per_word` caption.
- **Scene 4 (`converged`, 9.5–12s, `fade`)**: `chart` (`chart_type: "progress_ring"`, `data: "[98.0]"`) + `scale_pop` metric + `typewriter` CTA.

### Use Case 2: SaaS Product Launch UI Demo (`16:9`)
1. Expand `screen_transition` for the app backdrop.
2. Expand `list_stagger` for 3 feature rows sliding in at `0.0s`, `0.1s`, `0.2s`.
3. Expand `toggle` and `button_press` to highlight an interactive setting change.
4. Overlay a `lower_third` macro for the feature name.

### Use Case 3: Data-Driven Metric Card (`1:1` Social Post)
```json
[
  { "cmd": "add", "id": "bg", "type": "rect", "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "#0F172A" } },
  { "cmd": "add", "id": "ring", "type": "chart", "props": { "x": "50%", "y": "42%", "width": "50%", "height": "50%", "chart_type": "donut", "data": "[72, 28]", "fill": "#38BDF8" }, "anims": [{ "preset": "scale_pop", "at": 0.1, "dur": 0.6, "ease": "out_back" }] },
  { "cmd": "add", "id": "stat", "type": "text", "props": { "x": "50%", "y": "76%", "width": "80%", "height": "12%", "text": "72% Faster Renders", "size": 54.0, "fill": "#F8FAFC", "align": "center" }, "anims": [{ "preset": "per_word", "at": 0.4, "dur": 0.8, "ease": "out_cubic" }] }
]
```

### Use Case 4: Looping Animated Sticker / Badge (`GIF`)
1. Animate an `ellipse` or `group` with a symmetric `scale_pop` or `bounce` that returns to its starting state at `duration`.
2. Verify with `check_seamless_loop(&first_frame, &last_frame, 2)`.
3. Export with `sesmotion export badge.ses.json badge.gif --format gif`.
