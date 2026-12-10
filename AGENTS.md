# AGENTS.md — SesMotion Working Rules

Source: `docs/SesMotion Architecture and Dev Plan.md` (Section 7).

## Source-of-truth files

- Architecture: `docs/SesMotion Architecture and Dev Plan.md` (Sections 1–6)
- Dev Plan: `docs/dev-plan.md` (Section 8 & 12)
- API & Agent Interface: `docs/api.md`
- Naming Contracts: `NAMING.md` / `docs/design-system.md`
- Decisions: `DECISIONS.md` / `memory-bank/decisions.md`
- Progress: `PROGRESS.md` / `memory-bank/progress.md`
- Navigator Skill: `skills/dev-navigator/SKILL.md`

## Rules for the coding agent

1. At the start of every session, read `AGENTS.md`, `NAMING.md`, the current phase in `docs/dev-plan.md`, and `PROGRESS.md` (plus `memory-bank/active-context.md`).
2. Work on one phase at a time and one task at a time. Never start work from a later phase.
3. No new dependency, public name, schema field or tool without a `DECISIONS.md` entry.
4. A task is done only when `cargo fmt`, `cargo clippy` with warnings denied, and `cargo test` all pass, and the tests named in the task exist.
5. No `unwrap` or `panic` in library code. No `unsafe` without a decision log entry.
6. If a task is ambiguous or conflicts with the architecture, stop and log a question in `DECISIONS.md` instead of guessing.
7. After each task: update `PROGRESS.md` (and `memory-bank/progress.md`) and commit with the message `P<phase>-T<number>: summary`.
8. A phase is finished only when every item in its Definition of Done is ticked and a human has reviewed it.
