# SesMotion

<p align="center">
  <img src="assets/logo.jpg" alt="SesMotion Logo" width="220" />
</p>

**SesMotion** is a deterministic, agent-native 2D motion-graphics engine written in Rust. It compiles a versioned JSON scene graph into reproducible frames and exports **MP4** (H.264 via FFmpeg), **GIF**, and **PNG sequences** through a unified CLI (`sesmotion`) and stdio **MCP server** (`sesmotion-mcp`).

---

## Features

- **Deterministic Rendering**: Pure software renderer (`sesmotion-render`) supporting rectangles, rounded rectangles, ellipses, lines, text, PNG/SVG assets, offscreen shadow/blur/glow, masks/clipping, and blend modes (`multiply`, `screen`, `overlay`).
- **Animation & Kinetic Typography**: Keyframe tracks, easing curves & springs, 10 built-in presets (`fade_in`, `slide_up`, `scale_pop`, `draw_on`, `bounce`, etc.), text reveals (`per_word`, `per_letter`, `typewriter`, `count_up`), motion paths, loops, scene transitions (`cut`, `fade`, `slide`), SRT/JSON word timing, and marker-driven kinetic presets (`pop_on_beat`, `word_highlight`, `scale_on_stress`).
- **Audio & Ducking**: Multi-track WAV mixdown with fades, voiceover ducking, deterministic beat marker detection, and AAC muxing into MP4 via FFmpeg.
- **Pre-Flight Validation**: Fast layout, safe-zone, overlap, contrast, and timing checks (`validate`) with actionable fix hints before rendering.
- **Visual Preview**: Render contact sheets across timestamps (`preview`) with scene descriptions.
- **Extensions (`extend`)**: Reusable parameterized macros and a pure-Rust sandboxed JS-subset API (`sesmotion-script`) with read-only `scene` access, `Math` helpers, seeded `rand()`, and `cmd` builders—gated by scratch execution and `validate`.

## What's New in v3

- **Vector Paths & Path Reuse (`P20`)**: Reusable `Project.paths`, 7 named shapes, path boolean/trim/offset/simplify/smooth ops, `follow_path`, `draw_on`, text-on-path, and `W_PATH_*` lint.
- **Motion Library & Choreography (`P21`)**: 18 data-driven motions, 10 scene transitions (including `match_cut` morphing), `choreo_stagger`/`cascade`/`sequence`/`on_beat`, `Feel` (`snappy`/`bouncy`/`smooth`), and `W_MOTION_*` rhythm lint.
- **Style Packs & Recipes (`P22`)**: Built-in `pack:paper_collage`, `pack:kinetic_type`, and `pack:flat_explainer` packs, 7 parameterized recipes, seeded micro-variation, curated mood palettes, and `W_PACK_*` lint.
- **Linear-Light Compositing & Calibration (`P23`)**: 32-bit float linear-light compositing with 4×4 Bayer dithering, analytical AA, text kerning, 12-scene AE calibration suite, and blind A/B benchmark protocol.
- **Expressions, Precomps, & Effects (`P24`–`P26`)**: Deterministic `wiggle`/`linear`/`ease`/`clamp`/`noise` expressions, cycle-checked property links (`E_EXPR_CYCLE`), nested precomps, time remapping, null parenting, ordered `EffectsStack`, layer styles, custom effect CPU/GPU-fallback registry, and seeded particles.
- **Reference Video Analysis (`P27`)**: Shot cut detection, dense per-shot contact sheets, trajectory motion fitting, dominant palette & beat extraction, `compare_motion`, and recipe candidate export.

---

## Prerequisites

- **Rust** toolchain (pinned in `rust-toolchain.toml`)
- **FFmpeg** on `PATH` (required for `mp4` export; `gif` and `png` sequence exports work without FFmpeg)

---

## Getting Started

### Build from source

```bash
cargo build --release -p sesmotion-cli -p sesmotion-mcp
```

The binaries are produced at `target/release/sesmotion` (or `sesmotion.exe` on Windows) and `target/release/sesmotion-mcp`.

### Verify FFmpeg

```bash
sesmotion doctor
```

---

## How to Use (CLI)

### 1. Inspect the engine specification

```bash
sesmotion spec
```

Prints supported item types, commands, presets, easings, theme tokens (`$bg`, `$surface`, `$fg`, `$muted`, `$accent`), built-in components, and registered extension tools.

### 2. Create a project

```bash
sesmotion new intro.sesm.json --ratio 16:9 --fps 30 --theme default_dark
```

Supported ratios: `16:9`, `9:16`, `1:1`, `4:5`. Themes: `default_dark`, `default_light`, `sample_brand`.

### 3. Apply a command batch

Create `commands.json`:

```json
[
  {
    "cmd": "add",
    "id": "card",
    "type": "rect",
    "props": {
      "x": "50%",
      "y": "50%",
      "width": "76%",
      "height": "44%",
      "fill": "$surface",
      "corner_radius": 20
    },
    "anims": [
      { "preset": "fade_in", "at": 0.0, "dur": 0.45, "ease": "out_cubic" }
    ]
  },
  {
    "cmd": "add",
    "id": "title",
    "type": "text",
    "props": {
      "x": "50%",
      "y": "46%",
      "width": "70%",
      "height": 90,
      "text": "SesMotion",
      "size": 72,
      "fill": "$fg"
    },
    "anims": [
      { "preset": "per_letter", "at": 0.2, "dur": 0.9, "ease": "out_cubic" }
    ]
  },
  {
    "cmd": "add",
    "id": "subtitle",
    "type": "text",
    "props": {
      "x": "50%",
      "y": "62%",
      "width": "70%",
      "height": 56,
      "text": "Motion Graphics as Code",
      "size": 28,
      "fill": "$accent"
    },
    "anims": [
      { "preset": "slide_up", "at": 1.0, "dur": 0.5, "ease": "out_cubic" }
    ]
  }
]
```

Apply it atomically:

```bash
sesmotion apply intro.sesm.json --commands @commands.json
```

### 4. Validate and preview

```bash
sesmotion validate intro.sesm.json
sesmotion preview intro.sesm.json --times 0.4,1.2,2.4 --sheet preview.png --width 480
```

### 5. Export

```bash
# Final 1080p MP4
sesmotion export intro.sesm.json out.mp4 --format mp4 --quality final

# Animated GIF or PNG sequence directory
sesmotion export intro.sesm.json out.gif --format gif --quality draft
sesmotion export intro.sesm.json frames_dir --format png --quality final
```

### 6. Custom scripted tools (`extend`)

```bash
sesmotion extend define intro.sesm.json --manifest @manifest.json --script @tool.js --scope project
sesmotion extend test intro.sesm.json --name my_tool --scope project
sesmotion extend list intro.sesm.json
sesmotion extend remove intro.sesm.json --name my_tool --scope project
```

`extend test` runs the tool's `example` against a scratch scene and executes `validate`; the tool is registered only if both pass.

### 7. Inspection, Reference Analysis, Diff & Conformance

```bash
sesmotion spec --tier 1
sesmotion inspect intro.sesm.json --kind trace --range 0.0..5.0 --out trace.json
sesmotion analyze ref.mp4 --out analysis_dir
sesmotion diff a.sesm.json b.sesm.json
sesmotion conform all --min-rate 0.95
sesmotion gaps
```

---

## How to Use (MCP Server)

Run `sesmotion-mcp` over stdio (JSON-RPC 2.0) or Streamable HTTP (`sesmotion-mcp --http 0.0.0.0:8080`) to expose nine tools to any MCP-compatible AI agent:

| Tool | Purpose |
| --- | --- |
| `spec` | Discover schema, commands, presets, easings, theme tokens, and registered tools (`tier`: 1, 2, or 3) |
| `apply` | Atomically apply a `commands` batch to a project or in-memory session |
| `get` | Inspect project summary, scene, or item properties |
| `validate` | Check layout, safe zones, contrast, overlap, and timing |
| `preview` | Render frames at `times_s` and write an optional `contact_sheet` PNG |
| `export` | Render and export `mp4`, `gif`, or `png_sequence` (`draft` or `final`) |
| `history` | `undo`, `redo`, or `list` session snapshots |
| `extend` | `define`, `test`, `list`, or `remove` custom scripted tools |
| `inspect` | Inspect motion traces, onion skins, timelines, curves, energy, grids, filmstrips, or comparisons |

---

## Workspace Crates

| Crate | Responsibility |
| --- | --- |
| `sesmotion-core` | Schema v1, item arena tree, typed properties, units, colors, structured errors |
| `sesmotion-layout` | Unit/anchor resolution, group layout, text shaping & auto-fit |
| `sesmotion-anim` | Keyframes, easings, springs, presets, motion paths, captions, pure `evaluate` |
| `sesmotion-render` | Display list, software renderer, SVG/PNG media, shadows/blur/glow, masks, blend modes |
| `sesmotion-encode` | Parallel frame pipeline, scene content-hash cache, FFmpeg pipe, WAV audio mix/mux/beats |
| `sesmotion-validate` | Platform-aware validation rules and fix hints |
| `sesmotion-script` | Sandboxed JS-subset evaluator, script API, per-project & personal tool registries |
| `sesmotion-engine` | Unified `Session` facade, transactions, undo/redo, macros, `spec`, `preview` |
| `sesmotion-cli` | `sesmotion` command-line binary |
| `sesmotion-mcp` | `sesmotion-mcp` stdio JSON-RPC 2.0 server |

---

## License

Dual-licensed under **MIT** or **Apache-2.0**.
