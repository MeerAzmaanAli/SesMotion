---
name: dev-navigator
description: >
  Navigation skill for SesMotion development. Read this skill at the START
  of every development session before touching any code. Use this skill whenever
  the agent needs to know which file to consult for architecture, API, commands,
  naming contracts, current state, or progress. Also use at END of session to know
  which files to update. Trigger on: session start, any task involving crate
  changes, command/MCP API changes, rendering/animation, new feature implementation,
  bug fixing, or phase transitions.
---

# Dev Navigator — SesMotion

This skill is the agent's map. Read it first. It tells you exactly which file
to open for any task — no guessing, no hallucinating structure.

---

## Project Root

```
d:\Meer Games\SesMotion
```

---

## File Map — What to Read for What

| Task type | Files to read |
|---|---|
| Session start (any task) | `memory-bank/active-context.md` → `memory-bank/progress.md` |
| System architecture & scene data model | `docs/SesMotion Architecture and Dev Plan.md` (Sections 1–4.3, 4.5, 4.7, 4.9, 4.10, 4.12) |
| Command API, MCP tools & extension system | `docs/api.md` |
| Phase start | `docs/dev-plan.md` (current phase section only) |
| Naming / conventions / units / theme scope | `docs/design-system.md` |
| Scope question ("should I build X?") | `docs/dev-plan.md` (Won't Build section) |
| Architectural decisions | `memory-bank/decisions.md` |

---

## Session Protocol

### At the START of every session

1. Read `memory-bank/active-context.md` — understand what was last being built
2. Read `memory-bank/progress.md` — understand what's done and what's next
3. Read the relevant docs files for the task (use File Map above)
4. Confirm understanding before writing any code:
   > "I've read [files]. Currently on [phase]. About to [task]. Proceeding."

### At the END of every session

Update these files — do not skip this:

1. **`memory-bank/active-context.md`** — replace "Currently building" and "Recent changes"
2. **`memory-bank/progress.md`** — tick completed items, update In Progress / Up Next
3. **`memory-bank/decisions.md`** — append any architectural decisions made (format: `[DATE] decision · reason`)

---

## Naming Conventions

From `docs/design-system.md` (Section 6):

- Crates are named `sesmotion-*`. Item types, property names, command names and preset names are lowercase `snake_case`.
- Item ids are `snake_case` and unique within a project.
- Time fields are in seconds: `at` (start offset), `dur` (duration), `duration` (scene length).
- Colors are `#RRGGBB` or `#RRGGBBAA`, or a theme token such as `$accent`.
- Error codes are `E_` followed by `SCREAMING_SNAKE` (`E_OFF_CANVAS`, `E_UNKNOWN_ITEM`, `E_TIME_OUT_OF_SCENE`); warnings use `W_`.
- Commands: `add`, `set`, `remove`, `move`, `group`, `animate`, `scene_add`, `theme_set`, `tool`.
- Custom tool names are `snake_case` and may not reuse a built-in command, preset or component name. Manifest fields are `name`, `description`, `params`, `example`, `version`.
- Once frozen, a name changes only through a decision log entry that lists every place affected.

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

If asked to build anything on this list: refuse and explain it was explicitly cut from v1 scope (or requires a decision log entry).

---

## Task & Commit Reference

- Phases and tasks in `docs/dev-plan.md` use `P<phase>-T<number>` IDs (e.g. `P0-T1`, `P1-T4`).
- Decisions in `memory-bank/decisions.md` use `D-<NNN>` IDs (e.g. `D-001` through `D-011`).
- Commit messages follow `P<phase>-T<number>: summary` (Section 7).
