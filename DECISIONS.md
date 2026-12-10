# DECISIONS.md — SesMotion Decision Log

Append-only. Seeded from `docs/SesMotion Architecture and Dev Plan.md` (Section 3). Mirrored in `memory-bank/decisions.md`.

- **D-001**: Rust for the whole engine. Reason: small binary, speed, safe parallelism.
- **D-002**: Native Rust rasterizer (`tiny-skia` for shapes, `resvg` for SVG, `cosmic-text` for text) is the primary renderer, not headless Chromium with HTML. Reason: Chromium adds 100+ MB, slow startup and less determinism. Cost: we must build blur, glow and shadow ourselves, and text layout is less rich than CSS. A `Renderer` trait keeps an HTML backend possible. A spike in Phase 2 must confirm text quality and blur speed. If it fails, switch the primary backend and log the change.
- **D-003**: Video encoding by piping raw RGBA frames to the FFmpeg binary. Reason: simplest, fully featured. Cost: FFmpeg must be installed; an optional embedded encoder comes later.
- **D-004**: The scene is a JSON document, and all edits are commands applied transactionally.
- **D-005**: Positions and sizes use percentages and anchors by default, so one scene works in 16:9 and 9:16.
- **D-006**: Time is stored in seconds in files and converted to integer frames inside the engine, to avoid float drift.
- **D-007**: Few tools with rich arguments (8 MCP tools), not dozens of small tools, to save agent context.
- **D-008**: Scripted extension tools run in an embedded QuickJS sandbox. A script never edits the scene; it returns a list of commands that go through the normal transaction and validation path. Reason: LLMs write JavaScript reliably, and rollback and determinism stay intact. Lua is the fallback if size or speed becomes a problem.
- **D-009**: The v1 schema reserves fields for later capabilities (z depth, pivot, camera, audio tracks, markers), and every item type goes through an item type registry. Reason: adding charts, video, sprites and 3D later must not break saved projects.
- **D-010**: `evaluate` takes a frame plus a sub-frame fraction, so motion blur can sample inside a frame. The fraction defaults to 0, so whole-frame behaviour is unchanged.
- **D-011**: 3D and tracking are optional modules in their own crates (`sesmotion-3d`, `sesmotion-track`), each gated by a spike. A 2D-only build never links them and keeps the size and no-GPU targets.
- **D-012**: Implement `SoftwareRenderer` behind the `Renderer` trait for `P2-T3` while `tiny-skia` is unavailable in the offline Cargo cache (`crates.io` blocked by `SEC_E_UNTRUSTED_ROOT`). Can be paired with or swapped for `tiny-skia` once online.
- **D-013**: Use `ab_glyph` (0.2.32) + a built-in deterministic fallback font for `P2-T4` text shaping/rasterization, and an internal SVG subset parser lowering to `DisplayList` for `P2-T5`, while `cosmic-text` and `resvg` are unavailable in the offline Cargo cache.
- **D-002 (Phase 2 Spike Result)**: **GO** — Native Rust rendering meets the `< 50 ms` target for a 20-item `1080x1920` frame (`20.90 ms` in release) with byte-identical determinism (`docs/phase2-spike-report.md`). Blur/glow optimization (tight offscreen bounds / reduced-res blur) deferred to `P8-T4`.
- **D-014 (P9-T4 / P9-T5)**: Add `Project.tools: IndexMap<String, String>` to `scene.v1` schema to record custom tool versions (`name -> version`) used in a project; add `Command::Tool { name, args }` to `sesmotion-engine`; add `ToolManifest`, `ToolDefinition`, `ToolScope`, and `ToolRegistry` in `sesmotion-script`; and add the 8th MCP tool `extend` (`define`, `test`, `list`, `remove`) plus `sesmotion extend` CLI subcommand.
- **D-015 (Phase 11)**: Expand `AudioTrackStub` (`role`, `volume`, `duck_under`, `duck_db`, `clips: Vec<AudioClip>`) and `MarkerStub` (`kind`) with serde defaults for v1 backward compatibility; support `@<marker_name>` in `TimingOffset::Relative`, plus kinetic presets `pop_on_beat`, `word_highlight`, and `scale_on_stress`.
