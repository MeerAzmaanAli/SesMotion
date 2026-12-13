---
name: sesmotion
description: Pro guide to creating studio-grade deterministic motion graphics, 9:16 reels, 16:9 explainers, kinetic typography, UI demos, data visualizations, and 1:1 reference video clones with SesMotion v3.1.
---

# SesMotion Pro Agent Skill (v3.1)

**SesMotion** is a deterministic Rust motion-graphics engine with a JSON scene graph, 18-entry data-driven Motion Library, 3 style packs, vector paths (`follow_path`, `draw_on`), pure-Rust curved SVG + PNG rendering, multi-track audio muxing, `VIDEO.md` reference video analysis, and pre-flight validation.

---

## 1. Golden Workflow: Pre-Flight Before Touching JSON

### Rule A — Discover Live Engine State First
Never guess schema fields or preset names. Query the engine in 3 tiers:
```powershell
target\release\sesmotion.exe spec --tier 1   # Presets, packs, components, themes, inspect kinds
target\release\sesmotion.exe spec --tier 2   # Item types, commands, easings, theme tokens
target\release\sesmotion.exe spec --tier 3   # Full motion library (18), pack examples, expressions, known_unsupported
```

### Rule B — Plan Your Asset Manifest Before Building
Before writing scene JSON, split every visual element into two buckets:
1. **Build natively in SesMotion** (simple geometric primitives): backgrounds, ground lines, cards, timeline tracks, nodes, badges, progress bars, horizontal stripe wipes, and typography.
2. **Download or craft clean assets** (complex figures, landmarks, characters, UI screens, real photos):
   - **Transparent PNG (`type: "image"`)**: Use for detailed illustrations, UI app screens, cropped travel photos, or rasterized fallbacks (`fit: "contain"` or `"cover"`).
   - **Vector SVG (`type: "svg"`)**: SesMotion v3.1's pure-Rust SVG engine supports `<rect rx ry>`, `<circle>`, `<ellipse>`, `<line>`, `<polygon>`, `<polyline>`, `<path d="M/L/H/V/C/S/Q/T/A/Z">`, `<g>` (`fill`/`stroke`/`opacity`/`transform`), and `<text>`. Check `known_unsupported` (`svg.filter`, `svg.pattern`, `svg.use` → rasterize to PNG).

### Rule C — Clone From a Reference Video via `analyze` (5 fps Default)
Never eyeball a reference video at 1 fps. Run:
```powershell
target\release\sesmotion.exe analyze ref.mp4 --out analysis_dir
```
This outputs `VIDEO.md`, `video/timeline.md`, `shots/shot_XX.png`, `storyboard.png` (5 fps), and `breakdown.json`. Visually inspect the dense 5 fps contact sheet to lock exact shot timestamps, transition directions, entrance/exit curves, and color hexes.

---

## 2. Exact Schema & Property Contracts (Zero-Error Rules)

Avoid the #1 failure mode—writing guessed field names that `serde` skips or rejects:

1. **Top-Level Project Envelope**:
   ```json
   {
     "version": 1,
     "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 },
     "theme": "default_light",
     "pack": "pack:flat_explainer",
     "feel": "smooth",
     "audio_tracks": [
       { "id": "bgm", "volume": 1.0, "clips": [{ "src": "audio.wav", "start": 0.0 }] }
     ],
     "scenes": []
   }
   ```
   - `version` MUST be integer `1` (NOT `"1.0"`).
   - `ratio`, `width`, `height`, `fps` MUST live inside `"canvas": { ... }` (`16:9` = `1920×1080` or `1280×720`, `9:16` = `1080×1920`, `1:1` = `1080×1080`, `4:5` = `1080×1350`).
   - Audio uses `"audio_tracks"` with `"clips": [{ "src": "...", "start": 0.0 }]` (NOT `"audio": { "tracks": ... }`).

2. **Animations (`anims`) — Preset vs Keyframe Track**:
   - **Preset** uses `"at"` (NOT `"start"`):
     ```json
     { "preset": "scale_pop", "at": 0.4, "dur": 0.35, "ease": "out_back" }
     ```
   - **Keyframe Track** MUST wrap `"prop"` and `"keyframes"` inside `"track": { ... }`, and each keyframe uses `"value"` (NOT `"v"`):
     ```json
     {
       "track": {
         "prop": "x",
         "keyframes": [
           { "t": 0.0, "value": "20%", "ease": "in_out_cubic" },
           { "t": 0.6, "value": "50%" }
         ]
       }
     }
     ```
   > **CRITICAL**: Putting `"prop"` and `"keyframes"` directly inside `anims[]` without `"track": { ... }` causes silent no-op animations!

3. **Item Type Contracts**:
   | Item Type | Key Properties | Rules & Pitfalls |
   |---|---|---|
   | `rect` | `x`, `y`, `width`, `height`, `fill`, `stroke`, `stroke_width` | Do **NOT** pass `rx` or `radius` on v1 `rect` JSON items (use SVG `<rect rx="..."/>` for rounded rectangles in complex graphics). |
   | `ellipse` | `x`, `y`, `width`, `height`, `fill`, `stroke`, `stroke_width` | In 16:9 or 9:16, `%` width and `%` height scale independently; match pixel aspect (`width: "8%"`, `height: "4.5%"` in 9:16; `"14.2%"` in 16:9) for true circles. |
   | `line` | `x`, `y`, `x2`, `y2`, `stroke`, `stroke_width` | `x2`/`y2` are relative offsets from `(x, y)`. Pair with `draw_on`. |
   | `text` | `x`, `y`, `width`, `height`, `text`, `size`, `fill`, `weight`, `align` | `weight` MUST be an integer (`400`, `700` — NOT `"bold"`). Use `"$fg"` or high-contrast hex (`#1A1917`, `#FFFFFF`). |
   | `image` | `x`, `y`, `width`, `height`, `src`, `fit` | Raster PNG/JPEG/GIF/WebP (`fit`: `"contain"` \| `"cover"`). Best for detailed transparent illustrations & screenshots. |
   | `svg` | `x`, `y`, `width`, `height`, `src` | Supports `M/L/H/V/C/S/Q/T/A/Z`, `<polygon>`, `<polyline>`, `<g>` transforms, `<text>`, `rx`/`ry`. |
   | `chart` | `x`, `y`, `width`, `height`, `chart_type`, `data`, `fill` | `chart_type`: `"bar"`, `"line"`, `"pie"`, `"donut"`, `"progress_ring"`, `"counter"`. `data` MUST be a JSON string (`"[0.2, 0.8]"`). |
   | `group` | `x`, `y`, `width`, `height`, `pivot` | Children reference `parent` and inherit group transform/opacity. |
   | `video` | `x`, `y`, `width`, `height`, `src`, `trim_start`, `trim_end`, `speed`, `mute`, `fit` | FFmpeg frame-accurate decode. |

---

## 3. Complete Preset, Motion, Transition, Pack & Easing Reference

### Legacy Quick Presets (`10`)
`fade_in`, `fade_out`, `slide_up`, `slide_down`, `slide_left`, `slide_right`, `scale_pop`, `wipe`, `draw_on`, `bounce`

### Text Reveals (`4`)
`per_word`, `per_letter`, `typewriter`, `count_up`

### v3 Data-Driven Motion Library (`18`)
- **Entrances (10)**:
  - `pop` *(0.30s, `out_back`)*: scale pop with overshoot
  - `slide(side, distance)` *(0.35s, `out_cubic`)*: directional slide in (`left` | `right` | `top` | `bottom`)
  - `drop(distance)` *(0.35s, `out_cubic`)*: vertical drop entrance
  - `stamp(from_scale)` *(0.25s, `out_cubic`)*: oversized stamp slam
  - `draw_on` *(0.60s, `in_out_cubic`)*: progressive stroke reveal
  - `hilite` *(0.35s, `out_cubic`)*: highlighter swipe reveal
  - `type` *(0.50s, `linear`)*: character-by-character reveal
  - `wipe(side)` *(0.40s, `out_cubic`)*: directional bounds wipe
  - `bounce_in(bounces)` *(0.50s, `out_cubic`)*: damped bounce entrance
  - `spin_in(angle)` *(0.40s, `out_back`)*: rotating scale-in
- **Ambient Motion (6)** — layer these so nothing stays static > 1s:
  - `bob(amplitude, cycles)` *(2.00s, `linear`)*: gentle vertical float
  - `drift(dx, dy)` *(2.00s, `linear`)*: slow continuous drift
  - `sway(angle, cycles)` *(2.00s, `linear`)*: pendulum rotation sway
  - `shake(amplitude, freq)` *(0.35s, `linear`)*: decaying impact shake
  - `boil(amplitude, fps)` *(2.00s, `linear`)*: stepped handmade jitter (e.g., 10 fps)
  - `camera_push(zoom_delta)` *(2.00s, `in_out_sine`)*: slow camera push-in
- **Exits (2)**:
  - `pull_off(side, distance)` *(0.30s, `in_cubic`)*: off-canvas pull exit
  - `shrink_out` *(0.25s, `in_back`)*: scale-to-zero exit

### Scene Transitions (`10`)
`cut`, `fade`, `slide`, `match_cut`, `whip_pan`, `paper_swipe`, `tear_reveal`, `zoom_through`, `flash_cut`, `push`, `shape_wipe`

### Built-In Style Packs (`3`) & Feel (`3`)
- **`pack:paper_collage`**: `feel: "bouncy"`, 10 fps boil, white sticker outline, `paper_swipe`/`match_cut`/`tear_reveal`/`whip_pan`/`zoom_through`, **banned hues: `blue`, `navy`, `teal`** (use warm kraft `#E8DCC4`, off-white, coral red `#E05A47`, mustard `#D4A037`, olive `#5F7A61`, ink `#1A1917`), shot rhythm `1.2s–2.5s`, max 8 words/shot.
- **`pack:kinetic_type`**: `feel: "snappy"`, high contrast `7.0+`, `BricolageGrotesque` + `InstrumentSerif`, `whip_pan`/`flash_cut`/`push`/`shape_wipe`/`match_cut`, shot rhythm `0.8s–2.2s`, max 6 words/shot.
- **`pack:flat_explainer`**: `feel: "smooth"`, clean vector + `draw_on`/`slide`/`wipe`/`pop`/`drift`, `zoom_through`/`push`/`shape_wipe`/`fade`, subtle shadow blur, shot rhythm `1.5s–3.5s`, max 10 words/shot.
- **Project `feel`**: `"snappy"` (`out_cubic`/`in_cubic`), `"bouncy"` (`out_back`/`in_back`), `"smooth"` (`in_out_cubic`).

### Easings (`14`)
`linear`, `in_quad`, `out_quad`, `in_out_quad`, `in_cubic`, `out_cubic`, `in_out_cubic`, `in_expo`, `out_expo`, `in_out_expo`, `in_back`, `out_back`, `spring`, `cubic_bezier(x1,y1,x2,y2)`

### Parameterized Components (`4`), Themes (`3`), & Tokens (`7`)
- **Components**: `title_card(title, subtitle)`, `lower_third(title, subtitle)`, `stat_card(value, label)`, `callout(label, body)`
- **Themes**: `default_dark`, `default_light`, `sample_brand`
- **Tokens**: `$bg`, `$surface`, `$fg`, `$text`, `$muted`, `$accent`, `$accent_fg`

---

## 4. Pro Feature Mastery & Power Combinations

### 1. Continuous Pan & Morph Choreography (Eliminate Jarring Cuts)
Instead of chopping every beat into static scenes with generic transitions, keep related states inside **one scene** using sequenced `track` keyframes—or match exit/entry `x` tracks across a `cut` (`dur: 0.0`) so elements physically glide across the camera:
- **In-Scene Layout Morph**: Shrink an overlapping header card (`scale: 1 -> 0` + `opacity: 1 -> 0`) while morphing 8 scattered SVG cards into a neat `2×4` grid using synchronized `x` and `y` tracks (`in_out_cubic`), then stagger `checkmark` `scale` keyframes (`0 -> 1`, `out_back`, `+0.10s` step).
- **Horizontal Stripe Wipe Mask**: Layer 3 full-width `rect` bars (`y: "17%"`, `"50%"`, `"83%"`, `height: "35%"`) with staggered `x` tracks (`"155%" -> "50%"` offset by `0.06s`) to replicate After Effects multi-bar wipes inside any scene!

### 2. Three-Stage Motion Stacking (Nothing Static > 1s)
Combine three tracks on every hero element:
1. **Entrance (`0.0–0.35s`)**: `scale` `0 -> 1` (`out_back`) or `x`/`y` slide-in (`out_cubic`).
2. **Ambient (`0.35s–end`)**: gentle `bob` / `drift` / `boil` (`1–2 px` at `8–12 fps` for tactile collage) or slow camera push (`camera_push`).
3. **Pull-Off Exit (`dur - 0.35s -> dur`)**: accelerate off-canvas (`in_cubic`) or `shrink_out` (`in_back`) before the next shot lands. Never let heroes vanish silently—pull them off or wipe over them!

### 3. Curved Flight & Orbit Paths (`x` + `y` + `rotation`)
Pair asymmetric multi-keyframe `x` and `y` tracks with a synchronized `rotation` track (`+10° -> -12°`) to give airplanes, badges, and icons natural banked arcs—or burst 6 orbiting feature badges radially from screen center `("50%", "50%")` to ring coordinates using `out_back`.

### 4. Vector Art Strategy: Clean Pure-Rust SVG + Transparent PNG Hybrid
- When crafting icons, badges, clouds, or landmarks in SVG, use cubic/quadratic Beziers (`C`/`Q`), arcs (`A`), `<polygon>`, and `<g transform="...">`. Avoid `<filter>` and `<pattern>` (or pre-render them to PNG as flagged by `W_FALLBACK_RASTER`).
- When replicating complex UI screens or editorial collages, extract or render crisp transparent PNGs (`type: "image"`) and animate their transforms (`x`, `y`, `scale`, `rotation`, `opacity`) in SesMotion.

### 5. Diagnostic Inspection (`inspect`) & Validation Loops
Don't export blind! Run fast pre-flight checks before `--quality final`:
```powershell
target\release\sesmotion.exe validate project.ses.json
target\release\sesmotion.exe preview project.ses.json --out check.png --times 0.5,2.0,4.5
target\release\sesmotion.exe inspect project.ses.json --kind trace --range 0.0..5.0
target\release\sesmotion.exe inspect project.ses.json --kind curves --target hero
target\release\sesmotion.exe inspect project.ses.json --kind grid --range 0.0..4.0 --out grid.png
target\release\sesmotion.exe conform all --min-rate 0.95
```
- Use `trace` / `curves` / `energy` to catch stagnant gaps (`W_MOTION_STATIC_GAP`) or flat curves in text/numbers (~10× fewer tokens than dense screenshots).
- Use `grid` / `filmstrip` / `preview` to catch overlapping text (`W_TEXT_OVERLAP`), off-canvas clipping (`W_OFF_CANVAS`), or safe-zone violations (`W_SAFE_ZONE`) before final encode.

### 6. Procedural Scale with `extend` (QuickJS Sandbox)
For 15+ elements (confetti, starfields, timelines, staggered word walls), use `sesmotion extend define` + `test` (with deterministic seeded `rand()` and `scene` read-only queries) rather than hand-writing repetitive `add` commands.

---

## 5. Production Best Practices Checklist

- [ ] **Responsive `%` Layout**: Author `x`, `y`, `width`, `height` in `%` so scenes adapt cleanly across `9:16`, `16:9`, `1:1`, and `4:5`.
- [ ] **Reels Safe Zones (`9:16`)**: Keep all critical text and hero visuals inside `x: 50%` (`width <= 84%`) and `y: 16%..78%`.
- [ ] **Rhythm & Variety**: Alternate shot durations and transition types (`W_MOTION_REPEAT_TRANSITION` warns on consecutive identical transitions; `W_MOTION_UNIFORM_SHOTS` warns on flat shot pacing).
- [ ] **Copy Discipline**: Keep on-screen text punchy (`<= 6–8 words` per shot) and match `pack` typography rules.
- [ ] **Pack Hue Hygiene**: Never use blue/navy/teal under `pack:paper_collage` (`W_PACK_BANNED_HUE`).
- [ ] **Zero-Error Validation**: Fix all `severity: "error"` issues (`E_INVALID_SCHEMA`, `E_TIME_OUT_OF_SCENE`, `E_UNKNOWN_PROP`) before running `export`.
- [ ] **FFmpeg & Export Command**: Pass positional output path (`sesmotion.exe export scene.ses.json out.mp4 --quality draft|final`); run `sesmotion.exe doctor` if FFmpeg fails, and verify muxed streams (`h264` + `aac`) with `ffprobe` when `audio_tracks` are attached.
