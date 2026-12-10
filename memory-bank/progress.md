# Progress

**Last updated:** 2026-12-10

## Done
- [x] P0-T1 — Cargo workspace with all 10 crates, pinned toolchain, rustfmt and clippy configuration.
- [x] P0-T2 — CI on Linux, macOS and Windows: fmt, clippy, test.
- [x] P0-T3 — Root source-of-truth docs (`AGENTS.md`, `NAMING.md`, `DECISIONS.md`, `PROGRESS.md`).
- [x] P0-T4 — Scene schema v1 (`sesmotion-core`), JSON Schema snapshot (`schemas/scene.v1.schema.json`), and round-trip tests.
- [x] P1-T1 — Arena-backed `SceneTree` with parent/child links, z-order, and unique ID enforcement.
- [x] P1-T2 — Typed property model, unit/color/anchor parsing, and `ItemRegistry::v1`.
- [x] P1-T3 — Scene editing commands (`add`, `set`, `remove`, `move`, `group`) in `sesmotion-engine`.
- [x] P1-T4 — Atomic transactions, rollback, snapshots, undo/redo, and `diff_trees` in `sesmotion-engine`.
- [x] P1-T5 — `StructuredError` (code, path, message, hint) in `sesmotion-core` and `sesmotion-engine`.
- [x] P1-T6 — Versioned JSON load/save and migration stub in `sesmotion-core`.
- [x] P2-T1 — Layout unit and anchor resolution (`sesmotion-layout`).
- [x] P2-T2 — `DisplayList`, `build_display_list`, and `Renderer` trait (`sesmotion-render`).
- [x] P2-T3 — `SoftwareRenderer` for rect, rounded rect, ellipse, line, fill, stroke, linear gradient, opacity, rotation, and scale (`D-012`).
- [x] P2-T4 — Text layout, wrapping, alignment, letter spacing, highlight, auto-fit, and fallback rasterizer (`D-013`).
- [x] P2-T5 — Image decoding (`image`) and SVG primitive lowering (`D-013`).
- [x] P2-T6 — Offscreen layer effects: separable Gaussian blur, drop shadow, and outer glow.
- [x] P2-T7 — Single-frame PNG export and `FrameSink` trait (`sesmotion-encode`).
- [x] P2-T8 — Phase 2 spike report (`docs/phase2-spike-report.md`) and **GO** decision for `D-002` (`20.90 ms` for 20-item `1080x1920`).
- [x] P3-T1 — Time model: seconds in files, integer frames in the engine (`sesmotion-anim`).
- [x] P3-T2 — Keyframe tracks and interpolation for numbers, colors, and units (`sesmotion-anim`).
- [x] P3-T3 — Easing library (`linear`, `quad`, `cubic`, `expo`, `back`, `cubic_bezier`) and damped springs (`sesmotion-anim`).
- [x] P3-T4 — Pure `evaluate(scene, frame, subframe)` function with out-of-scene timing checks (`sesmotion-anim`).
- [x] P3-T5 — Ten animation presets (`fade_in`, `fade_out`, `slide_*`, `scale_pop`, `wipe`, `draw_on`, `bounce`).
- [x] P3-T6 — Text reveals (`per_word`, `per_letter`, `typewriter`, `count_up`).
- [x] P3-T7 — Stagger and relative timing (`after_previous`, `with_previous`).
- [x] P3-T8 — Multi-scene timeline (`evaluate_project`) and `cut`/`fade`/`slide` transitions.
- [x] P4-T1 — Parallel frame loop (`rayon`) with ordered delivery and FNV-1a hashes (`sesmotion-encode`).
- [x] P4-T2 — FFmpeg H.264 pipe encoder (`FfmpegPipeSink`) and `check_ffmpeg` doctor check.
- [x] P4-T3 — `PngSequenceSink` and `GifSink` export sinks.
- [x] P4-T4 — Scene-level `FrameCache` keyed by content hash (`export_project_cached`).
- [x] P4-T5 — `QualityPreset` (`Draft`/`Final`) and `PlatformPreset` (`Reels`/`YouTube`/`Square`/`InstagramFeed`).

## In Progress
- [ ] Phase 6 — Validation (all tasks complete; awaiting human review)

## Blocked
_Nothing yet._

## Up Next
- [ ] Phase 7 — Style system and components (`P7-T1`: Theme tokens for palette, fonts, sizes, default easing and durations)

---

## Full Phase Status

### Phase 0: Foundations
- [x] P0-T1 [S] Cargo workspace with all crates empty, pinned toolchain, rustfmt and clippy configuration.
- [x] P0-T2 [S] CI on Linux, macOS and Windows: fmt, clippy, test.
- [x] P0-T3 [S] Create AGENTS.md, NAMING.md, DECISIONS.md (seeded with D-001 to D-011) and PROGRESS.md from this document.
- [x] P0-T4 [M] Scene schema v1 as Rust types with serde and generated JSON Schema; round-trip test.

### Phase 1: Scene core and commands
- [x] P1-T1 [M] Item arena tree with parent and child links, z-order, unique id enforcement.
- [x] P1-T2 [M] Property model per item type: typed props, defaults, parsing of units, colors and anchors, built on an item type registry. The schema reserves z, pivot, camera, audio tracks and markers.
- [x] P1-T3 [M] Commands add, set, remove, move, group.
- [x] P1-T4 [L] Transactions: atomic batches with rollback, snapshots, undo and redo, diff.
- [x] P1-T5 [S] Structured errors with code, path, message and hint.
- [x] P1-T6 [S] JSON load and save with a version field and a migration stub.

### Phase 2: Static rendering (includes go or no-go spike)
- [x] P2-T1 [M] Layout: resolve units and anchors into pixel rectangles.
- [x] P2-T2 [M] Display list and the Renderer trait.
- [x] P2-T3 [M] tiny-skia renderer for rect, rounded rect, ellipse, line, fill, stroke, linear gradient, opacity, rotation, scale.
- [x] P2-T4 [L] Text: bundled default fonts, shaping with cosmic-text, wrapping, alignment, weight, letter spacing, highlight, auto-fit.
- [x] P2-T5 [M] Images and SVG through resvg.
- [x] P2-T6 [M] Shadow, blur and glow using offscreen layers and a separable Gaussian blur.
- [x] P2-T7 [S] Single frame PNG export.
- [x] P2-T8 [M] Spike report: render three reference frames natively and compare text quality and blur speed against an HTML render. Record go or no-go for D-002 in DECISIONS.md.

### Phase 3: Time and animation
- [x] P3-T1 [S] Time model: seconds in files, integer frames in the engine.
- [x] P3-T2 [M] Keyframe tracks and interpolation for numbers, colors and units.
- [x] P3-T3 [S] Easing library and springs.
- [x] P3-T4 [M] The pure evaluate(scene, frame, subframe) function.
- [x] P3-T5 [M] Ten presets: fade_in, fade_out, slide_up, slide_down, slide_left, slide_right, scale_pop, wipe, draw_on, bounce.
- [x] P3-T6 [M] Text reveals: per_word, per_letter, typewriter, count_up.
- [x] P3-T7 [M] Stagger and relative timing (after_previous, with_previous).
- [x] P3-T8 [M] Scenes and the transitions cut, fade and slide.

### Phase 4: Export pipeline
- [x] P4-T1 [M] Parallel frame loop with ordered delivery to the encoder.
- [x] P4-T2 [M] FFmpeg pipe encoder for H.264 and the sesmotion doctor check.
- [x] P4-T3 [S] PNG sequence and GIF export.
- [x] P4-T4 [M] Scene-level frame cache keyed by content hash.
- [x] P4-T5 [S] Draft and final quality presets, platform presets.

### Phase 5: Agent interface
- [x] P5-T1 [M] Session facade in sesmotion-engine as the single API for all front ends.
- [x] P5-T2 [M] CLI subcommands: new, apply, get, validate, preview, export, spec, doctor.
- [x] P5-T3 [L] MCP stdio server with the seven tools and minimal schemas.
- [x] P5-T4 [M] spec output: schema, command grammar, presets, easings, theme tokens, examples.
- [x] P5-T5 [M] preview with several frame times, contact sheet and a text description of the scene.
- [x] P5-T6 [S] Token budget test: tool definitions stay under 1,200 tokens.
- [x] P5-T7 [M] AGENTS.md, SKILL.md and llms.txt for the product itself, so other agents can use it.

### Phase 6: Validation
- [x] P6-T1 [M] Rule engine with severities and per-platform configuration.
- [x] P6-T2 [M] Rules: off canvas and safe zone, overlap, contrast, minimum size, overflow.
- [x] P6-T3 [S] Rules: timing outside scene, timeline gaps, missing assets.
- [x] P6-T4 [S] Fix hints for every rule.

### Phase 7: Style system and components
- [ ] P7-T1 [M] Theme tokens for palette, fonts, sizes, default easing and durations.
- [ ] P7-T2 [S] Theme switching.
- [ ] P7-T3 [M] Components title_card, lower_third, stat_card and callout as parameterized item groups.
- [ ] P7-T4 [S] Bundled font set with licence check.
- [ ] P7-T5 [S] Sample brand kit.

### Phase 8: Effects polish
- [ ] P8-T1 [M] Masks and clipping.
- [ ] P8-T2 [S] Blend modes: multiply, screen, overlay.
- [ ] P8-T3 [M] Simple motion paths (line and bezier) and loops.
- [ ] P8-T4 [S] Tune glow and shadow quality against performance targets.

### Phase 9: Extension system
- [ ] P9-T1 [M] Macros: define, store and run a named parameterized command batch; rebuild the four components as macros.
- [ ] P9-T2 [L] sesmotion-script crate: embedded QuickJS, sandbox with instruction, memory and time limits, no clock, files or network, seeded random.
- [ ] P9-T3 [M] Script API: read-only scene access, math helpers, command builders that mirror the command grammar. A script returns a command list and cannot edit the scene.
- [ ] P9-T4 [M] Tool manifest and registry, stored per project and in a personal library, with the tool version recorded in the project.
- [ ] P9-T5 [L] The extend MCP tool and CLI subcommand with define, test, list and remove. test runs the example on a scratch scene and runs validate; a tool registers only if both pass.
- [ ] P9-T6 [S] List registered tools in the spec output as one line each; raise the token budget test to 1,500 tokens for all eight tools.
- [ ] P9-T7 [M] Five example tools kept as tests and documentation: particles, radial layout, data-driven bar chart, grid, staggered text wall.
- [ ] P9-T8 [S] Extend AGENTS.md and SKILL.md for the product: when to use a macro, when to script.

### Phase 10: Evaluation and hardening
- [ ] P10-T1 [L] Agent evaluation suite of ten reel briefs, two of which need a custom tool, with the metrics from section 4.10.
- [ ] P10-T2 [M] Benchmarks for frame time, startup, export time and binary size.
- [ ] P10-T3 [S] Fuzz the JSON loader.
- [ ] P10-T4 [M] Example gallery and documentation.
- [ ] P10-T5 [M] Release builds for three operating systems and a v0.1 tag.

### Phase 11: Audio and kinetic typography (Post-v1)
- [ ] P11-T1 [M] Audio tracks in the project model: clips with start, offset, volume and fades; mixdown and mux through FFmpeg.
- [ ] P11-T2 [M] Beat markers computed from a music file, plus manual markers; items can start at a marker.
- [ ] P11-T3 [L] Word timing: import word timestamps from an SRT or JSON file and drive caption items from them.
- [ ] P11-T4 [M] Kinetic text presets driven by markers: pop on beat, word-by-word highlight, scale on stress.
- [ ] P11-T5 [S] Ducking: lower the music under a voiceover.

### Phase 12: Charts, data and maps (Post-v1)
- [ ] P12-T1 [M] Data sources: CSV and JSON files bound to items, content-hashed so caching stays correct.
- [ ] P12-T2 [L] Chart item types through the registry: bar, line, pie, donut, counter, progress ring.
- [ ] P12-T3 [M] Chart animation presets: grow, draw-on, count-up, stagger by category.
- [ ] P12-T4 [L] Maps: GeoJSON or SVG region maps with highlight, zoom and labels; no map tiles.
- [ ] P12-T5 [M] Data-driven components: scoreboard, ranking race, timeline.

### Phase 13: Depth, camera and parallax (2.5D) (Post-v1)
- [ ] P13-T1 [M] Activate the reserved z field and the per-scene camera: pan, zoom, rotate.
- [ ] P13-T2 [M] Perspective-style scaling and parallax shift by depth.
- [ ] P13-T3 [S] Camera presets: slow push, drift, shake, whip pan.
- [ ] P13-T4 [M] Depth of field: blur by distance from a focus depth.
- [ ] P13-T5 [S] Validation: items outside the camera view and depth order conflicts.

### Phase 14: Motion blur and animation principles (Post-v1)
- [ ] P14-T1 [M] Sub-frame sampling for motion blur with shutter angle and sample count, averaged in linear color.
- [ ] P14-T2 [S] Anticipation and overshoot presets built on in_back and out_back.
- [ ] P14-T3 [M] Follow-through and overlap: a follow property that delays secondary parts and lets them settle.
- [ ] P14-T4 [S] Squash and stretch preset.

### Phase 15: Rigging, cut-out and stop-motion (Post-v1)
- [ ] P15-T1 [M] Pivot points: rotate and scale around the pivot.
- [ ] P15-T2 [L] Bones: a skeleton item with a joint hierarchy, items bound to bones, pose keyframes.
- [ ] P15-T3 [M] Two-bone inverse kinematics for limbs.
- [ ] P15-T4 [M] Image sequence and sprite sheet items, frame holds (animate on twos) and a boil effect for a stop-motion look.
- [ ] P15-T5 [M] Cut-out character template with swappable mouth shapes driven by word timing.

### Phase 16: Video clips, mattes and UI motion (Post-v1)
- [ ] P16-T1 [L] Video item: frame-by-frame decode through FFmpeg, trim, speed, mute.
- [ ] P16-T2 [M] Alpha and luma mattes: an item can act as the matte of another.
- [ ] P16-T3 [M] UI motion kit as macros: button press, toggle, loading spinner, screen transition, list stagger.
- [ ] P16-T4 [S] Seamless loop check: a validation rule that the first and last frames match within a tolerance; loop export for GIF and WebM.

### Phase 17: 3D module (optional, spike-gated) (Post-v1)
- [ ] P17-T1 [M] Spike: render a lit glTF model offscreen with wgpu and with a CPU fallback; compare speed and quality; log go or no-go.
- [ ] P17-T2 [L] sesmotion-3d crate: scene3d item with glTF import, camera, lights, shadows and simple PBR materials.
- [ ] P17-T3 [M] The 3D scene renders into a layer composited with the 2D scene, so text and shapes sit above or behind it.
- [ ] P17-T4 [M] Extruded 3D text and primitive shapes.
- [ ] P17-T5 [M] Turntable and orbit camera presets.

### Phase 18: Tracking and match moving (optional, experimental) (Post-v1)
- [ ] P18-T1 [M] Spike: point and planar tracking on sample clips with an optional OpenCV feature; log go or no-go.
- [ ] P18-T2 [L] Tracker: produce a track (position, scale, rotation per frame) from a region of a video clip.
- [ ] P18-T3 [M] Attach any item to a track; stabilization.
