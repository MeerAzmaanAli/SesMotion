# PROGRESS.md — SesMotion Phase Progress

Detailed task checklist is tracked in `memory-bank/progress.md`.

## Phase 0: Foundations
- [x] P0-T1 [S] Cargo workspace with all crates empty, pinned toolchain, rustfmt and clippy configuration.
- [x] P0-T2 [S] CI on Linux, macOS and Windows: fmt, clippy, test.
- [x] P0-T3 [S] Create AGENTS.md, NAMING.md, DECISIONS.md (seeded with D-001 to D-011) and PROGRESS.md from this document.
- [x] P0-T4 [M] Scene schema v1 as Rust types with serde and generated JSON Schema; round-trip test.

## Phase 1: Scene core and commands
- [x] P1-T1 [M] Item arena tree with parent and child links, z-order, unique id enforcement.
- [x] P1-T2 [M] Property model per item type: typed props, defaults, parsing of units, colors and anchors, built on an item type registry. The schema reserves z, pivot, camera, audio tracks and markers.
- [x] P1-T3 [M] Commands add, set, remove, move, group.
- [x] P1-T4 [L] Transactions: atomic batches with rollback, snapshots, undo and redo, diff.
- [x] P1-T5 [S] Structured errors with code, path, message and hint.
- [x] P1-T6 [S] JSON load and save with a version field and a migration stub.

## Phase 2: Static rendering (includes go or no-go spike)
- [x] P2-T1 [M] Layout: resolve units and anchors into pixel rectangles.
- [x] P2-T2 [M] Display list and the Renderer trait.
- [x] P2-T3 [M] tiny-skia renderer for rect, rounded rect, ellipse, line, fill, stroke, linear gradient, opacity, rotation, scale.
- [x] P2-T4 [L] Text: bundled default fonts, shaping with cosmic-text, wrapping, alignment, weight, letter spacing, highlight, auto-fit.
- [x] P2-T5 [M] Images and SVG through resvg.
- [x] P2-T6 [M] Shadow, blur and glow using offscreen layers and a separable Gaussian blur.
- [x] P2-T7 [S] Single frame PNG export.
- [x] P2-T8 [M] Spike report: render three reference frames natively and compare text quality and blur speed against an HTML render. Record go or no-go for D-002 in DECISIONS.md.

## Phase 3: Time and animation
- [x] P3-T1 [S] Time model: seconds in files, integer frames in the engine.
- [x] P3-T2 [M] Keyframe tracks and interpolation for numbers, colors and units.
- [x] P3-T3 [S] Easing library and springs.
- [x] P3-T4 [M] The pure evaluate(scene, frame, subframe) function.
- [x] P3-T5 [M] Ten presets: fade_in, fade_out, slide_up, slide_down, slide_left, slide_right, scale_pop, wipe, draw_on, bounce.
- [x] P3-T6 [M] Text reveals: per_word, per_letter, typewriter, count_up.
- [x] P3-T7 [M] Stagger and relative timing (after_previous, with_previous).
- [x] P3-T8 [M] Scenes and the transitions cut, fade and slide.

## Phase 4: Export pipeline
- [x] P4-T1 [M] Parallel frame loop with ordered delivery to the encoder.
- [x] P4-T2 [M] FFmpeg pipe encoder for H.264 and the sesmotion doctor check.
- [x] P4-T3 [S] PNG sequence and GIF export.
- [x] P4-T4 [M] Scene-level frame cache keyed by content hash.
- [x] P4-T5 [S] Draft and final quality presets, platform presets.

## Phase 5: Agent interface
- [x] P5-T1 [M] Session facade in sesmotion-engine as the single API for all front ends.
- [x] P5-T2 [M] CLI subcommands: new, apply, get, validate, preview, export, spec, doctor.
- [x] P5-T3 [L] MCP stdio server with the seven tools and minimal schemas.
- [x] P5-T4 [M] spec output: schema, command grammar, presets, easings, theme tokens, examples.
- [x] P5-T5 [M] preview with several frame times, contact sheet and a text description of the scene.
- [x] P5-T6 [S] Token budget test: tool definitions stay under 1,200 tokens.
- [x] P5-T7 [M] AGENTS.md, SKILL.md and llms.txt for the product itself, so other agents can use it.

## Phase 6: Validation
- [x] P6-T1 [M] Rule engine with severities and per-platform configuration.
- [x] P6-T2 [M] Rules: off canvas and safe zone, overlap, contrast, minimum size, overflow.
- [x] P6-T3 [S] Rules: timing outside scene, timeline gaps, missing assets.
- [x] P6-T4 [S] Fix hints for every rule.

## Phase 7: Style system and components
- [x] P7-T1 [M] Theme tokens for palette, fonts, sizes, default easing and durations.
- [x] P7-T2 [S] Theme switching.
- [x] P7-T3 [M] Components title_card, lower_third, stat_card and callout as parameterized item groups.
- [x] P7-T4 [S] Bundled font set with licence check.
- [x] P7-T5 [S] Sample brand kit.

## Phase 8: Effects polish
- [x] P8-T1 [M] Masks and clipping.
- [x] P8-T2 [S] Blend modes: multiply, screen, overlay.
- [x] P8-T3 [M] Simple motion paths (line and bezier) and loops.
- [x] P8-T4 [S] Tune glow and shadow quality against performance targets.

## Phase 9: Extension system
- [x] P9-T1 [M] Macros: define, store and run a named parameterized command batch; rebuild the four components as macros.
- [x] P9-T2 [L] sesmotion-script crate: embedded QuickJS, sandbox with instruction, memory and time limits, no clock, files or network, seeded random.
- [x] P9-T3 [M] Script API: read-only scene access, math helpers, command builders that mirror the command grammar. A script returns a command list and cannot edit the scene.
- [x] P9-T4 [M] Tool manifest and registry, stored per project and in a personal library, with the tool version recorded in the project.
- [x] P9-T5 [L] The extend MCP tool and CLI subcommand with define, test, list and remove. test runs the example on a scratch scene and runs validate; a tool registers only if both pass.
- [x] P9-T6 [S] List registered tools in the spec output as one line each; raise the token budget test to 1,500 tokens for all eight tools.
- [x] P9-T7 [M] Five example tools kept as tests and documentation: particles, radial layout, data-driven bar chart, grid, staggered text wall.
- [x] P9-T8 [S] Extend AGENTS.md and SKILL.md for the product: when to use a macro, when to script.

## Phase 10: Evaluation and hardening
- [x] P10-T1 [L] Agent evaluation suite of ten reel briefs, two of which need a custom tool, with the metrics from section 4.10.
- [x] P10-T2 [M] Benchmarks for frame time, startup, export time and binary size.
- [x] P10-T3 [S] Fuzz the JSON loader.
- [x] P10-T4 [M] Example gallery and documentation.
- [x] P10-T5 [M] Release builds for three operating systems and a v0.1 tag.

## Phase 11: Audio and kinetic typography
- [x] P11-T1 [M] Audio tracks in the project model: clips with start, offset, volume and fades; mixdown and mux through FFmpeg.
- [x] P11-T2 [M] Beat markers computed from a music file, plus manual markers; items can start at a marker.
- [x] P11-T3 [L] Word timing: import word timestamps from an SRT or JSON file and drive caption items from them.
- [x] P11-T4 [M] Kinetic text presets driven by markers: pop on beat, word-by-word highlight, scale on stress.
- [x] P11-T5 [S] Ducking: lower the music under a voiceover.
