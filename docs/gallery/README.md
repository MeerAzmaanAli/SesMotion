# SesMotion Example Gallery

Ready-to-run command batches and extension-tool recipes for common motion-graphics patterns.

## 1. Title Card (`9:16` Social Reel)

```json
[
  {
    "cmd": "add",
    "id": "card_bg",
    "type": "rect",
    "props": { "x": "50%", "y": "50%", "width": "84%", "height": "32%", "fill": "$surface", "corner_radius": 16 }
  },
  {
    "cmd": "add",
    "id": "headline",
    "type": "text",
    "props": { "x": "50%", "y": "46%", "text": "SesMotion v0.1", "size": 64, "fill": "$fg" },
    "anims": [{ "preset": "fade_in", "at": 0.0, "dur": 0.45, "ease": "out_cubic" }]
  },
  {
    "cmd": "add",
    "id": "subline",
    "type": "text",
    "props": { "x": "50%", "y": "56%", "text": "Deterministic motion as code", "size": 28, "fill": "$muted" },
    "anims": [{ "preset": "slide_up", "at": 0.2, "dur": 0.4, "ease": "out_cubic" }]
  }
]
```

## 2. Metric Spotlight (`scale_pop` + `count_up`)

```json
[
  {
    "cmd": "add",
    "id": "metric_value",
    "type": "text",
    "props": { "x": "50%", "y": "44%", "text": "100%", "size": 96, "fill": "$accent" },
    "anims": [{ "preset": "scale_pop", "at": 0.0, "dur": 0.45, "ease": "out_back" }]
  },
  {
    "cmd": "add",
    "id": "metric_label",
    "type": "text",
    "props": { "x": "50%", "y": "58%", "text": "Reproducible frames", "size": 32, "fill": "$fg" }
  }
]
```

## 3. Two-Scene Explainer (`scene_add` + `slide_up`)

```json
[
  {
    "cmd": "add",
    "id": "step_one",
    "type": "text",
    "props": { "x": "50%", "y": "50%", "text": "1. Author JSON or Script", "size": 52, "fill": "$fg" },
    "anims": [{ "preset": "fade_in", "at": 0.0, "dur": 0.4 }]
  },
  { "cmd": "scene_add", "id": "scene_2", "duration": 2.5 },
  {
    "cmd": "add",
    "id": "step_two",
    "type": "text",
    "props": { "x": "50%", "y": "50%", "text": "2. Validate & Export MP4/GIF", "size": 52, "fill": "$accent" },
    "anims": [{ "preset": "slide_up", "at": 0.0, "dur": 0.45 }]
  }
]
```

## 4. Custom Scripted Tools (`extend`)

Five reference scripted tools are maintained in `crates/sesmotion-engine/tests/example_tools_tests.rs`:

- `particles`: Seeded deterministic particle field inside the safe zone.
- `radial_layout`: Evenly spaced circular node arrangement using `Math.TAU`.
- `data_driven_bar_chart`: Dynamic bar heights and labels from an input array.
- `grid`: Uniform `rows x cols` card grid.
- `staggered_text_wall`: Multi-line kinetic typography stack.
