# SesMotion — Agent Usage Guide

SesMotion is a deterministic motion-graphics engine and CLI/MCP toolset for creating multi-scene animations and exporting MP4, GIF, or PNG sequences.

## Golden Workflow

1. **Discover grammar & tokens**: Call `spec` (MCP) or `sesmotion spec` (CLI) once at the start of a session.
2. **Build scenes & items atomically**: Use `apply` with a `commands` array (`scene_add`, `add`, `set`, `animate`, `group`, `move`, `remove`, `theme_set`).
3. **Inspect & validate**: Call `validate` and `get` to catch layout, timing, or contrast issues before rendering.
4. **Visual check**: Call `preview` with representative `times_s` (e.g. `[0.2, 1.5, 3.0]`) and a `contact_sheet` PNG path to inspect frames and text descriptions.
5. **Fix or undo**: Use `apply` to adjust properties, or `history` (`undo` / `redo` / `list`) to roll back a batch.
6. **Export**: Call `export` with `output`, `format` (`mp4`, `gif`, `png_sequence`), and `quality` (`draft`, `final`).

## CLI Subcommands

- `sesmotion spec` — Print schema, command grammar, presets, easings, theme tokens, registered tools, and examples.
- `sesmotion doctor` — Check `ffmpeg` availability on `PATH`.
- `sesmotion new <project.sesm.json> [--ratio 9:16|16:9|1:1|4:5] [--fps 30] [--theme default_dark]`
- `sesmotion apply <project.sesm.json> --commands <commands.json|-> [--scene <id>]`
- `sesmotion get <project.sesm.json> [--id <scene_or_item_id>]`
- `sesmotion validate <project.sesm.json>`
- `sesmotion preview <project.sesm.json> --times 0.0,1.5 [--sheet sheet.png] [--width 360]`
- `sesmotion export <project.sesm.json> --output out.mp4 [--format mp4|gif|png_sequence] [--quality draft|final]`
- `sesmotion extend <define|test|list|remove> ...` — Manage custom scripted tools.

## MCP Server (`sesmotion-mcp`)

Run `sesmotion-mcp` over stdio (JSON-RPC 2.0). Eight tools are exposed:

- `spec` — Return schema, commands, presets, easings, theme tokens, registered tools, and examples.
- `apply` — Apply `commands` atomically (optional `project` path and `scene_id`).
- `get` — Read project summary, scene, or item by `item_id`.
- `validate` — Run layout, timing, and contrast checks.
- `preview` — Render frames at `times_s` and optionally write a `contact_sheet` PNG.
- `export` — Export to `mp4`, `gif`, or `png_sequence` at `draft` or `final` quality.
- `history` — `undo`, `redo`, or `list` snapshots.
- `extend` — `define`, `test`, `list`, or `remove` custom scripted tools (registers only after passing scratch execution + `validate`).

## Macros vs. Scripts

- **Use a macro** when you have a fixed-structure command batch that only needs `{{param}}` substitution (for example `title_card`, `lower_third`, `stat_card`, `callout`, or a custom badge).
- **Use a script** (`extend` + `sesmotion-script`) when you need loops, trigonometry/math (`Math.cos`, `Math.sin`, `lerp`, `clamp`), deterministic seeded randomness (`rand()`), data-driven layouts, or read-only `scene.canvas` dimensions (for example `particles`, `radial_layout`, `data_driven_bar_chart`, `grid`, `staggered_text_wall`). Scripts run in a sandbox with instruction/memory/time limits, no clock/files/network, and return a command array without mutating the scene directly.

## Error Handling

Every error returns a structured payload with `code`, `path`, `message`, and `hint`. Always read `hint` before retrying.
