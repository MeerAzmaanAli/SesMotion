---
name: sesmotion
description: Create deterministic motion-graphics reels, explainer cards, and animated clips using SesMotion's CLI or MCP server.
---

# SesMotion Skill

Use this skill when generating animated videos, motion-graphics reels, GIFs, or PNG sequences with SesMotion.

## Steps

1. **Read the spec first**: Run `sesmotion spec` or call the `spec` MCP tool to inspect exact `cmd` tags, item property names, animation presets, easings, and theme tokens (`$bg`, `$surface`, `$fg`, `$muted`, `$accent`).
2. **Initialize or target a project**:
   - CLI: `sesmotion new reel.sesm.json --ratio 9:16 --fps 30 --theme default_dark`
   - MCP: Omit `project` to work in the active in-memory session, or pass `"project": "reel.sesm.json"` to persist to disk.
3. **Author scenes with `apply`**:
   - Add scenes with `{ "cmd": "scene_add", "id": "scene_2", "duration": 2.5 }`.
   - Add items with `{ "cmd": "add", "id": "...", "type": "text|rect|circle|line|group|image|svg", "props": { ... } }`.
   - Attach animations with `{ "cmd": "animate", "id": "...", "anim": { "preset": "fade_in", "at": 0.0, "dur": 0.5 } }`.
   - Keep `id` values `snake_case`.
   - Use `size` and `fill` on `text`; use `width`, `height`, `fill`, `corner_radius` on `rect`.
4. **Validate before rendering**: Run `validate` and resolve any `error` issues.
5. **Preview key timestamps**: Run `preview` with `times_s` across each scene and a `contact_sheet` path, then verify placement and timing.
6. **Export**: Check `sesmotion doctor` if exporting `mp4`, then run `export` (`quality: "draft"` for quick checks, `"final"` for delivery).

## Extending with Macros vs. Scripts

- **Macro**: Choose a macro for fixed-structure templates with `{{param}}` substitution (`title_card`, `lower_third`, `stat_card`, `callout`).
- **Script (`extend`)**: Choose a sandboxed script when you need loops, math (`Math.cos`, `Math.sin`, `lerp`, `clamp`), deterministic `rand()`, data arrays, or `scene.canvas` measurements (`particles`, `radial_layout`, `data_driven_bar_chart`, `grid`, `staggered_text_wall`). Always `define` and `test` via `extend`; a tool registers only if scratch execution and `validate` both pass.
