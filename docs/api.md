<!-- SOURCE: SesMotion Architecture and Dev Plan.md | EXTRACTED: Command API, Agent Interface, Extension System, and Contracts (Sections 4.4, 4.8, 4.11, 6) | DO NOT EDIT MANUALLY — edit source and re-run init -->

# SesMotion — API & Agent Interface

## 4.4 Command and transaction model

Every change is a command: add, set, remove, move, group, animate, scene_add, theme_set, tool (runs a registered custom tool). The agent sends a batch of commands in one apply call.

- The batch is atomic: if any command fails, nothing changes.
- Each applied batch creates a snapshot, so undo and redo are cheap. Scenes are small, so snapshots can be full clones at first.
- diff(snapshot_a, snapshot_b) returns a readable list of changes.
- Errors are structured: a code (for example E_OFF_CANVAS), the path to the item or property, a message, and a hint on how to fix it.

## 4.8 Agent interface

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

## 4.11 Extension system

When no built-in command achieves the outcome, the agent extends the engine itself. It climbs three levels and stops at the lowest one that works.

1. Built-in commands (section 4.4).
2. Macros: a saved, parameterized batch of commands with a name, a description and a parameter schema. No code. The v1 components (title_card and so on) are macros.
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

## Error Codes & Command Naming (from Section 6)

- Error codes are E_ followed by SCREAMING_SNAKE (E_OFF_CANVAS, E_UNKNOWN_ITEM, E_TIME_OUT_OF_SCENE); warnings use W_.
- Commands: add, set, remove, move, group, animate, scene_add, theme_set, tool.
- Custom tool names are snake_case and may not reuse a built-in command, preset or component name. Manifest fields are name, description, params, example, version.
