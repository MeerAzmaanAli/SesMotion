# Decision Log

Append-only. Never delete entries. Format: date · decision · reason.

---

[INIT] 2026-12-10 · Project initialized from `docs/SesMotion Architecture and Dev Plan.md`.
Docs split into: `docs/api.md`, `docs/dev-plan.md`, `docs/design-system.md`.

2026-12-10 · D-001: Rust for the whole engine. · Small binary, speed, safe parallelism.
2026-12-10 · D-002: Native Rust rasterizer (tiny-skia for shapes, resvg for SVG, cosmic-text for text) is the primary renderer, not headless Chromium with HTML. · Chromium adds 100+ MB, slow startup and less determinism. Cost: we must build blur, glow and shadow ourselves, and text layout is less rich than CSS. A Renderer trait keeps an HTML backend possible. A spike in Phase 2 must confirm text quality and blur speed. If it fails, switch the primary backend and log the change.
2026-12-10 · D-003: Video encoding by piping raw RGBA frames to the FFmpeg binary. · Simplest, fully featured. Cost: FFmpeg must be installed; an optional embedded encoder comes later.
2026-12-10 · D-004: The scene is a JSON document, and all edits are commands applied transactionally. · Atomic edits, rollback, and deterministic state.
2026-12-10 · D-005: Positions and sizes use percentages and anchors by default, so one scene works in 16:9 and 9:16. · Multi-aspect-ratio portability.
2026-12-10 · D-006: Time is stored in seconds in files and converted to integer frames inside the engine. · Avoid float drift.
2026-12-10 · D-007: Few tools with rich arguments (8 MCP tools), not dozens of small tools. · Save agent context.
2026-12-10 · D-008: Scripted extension tools run in an embedded QuickJS sandbox. A script never edits the scene; it returns a list of commands that go through the normal transaction and validation path. · LLMs write JavaScript reliably, and rollback and determinism stay intact. Lua is the fallback if size or speed becomes a problem.
2026-12-10 · D-009: The v1 schema reserves fields for later capabilities (z depth, pivot, camera, audio tracks, markers), and every item type goes through an item type registry. · Adding charts, video, sprites and 3D later must not break saved projects.
2026-12-10 · D-010: evaluate takes a frame plus a sub-frame fraction, so motion blur can sample inside a frame. The fraction defaults to 0, so whole-frame behaviour is unchanged. · Enables sub-frame motion blur later without breaking API.
2026-12-10 · D-011: 3D and tracking are optional modules in their own crates (sesmotion-3d, sesmotion-track), each gated by a spike. · A 2D-only build never links them and keeps the size and no-GPU targets.
2026-12-10 · D-012: Implement `SoftwareRenderer` behind `Renderer` trait for P2-T3 while `tiny-skia` is unavailable offline. · `crates.io` is unreachable due to `SEC_E_UNTRUSTED_ROOT`; keeps Phase 2 unblocked without breaking `Renderer` abstraction.
2026-12-10 · D-013: Use `ab_glyph` + built-in fallback font for P2-T4 and internal SVG subset parser for P2-T5 while `cosmic-text` and `resvg` are unavailable offline. · Both crates are missing from the offline Cargo cache; `ab_glyph` and `image` are cached locally.
2026-12-10 · D-002 Spike (P2-T8): GO on native Rust rendering. · 20-item 1080x1920 frame rendered in 20.90 ms (target < 50 ms) with byte-identical determinism; blur optimization deferred to P8-T4.
2026-12-10 · D-014 (P9-T4 / P9-T5): Add `Project.tools`, `Command::Tool`, `ToolManifest`/`ToolRegistry`, and `extend` MCP/CLI tool. · Records tool versions per project for reproducible renders, provides per-project and personal tool storage, and exposes the 8th MCP tool `extend` (`define`, `test`, `list`, `remove`).
