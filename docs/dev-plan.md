<!-- SOURCE: SesMotion Architecture and Dev Plan.md | EXTRACTED: Phased Dev Plan, Post-v1 Roadmap, and Scope Freeze / Won't Build (Sections 2, 5, 8, 12) | DO NOT EDIT MANUALLY — edit source and re-run init -->

# SesMotion — Development Plan

## 8. Phased dev plan

Complexity tags: S is under half a day, M is about a day, L is several days of agent work.

### Phase 0: Foundations

- P0-T1 [S] Cargo workspace with all crates empty, pinned toolchain, rustfmt and clippy configuration.
- P0-T2 [S] CI on Linux, macOS and Windows: fmt, clippy, test.
- P0-T3 [S] Create AGENTS.md, NAMING.md, DECISIONS.md (seeded with D-001 to D-011) and PROGRESS.md from this document.
- P0-T4 [M] Scene schema v1 as Rust types with serde and generated JSON Schema; round-trip test.

Definition of Done: workspace builds on three OSes, CI is green, schema snapshot is committed, the five docs exist.

### Phase 1: Scene core and commands

- P1-T1 [M] Item arena tree with parent and child links, z-order, unique id enforcement.
- P1-T2 [M] Property model per item type: typed props, defaults, parsing of units, colors and anchors, built on an item type registry. The schema reserves z, pivot, camera, audio tracks and markers.
- P1-T3 [M] Commands add, set, remove, move, group.
- P1-T4 [L] Transactions: atomic batches with rollback, snapshots, undo and redo, diff.
- P1-T5 [S] Structured errors with code, path, message and hint.
- P1-T6 [S] JSON load and save with a version field and a migration stub.

Definition of Done: every command has success and failure tests; proptest random command sequences never panic and always leave a valid scene; rollback is proven by a test; the schema file is unchanged or the change is logged.

### Phase 2: Static rendering (includes go or no-go spike)

- P2-T1 [M] Layout: resolve units and anchors into pixel rectangles.
- P2-T2 [M] Display list and the Renderer trait.
- P2-T3 [M] tiny-skia renderer for rect, rounded rect, ellipse, line, fill, stroke, linear gradient, opacity, rotation, scale.
- P2-T4 [L] Text: bundled default fonts, shaping with cosmic-text, wrapping, alignment, weight, letter spacing, highlight, auto-fit.
- P2-T5 [M] Images and SVG through resvg.
- P2-T6 [M] Shadow, blur and glow using offscreen layers and a separable Gaussian blur.
- P2-T7 [S] Single frame PNG export.
- P2-T8 [M] Spike report: render three reference frames natively and compare text quality and blur speed against an HTML render. Record go or no-go for D-002 in DECISIONS.md.

Definition of Done: golden image tests for each primitive; two renders of the same scene are byte-identical; a 1080x1920 frame with 20 items renders under 50 ms; the spike decision is logged.

### Phase 3: Time and animation

- P3-T1 [S] Time model: seconds in files, integer frames in the engine.
- P3-T2 [M] Keyframe tracks and interpolation for numbers, colors and units.
- P3-T3 [S] Easing library and springs.
- P3-T4 [M] The pure evaluate(scene, frame, subframe) function.
- P3-T5 [M] Ten presets: fade_in, fade_out, slide_up, slide_down, slide_left, slide_right, scale_pop, wipe, draw_on, bounce.
- P3-T6 [M] Text reveals: per_word, per_letter, typewriter, count_up.
- P3-T7 [M] Stagger and relative timing (after_previous, with_previous).
- P3-T8 [M] Scenes and the transitions cut, fade and slide.

Definition of Done: property tests for easing and interpolation; golden frames at start, middle and end for every preset; evaluate is proven pure; an animation outside its scene returns a defined error.

### Phase 4: Export pipeline

- P4-T1 [M] Parallel frame loop with ordered delivery to the encoder.
- P4-T2 [M] FFmpeg pipe encoder for H.264 and the sesmotion doctor check.
- P4-T3 [S] PNG sequence and GIF export.
- P4-T4 [M] Scene-level frame cache keyed by content hash.
- P4-T5 [S] Draft and final quality presets, platform presets.

Definition of Done: a 30 second 1080x1920 reel exports within target; two exports produce identical frame hashes; editing one scene re-renders only that scene (tested); progress is reported.

### Phase 5: Agent interface

- P5-T1 [M] Session facade in sesmotion-engine as the single API for all front ends.
- P5-T2 [M] CLI subcommands: new, apply, get, validate, preview, export, spec, doctor.
- P5-T3 [L] MCP stdio server with the seven tools and minimal schemas.
- P5-T4 [M] spec output: schema, command grammar, presets, easings, theme tokens, examples.
- P5-T5 [M] preview with several frame times, contact sheet and a text description of the scene.
- P5-T6 [S] Token budget test: tool definitions stay under 1,200 tokens.
- P5-T7 [M] AGENTS.md, SKILL.md and llms.txt for the product itself, so other agents can use it.

Definition of Done: an MCP client completes a three scene reel from a written brief using only tool calls and no code; the token budget test passes; every error carries a code and a hint.

### Phase 6: Validation

- P6-T1 [M] Rule engine with severities and per-platform configuration.
- P6-T2 [M] Rules: off canvas and safe zone, overlap, contrast, minimum size, overflow.
- P6-T3 [S] Rules: timing outside scene, timeline gaps, missing assets.
- P6-T4 [S] Fix hints for every rule.

Definition of Done: each rule has passing and failing fixtures; validate runs under 20 ms on a 20 item scene; an agent can repair a deliberately broken scene using only the validate output.

### Phase 7: Style system and components

- P7-T1 [M] Theme tokens for palette, fonts, sizes, default easing and durations.
- P7-T2 [S] Theme switching.
- P7-T3 [M] Components title_card, lower_third, stat_card and callout as parameterized item groups.
- P7-T4 [S] Bundled font set with licence check.
- P7-T5 [S] Sample brand kit.

Definition of Done: the same scene renders in two themes with no layout break in 16:9 and 9:16; all components appear in the spec output.

### Phase 8: Effects polish

- P8-T1 [M] Masks and clipping.
- P8-T2 [S] Blend modes: multiply, screen, overlay.
- P8-T3 [M] Simple motion paths (line and bezier) and loops.
- P8-T4 [S] Tune glow and shadow quality against performance targets.

Definition of Done: golden tests for each effect; performance targets from section 2 still met.

### Phase 9: Extension system

- P9-T1 [M] Macros: define, store and run a named parameterized command batch; rebuild the four components as macros.
- P9-T2 [L] sesmotion-script crate: embedded QuickJS, sandbox with instruction, memory and time limits, no clock, files or network, seeded random.
- P9-T3 [M] Script API: read-only scene access, math helpers, command builders that mirror the command grammar. A script returns a command list and cannot edit the scene.
- P9-T4 [M] Tool manifest and registry, stored per project and in a personal library, with the tool version recorded in the project.
- P9-T5 [L] The extend MCP tool and CLI subcommand with define, test, list and remove. test runs the example on a scratch scene and runs validate; a tool registers only if both pass.
- P9-T6 [S] List registered tools in the spec output as one line each; raise the token budget test to 1,500 tokens for all eight tools.
- P9-T7 [M] Five example tools kept as tests and documentation: particles, radial layout, data-driven bar chart, grid, staggered text wall.
- P9-T8 [S] Extend AGENTS.md and SKILL.md for the product: when to use a macro, when to script.

Definition of Done: a script that loops forever or allocates without limit is stopped with a structured error and leaves the scene unchanged; the same tool and arguments always give the same commands; a broken tool fails test and is not registered; an agent completes a brief that needs a custom tool using only extend and apply; all eight tool definitions stay under 1,500 tokens.

### Phase 10: Evaluation and hardening

- P10-T1 [L] Agent evaluation suite of ten reel briefs, two of which need a custom tool, with the metrics from section 4.10.
- P10-T2 [M] Benchmarks for frame time, startup, export time and binary size.
- P10-T3 [S] Fuzz the JSON loader.
- P10-T4 [M] Example gallery and documentation.
- P10-T5 [M] Release builds for three operating systems and a v0.1 tag.

Definition of Done: at least 8 of 10 briefs finish without human help; all section 2 targets are met; v0.1 is tagged.

---

## 12. Capability coverage and post-v1 roadmap

v1 covers 2D motion graphics, logo animation, broadcast graphics, loops and simple UI motion. Every other capability below is reachable through the hooks in section 4.12 and is built in the phase order that follows, each phase under the same working rules as section 7. The engine never generates audio or video content itself: the agent supplies voiceover, music and clips.

| Capability | How it is covered | Phase |
| --- | --- | --- |
| 2D motion graphics | v1 core | 1 to 10 |
| Logo animations and idents | SVG import, draw-on, motion paths | 2, 3, 8 |
| Broadcast and title graphics | Components now; data-driven scoreboards later | 7, 12 |
| Loops and GIFs | Loop mode, GIF export, seamless-loop check | 4, 8, 16 |
| UI and micro-interactions | Easing, springs, macros; UI motion kit | 3, 16 |
| Kinetic typography | Text reveals now; audio and beat sync later | 3, 11 |
| Explainer videos | Scenes, text, audio, cut-out characters | 11, 15 |
| Infographics and data in motion | Charts, data bindings, maps | 12 |
| 2.5D parallax | Depth and camera | 13 |
| 3D motion graphics and CGI | Optional 3D module | 17 |
| Stop-motion and cut-out | Image sequences, bones, frame holds | 15 |
| Keyframes | Keyframe tracks | 3 |
| Easing and graph editor | Named curves, cubic_bezier and springs; the agent picks curves by name, so no visual graph editor | 3 |
| Anticipation, overshoot, follow-through | in_back, out_back, follow property | 3, 14 |
| Masking and matting | Masks first, mattes later | 8, 16 |
| Rigging | Pivots, bones, two-bone IK | 15 |
| Motion blur | Sub-frame sampling | 14 |
| Match moving and tracking | Optional tracker module | 18 |
| Rendering and cache | Deterministic render, content-hash cache | 4 |

### Phase 11: Audio and kinetic typography

- P11-T1 [M] Audio tracks in the project model: clips with start, offset, volume and fades; mixdown and mux through FFmpeg.
- P11-T2 [M] Beat markers computed from a music file, plus manual markers; items can start at a marker.
- P11-T3 [L] Word timing: import word timestamps from an SRT or JSON file and drive caption items from them.
- P11-T4 [M] Kinetic text presets driven by markers: pop on beat, word-by-word highlight, scale on stress.
- P11-T5 [S] Ducking: lower the music under a voiceover.

Definition of Done: a 20 second reel with music and captions renders with every word within one frame of its timestamp; beat markers are identical for the same file.

### Phase 12: Charts, data and maps

- P12-T1 [M] Data sources: CSV and JSON files bound to items, content-hashed so caching stays correct.
- P12-T2 [L] Chart item types through the registry: bar, line, pie, donut, counter, progress ring.
- P12-T3 [M] Chart animation presets: grow, draw-on, count-up, stagger by category.
- P12-T4 [L] Maps: GeoJSON or SVG region maps with highlight, zoom and labels; no map tiles.
- P12-T5 [M] Data-driven components: scoreboard, ranking race, timeline.

Definition of Done: a chart reel built from a CSV file renders deterministically; validate flags unreadable labels and overlapping bars; changing one data value re-renders only the affected scene.

### Phase 13: Depth, camera and parallax (2.5D)

- P13-T1 [M] Activate the reserved z field and the per-scene camera: pan, zoom, rotate.
- P13-T2 [M] Perspective-style scaling and parallax shift by depth.
- P13-T3 [S] Camera presets: slow push, drift, shake, whip pan.
- P13-T4 [M] Depth of field: blur by distance from a focus depth.
- P13-T5 [S] Validation: items outside the camera view and depth order conflicts.

Definition of Done: a five layer parallax scene moves with correct relative speeds; golden frames for every camera preset; scenes without a camera render exactly as before.

### Phase 14: Motion blur and animation principles

- P14-T1 [M] Sub-frame sampling for motion blur with shutter angle and sample count, averaged in linear color.
- P14-T2 [S] Anticipation and overshoot presets built on in_back and out_back.
- P14-T3 [M] Follow-through and overlap: a follow property that delays secondary parts and lets them settle.
- P14-T4 [S] Squash and stretch preset.

Definition of Done: a fast slide shows a smooth streak with blur on and none with blur off; blur is off by default; export time with four samples stays under five times the unblurred time.

### Phase 15: Rigging, cut-out and stop-motion

- P15-T1 [M] Pivot points: rotate and scale around the pivot.
- P15-T2 [L] Bones: a skeleton item with a joint hierarchy, items bound to bones, pose keyframes.
- P15-T3 [M] Two-bone inverse kinematics for limbs.
- P15-T4 [M] Image sequence and sprite sheet items, frame holds (animate on twos) and a boil effect for a stop-motion look.
- P15-T5 [M] Cut-out character template with swappable mouth shapes driven by word timing.

Definition of Done: a cut-out character walks and speaks along a voiceover with lip shapes matching word timing; IK limbs never leave their length limits.

### Phase 16: Video clips, mattes and UI motion

- P16-T1 [L] Video item: frame-by-frame decode through FFmpeg, trim, speed, mute.
- P16-T2 [M] Alpha and luma mattes: an item can act as the matte of another.
- P16-T3 [M] UI motion kit as macros: button press, toggle, loading spinner, screen transition, list stagger.
- P16-T4 [S] Seamless loop check: a validation rule that the first and last frames match within a tolerance; loop export for GIF and WebM.

Definition of Done: a clip with a text matte renders correctly; the UI kit works in 16:9 and 9:16; a looping scene passes the seamless check.

### Phase 17: 3D module (optional, spike-gated)

- P17-T1 [M] Spike: render a lit glTF model offscreen with wgpu and with a CPU fallback; compare speed and quality; log go or no-go.
- P17-T2 [L] sesmotion-3d crate: scene3d item with glTF import, camera, lights, shadows and simple PBR materials.
- P17-T3 [M] The 3D scene renders into a layer composited with the 2D scene, so text and shapes sit above or behind it.
- P17-T4 [M] Extruded 3D text and primitive shapes.
- P17-T5 [M] Turntable and orbit camera presets.
- P17-T6 [M] Optional wgpu/SIMD 2D offscreen blur and glow acceleration to reduce CPU cost on 1080p+ effects.

Definition of Done: a product showcase scene renders deterministically on the reference machine; the GPU or software renderer requirement is documented for 3D scenes only; a build without the feature does not link sesmotion-3d.

### Phase 18: Tracking and match moving (optional, experimental)

- P18-T1 [M] Spike: point and planar tracking on sample clips with an optional OpenCV feature; log go or no-go.
- P18-T2 [L] Tracker: produce a track (position, scale, rotation per frame) from a region of a video clip.
- P18-T3 [M] Attach any item to a track; stabilization.

Definition of Done: a text label stays locked to a moving object across a sample clip within three pixels; the tracker output is stored as data, so renders stay deterministic.

---

## Won't Build

Non-goals for v1 (Section 2):
- a human editing GUI
- general video editing (multi-track clips)
- audio (in v1; post-v1 Phase 11)
- 3D (in v1; post-v1 Phase 17)
- cloud hosting

Out until after v1 (Section 5):
- audio
- video clips
- charts
- camera
- Lottie
- particles
- morphing
- any GUI
- HTML backend
- cloud service
- custom pixel effects
- scripted item types

Any change to this list needs a decision log entry.
