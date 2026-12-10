# SesMotion: Architecture and Dev Plan

Product name: SesMotion. Version 0.1 draft. An agent-first motion graphics engine in Rust: the agent describes scenes through a small set of tool calls and never writes animation code.

## 1. Product in one paragraph

SesMotion is a headless motion design engine. An AI agent creates a canvas, adds items (text, shapes, images) in a hierarchy, animates them with presets and keyframes, validates the result, previews frames, and exports a video. The scene lives in a compact JSON file. All edits go through a command API that is transactional, so a bad edit rolls back. The same engine is reachable through a CLI and an MCP server. When the built-in commands fall short, the agent can define its own tools (section 4.11). There is no GUI.

## 2. Goals, non-goals and targets

Goals:

- The agent never writes code to make a reel. Every capability is a tool call with a small schema; scripting is the fallback when no command fits.
- Light and fast: single binary, no browser, no GPU required.
- Deterministic: the same scene always renders the same frames.
- Self-checking: the engine tells the agent what is wrong and how to fix it.

Non-goals for v1: a human editing GUI, general video editing (multi-track clips), audio, 3D, cloud hosting.

Targets (to be measured in Phase 10):

- Binary under 15 MB including fonts logic (default fonts shipped separately)
- Cold start under 100 ms
- One 1080x1920 frame with 20 items under 50 ms
- A 30 second, 30 fps reel exported in under 30 s on a mid-range laptop
- MCP tool definitions under 1,500 tokens in total, including the extend tool

## 3. Key decisions (seed for DECISIONS.md)

- D-001: Rust for the whole engine. Reason: small binary, speed, safe parallelism.
- D-002: Native Rust rasterizer (tiny-skia for shapes, resvg for SVG, cosmic-text for text) is the primary renderer, not headless Chromium with HTML. Reason: Chromium adds 100+ MB, slow startup and less determinism. Cost: we must build blur, glow and shadow ourselves, and text layout is less rich than CSS. A Renderer trait keeps an HTML backend possible. A spike in Phase 2 must confirm text quality and blur speed. If it fails, switch the primary backend and log the change.
- D-003: Video encoding by piping raw RGBA frames to the FFmpeg binary. Reason: simplest, fully featured. Cost: FFmpeg must be installed; an optional embedded encoder comes later.
- D-004: The scene is a JSON document, and all edits are commands applied transactionally.
- D-005: Positions and sizes use percentages and anchors by default, so one scene works in 16:9 and 9:16.
- D-006: Time is stored in seconds in files and converted to integer frames inside the engine, to avoid float drift.
- D-007: Few tools with rich arguments (8 MCP tools), not dozens of small tools, to save agent context.
- D-008: Scripted extension tools run in an embedded QuickJS sandbox. A script never edits the scene; it returns a list of commands that go through the normal transaction and validation path. Reason: LLMs write JavaScript reliably, and rollback and determinism stay intact. Lua is the fallback if size or speed becomes a problem.
- D-009: The v1 schema reserves fields for later capabilities (z depth, pivot, camera, audio tracks, markers), and every item type goes through an item type registry. Reason: adding charts, video, sprites and 3D later must not break saved projects.
- D-010: evaluate takes a frame plus a sub-frame fraction, so motion blur can sample inside a frame. The fraction defaults to 0, so whole-frame behaviour is unchanged.
- D-011: 3D and tracking are optional modules in their own crates (sesmotion-3d, sesmotion-track), each gated by a spike. A 2D-only build never links them and keeps the size and no-GPU targets.

## 4. System architecture

### 4.1 Pipeline

Scene JSON → commands applied by the engine → evaluate scene at frame N → resolve units and layout → display list → rasterize to RGBA → encoder → MP4 (or PNG, GIF).

Every stage is a pure function of its input except the rasterizer and encoder, which are isolated behind traits.

### 4.2 Workspace crates

- sesmotion-core: ids, units, colors, time, item types, property model, scene tree (arena), serde schema, JSON Schema export.
- sesmotion-anim: keyframes, easing, springs, presets, stagger, and the pure function evaluate(scene, frame, subframe) that returns resolved properties.
- sesmotion-layout: unit and anchor resolution, auto-layout (row, column, grid), text measurement.
- sesmotion-render: display list, Renderer trait, the tiny-skia renderer, layer effects (shadow, blur, glow, masks).
- sesmotion-encode: frame sink trait, FFmpeg pipe encoder, PNG sequence, GIF.
- sesmotion-validate: rule engine and rules.
- sesmotion-script: embedded QuickJS host, sandbox limits, script API, tool manifests and the tool registry (section 4.11).
- sesmotion-engine: the Session facade, commands, transactions, undo, snapshots, diff, preview and contact sheet, frame cache.
- sesmotion-cli: the sesmotion binary.
- sesmotion-mcp: stdio MCP server.

Dependency direction: core ← anim, layout ← render ← encode. sesmotion-script depends only on sesmotion-core. sesmotion-engine depends on all of them. sesmotion-cli and sesmotion-mcp depend only on sesmotion-engine and contain no logic of their own.

### 4.3 Scene data model

A project has a canvas (ratio, resolution, fps, background), a theme, and an ordered list of scenes. Each scene has a duration, an optional transition into the next scene, and a tree of items. Each item has a unique id, a type, a props map, and a list of animations. Internally items live in an arena addressed by index, while the agent only ever sees the string ids.

Example:

```json
{
  "version": 1,
  "canvas": { "ratio": "9:16", "width": 1080, "height": 1920, "fps": 30 },
  "theme": "default_dark",
  "scenes": [{
    "id": "intro", "duration": 3.0,
    "items": [{
      "id": "title", "type": "text",
      "props": { "text": "Why agents need tools", "x": "50%", "y": "40%", "anchor": "center", "size": 72, "weight": 700 },
      "anims": [{ "preset": "slide_up", "at": 0.2, "dur": 0.6, "ease": "out_cubic" }]
    }]
  }]
}
```

Item types in v1: text, rect, ellipse, line, image, svg, group. A group is an item with children; children inherit position, scale, rotation, opacity and timing from the parent.

### 4.4 Command and transaction model

Every change is a command: add, set, remove, move, group, animate, scene\_add, theme\_set, tool (runs a registered custom tool). The agent sends a batch of commands in one apply call.

- The batch is atomic: if any command fails, nothing changes.
- Each applied batch creates a snapshot, so undo and redo are cheap. Scenes are small, so snapshots can be full clones at first.
- diff(snapshot\_a, snapshot\_b) returns a readable list of changes.
- Errors are structured: a code (for example E\_OFF\_CANVAS), the path to the item or property, a message, and a hint on how to fix it.

### 4.5 Time and animation

- The file stores seconds; the engine converts to integer frames.
- Animations are either presets (fade\_in, slide\_up, scale\_pop, wipe, draw\_on, bounce and so on) or explicit keyframe tracks on a property.
- Easing: linear, in/out/in\_out variants of quad, cubic and expo, out\_back, in\_back, custom cubic\_bezier(x1, y1, x2, y2), and spring.
- Timing can be absolute (at: 1.5) or relative (after\_previous, with\_previous). Stagger applies an offset across siblings.
- evaluate(scene, frame, subframe) is pure: same input, same output. The sub-frame fraction defaults to 0 and is used for motion blur. This is what makes caching and testing possible.

### 4.6 Layout and units

- A number means pixels on the canvas; a string like "50%" is relative to the parent box.
- Anchors: top\_left, top, top\_right, left, center, right, bottom\_left, bottom, bottom\_right.
- Text can auto-fit to a box with min and max size.
- Platform safe zones are defined per ratio and used by validation.

### 4.7 Rendering and export

- Evaluate the frame, resolve layout, produce a flat display list of draw operations, rasterize.
- Effects that need a layer (shadow, blur, glow, masks, blend modes) render the item to an offscreen pixmap first. Blur is a separable Gaussian we implement ourselves.
- Frames render in parallel (rayon) and are delivered to the encoder in order.
- The frame cache is keyed by a content hash of each scene's resolved state. Changing one scene re-renders only that scene.
- Encoding pipes raw RGBA to FFmpeg (H.264, yuv420p). The sesmotion doctor command checks that FFmpeg is present.

### 4.8 Agent interface

Eight MCP tools, mirrored one to one as CLI subcommands:

- spec: prints the schema, command grammar, presets, easings, theme tokens and short examples.
- apply: runs a batch of commands atomically and returns a compact scene summary or structured errors.
- get: returns the scene summary or one item.
- validate: runs the rules and returns issues with fix hints.
- preview: renders chosen frame times to PNG, optionally as a contact sheet, plus a text description of the scene at that time.
- export: renders the video.
- history: undo, redo, list snapshots, diff.
- extend: defines, tests, lists and removes custom tools (section 4.11). The first seven tools ship in Phase 5; extend is added in Phase 9.

Design rules: responses are short, ids are human-readable, every error says what to do next, and nothing requires the agent to guess a default.

### 4.9 Validation rules (v1)

- Item outside the canvas or the platform safe zone
- Overlapping text
- Low contrast between text and what is behind it
- Text below the minimum readable size for the ratio
- Text overflowing its box
- Animation starting or ending outside the scene duration
- Gaps in the timeline
- Missing font or asset

Each issue has a severity (error, warn, info), the item path, and a suggested fix.

### 4.10 Determinism, performance and testing

- Determinism: ordered maps only, no wall-clock or random input, pinned dependency versions, bundled fonts.
- Unit tests for every command, including failure paths.
- Property tests (proptest): easing functions hit 0 and 1 at the ends; random command sequences never panic and always leave a valid scene.
- Golden image tests for every primitive and every preset, compared with a small tolerance.
- Determinism test: render twice, compare frame hashes.
- Fuzzing of the JSON loader.
- Benchmarks (criterion) for frame time, startup and export time.
- Agent evaluation suite: ten reel briefs an agent must complete using only tool calls. Measured by success, number of tool calls, tokens used and remaining validation errors.

Candidate dependencies: serde, serde\_json, schemars, indexmap, thiserror, clap, tiny-skia, resvg, cosmic-text, image, rayon, criterion, proptest, insta, and rquickjs for the extension system. Anything else needs a decision log entry.

### 4.11 Extension system

When no built-in command achieves the outcome, the agent extends the engine itself. It climbs three levels and stops at the lowest one that works.

1. Built-in commands (section 4.4).
2. Macros: a saved, parameterized batch of commands with a name, a description and a parameter schema. No code. The v1 components (title\_card and so on) are macros.
3. Scripted tools: JavaScript for logic that commands cannot express, such as placing 40 particles, a custom layout algorithm, or building a chart from data.

How a scripted tool works:

- A tool is a manifest plus a script. The manifest has a name, a one-line description, a parameter schema (JSON Schema), an example call and a version.
- The script receives its arguments and a read-only snapshot of the scene, and returns a list of commands. It never edits the scene directly, so its output goes through the same transaction, validation and rollback as any other batch.
- The sandbox is an embedded QuickJS: no clock, no files, no network, randomness only from a seeded function, and hard limits on instructions, memory and run time. The same tool with the same arguments always returns the same commands.
- The script API has read functions (get an item, find items by type or name), math helpers, and one builder per command that mirrors the command grammar.
- A registered tool is called with the tool command: its name plus an arguments object.

Lifecycle, through the extend tool:

- define: submit the manifest and script.
- test: run the example call on a scratch scene, apply the returned commands, and run validate. A tool is registered only if both succeed.
- list and remove.
- Registered tools appear in the spec output as one line each (name, description, parameters), so the token budget holds.

Storage and trust: tools live in the project or in a personal library. A project records the version of every tool it uses, so renders stay reproducible. Tools written by other people are not loaded in v1.

Limits in v1: scripts generate scene content only. Custom pixel effects and new item types wait until after v1.

### 4.12 Design hooks for later capabilities

These hooks cost little now and prevent a schema break later. In v1 they hold defaults and do nothing. Section 12 lists the capabilities that use them.

- Item type registry: every item type implements one trait (properties, layout, draw). Charts, video, sprites, bones and 3D scenes are added as new types without touching the core.
- Transform: x and y, a reserved z (depth, default 0), a pivot separate from the anchor, rotation and scale.
- Camera: each scene has an optional camera, identity by default. Pan, zoom, rotation and perspective come later.
- Sub-frame time: evaluate takes a frame and a fraction, so motion blur is the average of several samples inside one frame.
- Timeline tracks: the project has reserved lists for audio clips and named markers (beats, cue points). An item's start time can reference a marker.
- Layers and mattes: rendering goes through layers composited with blend modes, so 3D layers and track mattes plug in later.
- Content-hashed assets and data: images, fonts, audio, video and data files are addressed by hash, so caches and renders stay reproducible.
- Optional modules: sesmotion-3d and sesmotion-track are separate crates behind cargo features.

## 5. Scope freeze for v1

In:

- Ratios 16:9, 9:16, 1:1, 4:5; fps and resolution settings
- Items: text, rect, ellipse, line, image, svg, group
- Properties: position, size, anchor, rotation, scale, opacity, fill, linear gradient, stroke, corner radius, shadow, blur, glow
- Keyframes, easing, ten presets, text reveals (per word, per letter, typewriter, count up), stagger, relative timing
- Scenes with cut, fade and slide transitions
- Themes and four components: title\_card, lower\_third, stat\_card, callout
- validate, preview, contact sheet, undo, diff
- Export to MP4, PNG sequence, GIF; CLI and MCP
- Extension system: macros and sandboxed scripted tools (QuickJS) through the extend tool

Out until after v1: audio, video clips, charts, camera, Lottie, particles, morphing, any GUI, HTML backend, cloud service, custom pixel effects, scripted item types.

Any change to this list needs a decision log entry.

## 6. Naming contracts (seed for NAMING.md)

- Crates are named sesmotion-\*. Item types, property names, command names and preset names are lowercase snake\_case.
- Item ids are snake\_case and unique within a project.
- Time fields are in seconds: at (start offset), dur (duration), duration (scene length).
- Colors are #RRGGBB or #RRGGBBAA, or a theme token such as $accent.
- Error codes are E\_ followed by SCREAMING\_SNAKE (E\_OFF\_CANVAS, E\_UNKNOWN\_ITEM, E\_TIME\_OUT\_OF\_SCENE); warnings use W\_.
- Commands: add, set, remove, move, group, animate, scene\_add, theme\_set, tool.
- Custom tool names are snake\_case and may not reuse a built-in command, preset or component name. Manifest fields are name, description, params, example, version.
- Once frozen, a name changes only through a decision log entry that lists every place affected.

## 7. Source-of-truth files and working rules for the coding agent

The repo root holds these files, and the agent treats them as the only source of truth:

- ARCHITECTURE.md (sections 1 to 6 of this document)
- DEV\_PLAN.md (section 8)
- NAMING.md, DECISIONS.md, PROGRESS.md
- AGENTS.md (the rules below)

Rules for the coding agent:

1. At the start of every session, read AGENTS.md, NAMING.md, the current phase in DEV\_PLAN.md and PROGRESS.md.
2. Work on one phase at a time and one task at a time. Never start work from a later phase.
3. No new dependency, public name, schema field or tool without a DECISIONS.md entry.
4. A task is done only when cargo fmt, cargo clippy with warnings denied, and cargo test all pass, and the tests named in the task exist.
5. No unwrap or panic in library code. No unsafe without a decision log entry.
6. If a task is ambiguous or conflicts with the architecture, stop and log a question in DECISIONS.md instead of guessing.
7. After each task: update PROGRESS.md and commit with the message P\<phase>-T\<number>: summary.
8. A phase is finished only when every item in its Definition of Done is ticked and a human has reviewed it.

Session start prompt: Read AGENTS.md, NAMING.md, DEV\_PLAN.md and PROGRESS.md. Continue with the next unfinished task of the current phase. Do only that task, then update PROGRESS.md.

## 8. Phased dev plan

Complexity tags: S is under half a day, M is about a day, L is several days of agent work.

### Phase 0: Foundations

- P0-T1 \[S\] Cargo workspace with all crates empty, pinned toolchain, rustfmt and clippy configuration.
- P0-T2 \[S\] CI on Linux, macOS and Windows: fmt, clippy, test.
- P0-T3 \[S\] Create AGENTS.md, NAMING.md, DECISIONS.md (seeded with D-001 to D-011) and PROGRESS.md from this document.
- P0-T4 \[M\] Scene schema v1 as Rust types with serde and generated JSON Schema; round-trip test.

Definition of Done: workspace builds on three OSes, CI is green, schema snapshot is committed, the five docs exist.

### Phase 1: Scene core and commands

- P1-T1 \[M\] Item arena tree with parent and child links, z-order, unique id enforcement.
- P1-T2 \[M\] Property model per item type: typed props, defaults, parsing of units, colors and anchors, built on an item type registry. The schema reserves z, pivot, camera, audio tracks and markers.
- P1-T3 \[M\] Commands add, set, remove, move, group.
- P1-T4 \[L\] Transactions: atomic batches with rollback, snapshots, undo and redo, diff.
- P1-T5 \[S\] Structured errors with code, path, message and hint.
- P1-T6 \[S\] JSON load and save with a version field and a migration stub.

Definition of Done: every command has success and failure tests; proptest random command sequences never panic and always leave a valid scene; rollback is proven by a test; the schema file is unchanged or the change is logged.

### Phase 2: Static rendering (includes go or no-go spike)

- P2-T1 \[M\] Layout: resolve units and anchors into pixel rectangles.
- P2-T2 \[M\] Display list and the Renderer trait.
- P2-T3 \[M\] tiny-skia renderer for rect, rounded rect, ellipse, line, fill, stroke, linear gradient, opacity, rotation, scale.
- P2-T4 \[L\] Text: bundled default fonts, shaping with cosmic-text, wrapping, alignment, weight, letter spacing, highlight, auto-fit.
- P2-T5 \[M\] Images and SVG through resvg.
- P2-T6 \[M\] Shadow, blur and glow using offscreen layers and a separable Gaussian blur.
- P2-T7 \[S\] Single frame PNG export.
- P2-T8 \[M\] Spike report: render three reference frames natively and compare text quality and blur speed against an HTML render. Record go or no-go for D-002 in DECISIONS.md.

Definition of Done: golden image tests for each primitive; two renders of the same scene are byte-identical; a 1080x1920 frame with 20 items renders under 50 ms; the spike decision is logged.

### Phase 3: Time and animation

- P3-T1 \[S\] Time model: seconds in files, integer frames in the engine.
- P3-T2 \[M\] Keyframe tracks and interpolation for numbers, colors and units.
- P3-T3 \[S\] Easing library and springs.
- P3-T4 \[M\] The pure evaluate(scene, frame, subframe) function.
- P3-T5 \[M\] Ten presets: fade\_in, fade\_out, slide\_up, slide\_down, slide\_left, slide\_right, scale\_pop, wipe, draw\_on, bounce.
- P3-T6 \[M\] Text reveals: per\_word, per\_letter, typewriter, count\_up.
- P3-T7 \[M\] Stagger and relative timing (after\_previous, with\_previous).
- P3-T8 \[M\] Scenes and the transitions cut, fade and slide.

Definition of Done: property tests for easing and interpolation; golden frames at start, middle and end for every preset; evaluate is proven pure; an animation outside its scene returns a defined error.

### Phase 4: Export pipeline

- P4-T1 \[M\] Parallel frame loop with ordered delivery to the encoder.
- P4-T2 \[M\] FFmpeg pipe encoder for H.264 and the sesmotion doctor check.
- P4-T3 \[S\] PNG sequence and GIF export.
- P4-T4 \[M\] Scene-level frame cache keyed by content hash.
- P4-T5 \[S\] Draft and final quality presets, platform presets.

Definition of Done: a 30 second 1080x1920 reel exports within target; two exports produce identical frame hashes; editing one scene re-renders only that scene (tested); progress is reported.

### Phase 5: Agent interface

- P5-T1 \[M\] Session facade in sesmotion-engine as the single API for all front ends.
- P5-T2 \[M\] CLI subcommands: new, apply, get, validate, preview, export, spec, doctor.
- P5-T3 \[L\] MCP stdio server with the seven tools and minimal schemas.
- P5-T4 \[M\] spec output: schema, command grammar, presets, easings, theme tokens, examples.
- P5-T5 \[M\] preview with several frame times, contact sheet and a text description of the scene.
- P5-T6 \[S\] Token budget test: tool definitions stay under 1,200 tokens.
- P5-T7 \[M\] AGENTS.md, SKILL.md and llms.txt for the product itself, so other agents can use it.

Definition of Done: an MCP client completes a three scene reel from a written brief using only tool calls and no code; the token budget test passes; every error carries a code and a hint.

### Phase 6: Validation

- P6-T1 \[M\] Rule engine with severities and per-platform configuration.
- P6-T2 \[M\] Rules: off canvas and safe zone, overlap, contrast, minimum size, overflow.
- P6-T3 \[S\] Rules: timing outside scene, timeline gaps, missing assets.
- P6-T4 \[S\] Fix hints for every rule.

Definition of Done: each rule has passing and failing fixtures; validate runs under 20 ms on a 20 item scene; an agent can repair a deliberately broken scene using only the validate output.

### Phase 7: Style system and components

- P7-T1 \[M\] Theme tokens for palette, fonts, sizes, default easing and durations.
- P7-T2 \[S\] Theme switching.
- P7-T3 \[M\] Components title\_card, lower\_third, stat\_card and callout as parameterized item groups.
- P7-T4 \[S\] Bundled font set with licence check.
- P7-T5 \[S\] Sample brand kit.

Definition of Done: the same scene renders in two themes with no layout break in 16:9 and 9:16; all components appear in the spec output.

### Phase 8: Effects polish

- P8-T1 \[M\] Masks and clipping.
- P8-T2 \[S\] Blend modes: multiply, screen, overlay.
- P8-T3 \[M\] Simple motion paths (line and bezier) and loops.
- P8-T4 \[S\] Tune glow and shadow quality against performance targets.

Definition of Done: golden tests for each effect; performance targets from section 2 still met.

### Phase 9: Extension system

- P9-T1 \[M\] Macros: define, store and run a named parameterized command batch; rebuild the four components as macros.
- P9-T2 \[L\] sesmotion-script crate: embedded QuickJS, sandbox with instruction, memory and time limits, no clock, files or network, seeded random.
- P9-T3 \[M\] Script API: read-only scene access, math helpers, command builders that mirror the command grammar. A script returns a command list and cannot edit the scene.
- P9-T4 \[M\] Tool manifest and registry, stored per project and in a personal library, with the tool version recorded in the project.
- P9-T5 \[L\] The extend MCP tool and CLI subcommand with define, test, list and remove. test runs the example on a scratch scene and runs validate; a tool registers only if both pass.
- P9-T6 \[S\] List registered tools in the spec output as one line each; raise the token budget test to 1,500 tokens for all eight tools.
- P9-T7 \[M\] Five example tools kept as tests and documentation: particles, radial layout, data-driven bar chart, grid, staggered text wall.
- P9-T8 \[S\] Extend AGENTS.md and SKILL.md for the product: when to use a macro, when to script.

Definition of Done: a script that loops forever or allocates without limit is stopped with a structured error and leaves the scene unchanged; the same tool and arguments always give the same commands; a broken tool fails test and is not registered; an agent completes a brief that needs a custom tool using only extend and apply; all eight tool definitions stay under 1,500 tokens.

### Phase 10: Evaluation and hardening

- P10-T1 \[L\] Agent evaluation suite of ten reel briefs, two of which need a custom tool, with the metrics from section 4.10.
- P10-T2 \[M\] Benchmarks for frame time, startup, export time and binary size.
- P10-T3 \[S\] Fuzz the JSON loader.
- P10-T4 \[M\] Example gallery and documentation.
- P10-T5 \[M\] Release builds for three operating systems and a v0.1 tag.

Definition of Done: at least 8 of 10 briefs finish without human help; all section 2 targets are met; v0.1 is tagged.

## 9. After v1

Section 12 lays out the staged capability roadmap (audio, charts, camera and parallax, motion blur, rigging, video, 3D, tracking). Other later items: Lottie import, particles, morphing, a compact text scene language like a pipe syntax to cut tokens further, an optional HTML backend, a WASM build, an embedded encoder, custom pixel effects and new item types through the extension system, and a hosted service.

## 10. Risks and mitigations

- Text quality below browser level: caught early by the Phase 2 spike, with the Renderer trait as the escape hatch.
- Blur and glow too slow: render at reduced resolution for the blur layer and cache layers.
- FFmpeg not installed: sesmotion doctor and clear install guidance, embedded encoder later.
- Schema churn breaking agents: freeze names in Phase 0, version the schema, keep a migration path.
- Too many options confusing the agent: keep eight tools, sensible defaults, short spec output.
- Scope creep: scope freeze in section 5, decision log for every exception.
- Scripted tools misbehave, leak or bloat the spec: commands-only output, no file or network access, run limits, test before register, one-line listing in spec.
- Scope explosion: 3D and tracking are each about as large as the whole v1 engine. They are optional modules, built last, and each starts with a spike that can end in a no-go.

## 11. Open questions

- Domain and trademark check for the name SesMotion
- Licence and business model (open core, hosted rendering, or paid component packs)
- Default font set and its licences
- Whether to add a compact text scene language alongside JSON commands
- Whether custom tools can be shared between users, and how shared tools would be reviewed for safety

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
| Easing and graph editor | Named curves, cubic\_bezier and springs; the agent picks curves by name, so no visual graph editor | 3 |
| Anticipation, overshoot, follow-through | in\_back, out\_back, follow property | 3, 14 |
| Masking and matting | Masks first, mattes later | 8, 16 |
| Rigging | Pivots, bones, two-bone IK | 15 |
| Motion blur | Sub-frame sampling | 14 |
| Match moving and tracking | Optional tracker module | 18 |
| Rendering and cache | Deterministic render, content-hash cache | 4 |

### Phase 11: Audio and kinetic typography

- P11-T1 \[M\] Audio tracks in the project model: clips with start, offset, volume and fades; mixdown and mux through FFmpeg.
- P11-T2 \[M\] Beat markers computed from a music file, plus manual markers; items can start at a marker.
- P11-T3 \[L\] Word timing: import word timestamps from an SRT or JSON file and drive caption items from them.
- P11-T4 \[M\] Kinetic text presets driven by markers: pop on beat, word-by-word highlight, scale on stress.
- P11-T5 \[S\] Ducking: lower the music under a voiceover.

Definition of Done: a 20 second reel with music and captions renders with every word within one frame of its timestamp; beat markers are identical for the same file.

### Phase 12: Charts, data and maps

- P12-T1 \[M\] Data sources: CSV and JSON files bound to items, content-hashed so caching stays correct.
- P12-T2 \[L\] Chart item types through the registry: bar, line, pie, donut, counter, progress ring.
- P12-T3 \[M\] Chart animation presets: grow, draw-on, count-up, stagger by category.
- P12-T4 \[L\] Maps: GeoJSON or SVG region maps with highlight, zoom and labels; no map tiles.
- P12-T5 \[M\] Data-driven components: scoreboard, ranking race, timeline.

Definition of Done: a chart reel built from a CSV file renders deterministically; validate flags unreadable labels and overlapping bars; changing one data value re-renders only the affected scene.

### Phase 13: Depth, camera and parallax (2.5D)

- P13-T1 \[M\] Activate the reserved z field and the per-scene camera: pan, zoom, rotate.
- P13-T2 \[M\] Perspective-style scaling and parallax shift by depth.
- P13-T3 \[S\] Camera presets: slow push, drift, shake, whip pan.
- P13-T4 \[M\] Depth of field: blur by distance from a focus depth.
- P13-T5 \[S\] Validation: items outside the camera view and depth order conflicts.

Definition of Done: a five layer parallax scene moves with correct relative speeds; golden frames for every camera preset; scenes without a camera render exactly as before.

### Phase 14: Motion blur and animation principles

- P14-T1 \[M\] Sub-frame sampling for motion blur with shutter angle and sample count, averaged in linear color.
- P14-T2 \[S\] Anticipation and overshoot presets built on in\_back and out\_back.
- P14-T3 \[M\] Follow-through and overlap: a follow property that delays secondary parts and lets them settle.
- P14-T4 \[S\] Squash and stretch preset.

Definition of Done: a fast slide shows a smooth streak with blur on and none with blur off; blur is off by default; export time with four samples stays under five times the unblurred time.

### Phase 15: Rigging, cut-out and stop-motion

- P15-T1 \[M\] Pivot points: rotate and scale around the pivot.
- P15-T2 \[L\] Bones: a skeleton item with a joint hierarchy, items bound to bones, pose keyframes.
- P15-T3 \[M\] Two-bone inverse kinematics for limbs.
- P15-T4 \[M\] Image sequence and sprite sheet items, frame holds (animate on twos) and a boil effect for a stop-motion look.
- P15-T5 \[M\] Cut-out character template with swappable mouth shapes driven by word timing.

Definition of Done: a cut-out character walks and speaks along a voiceover with lip shapes matching word timing; IK limbs never leave their length limits.

### Phase 16: Video clips, mattes and UI motion

- P16-T1 \[L\] Video item: frame-by-frame decode through FFmpeg, trim, speed, mute.
- P16-T2 \[M\] Alpha and luma mattes: an item can act as the matte of another.
- P16-T3 \[M\] UI motion kit as macros: button press, toggle, loading spinner, screen transition, list stagger.
- P16-T4 \[S\] Seamless loop check: a validation rule that the first and last frames match within a tolerance; loop export for GIF and WebM.

Definition of Done: a clip with a text matte renders correctly; the UI kit works in 16:9 and 9:16; a looping scene passes the seamless check.

### Phase 17: 3D module (optional, spike-gated)

- P17-T1 \[M\] Spike: render a lit glTF model offscreen with wgpu and with a CPU fallback; compare speed and quality; log go or no-go.
- P17-T2 \[L\] sesmotion-3d crate: scene3d item with glTF import, camera, lights, shadows and simple PBR materials.
- P17-T3 \[M\] The 3D scene renders into a layer composited with the 2D scene, so text and shapes sit above or behind it.
- P17-T4 \[M\] Extruded 3D text and primitive shapes.
- P17-T5 \[M\] Turntable and orbit camera presets.

Definition of Done: a product showcase scene renders deterministically on the reference machine; the GPU or software renderer requirement is documented for 3D scenes only; a build without the feature does not link sesmotion-3d.

### Phase 18: Tracking and match moving (optional, experimental)

- P18-T1 \[M\] Spike: point and planar tracking on sample clips with an optional OpenCV feature; log go or no-go.
- P18-T2 \[L\] Tracker: produce a track (position, scale, rotation per frame) from a region of a video clip.
- P18-T3 \[M\] Attach any item to a track; stabilization.

Definition of Done: a text label stays locked to a moving object across a sample clip within three pixels; the tracker output is stored as data, so renders stay deterministic.
