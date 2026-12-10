# Graph Report - SesMotion  (2026-12-10)

## Corpus Check
- Corpus is ~12,216 words - fits in a single context window. You may not need a graph.

## Summary
- 48 nodes · 44 edges · 11 communities (7 shown, 4 thin omitted)
- Extraction: 82% EXTRACTED · 18% INFERRED · 0% AMBIGUOUS · INFERRED: 8 edges (avg confidence: 0.92)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Engine & Agent Interface
- Project Governance & Scope
- Scene Core & Animation
- Static Rendering & Encoding
- Extension & Tooling API
- Transactions & Script Sandbox
- Optional 3D & Tracking
- Layout Units & Anchors
- Rendering Pipeline
- SesMotion Product Overview
- Rust Engine Decision

## God Nodes (most connected - your core abstractions)
1. `sesmotion-core` - 6 edges
2. `sesmotion-engine` - 6 edges
3. `Dev Navigator Skill` - 5 edges
4. `sesmotion-render` - 4 edges
5. `Three-Level Extension System` - 4 edges
6. `sesmotion-anim` - 3 edges
7. `sesmotion-script` - 3 edges
8. `Eight-Tool MCP & CLI Interface` - 3 edges
9. `QuickJS Script Sandbox` - 3 edges
10. `extend Tool` - 3 edges

## Surprising Connections (you probably didn't know these)
- `D-003: FFmpeg Pipe Encoding` --rationale_for--> `sesmotion-encode`  [INFERRED]
  memory-bank/decisions.md → docs/SesMotion Architecture and Dev Plan.md
- `D-006: Seconds to Integer Frames` --rationale_for--> `evaluate(scene, frame, subframe)`  [INFERRED]
  memory-bank/decisions.md → docs/SesMotion Architecture and Dev Plan.md
- `Dev Navigator Skill` --references--> `Naming Contracts`  [EXTRACTED]
  skills/dev-navigator/SKILL.md → docs/design-system.md
- `Dev Navigator Skill` --references--> `Won't Build List`  [EXTRACTED]
  skills/dev-navigator/SKILL.md → docs/dev-plan.md
- `Dev Navigator Skill` --references--> `Active Context (Phase 0 Not Started)`  [EXTRACTED]
  skills/dev-navigator/SKILL.md → memory-bank/active-context.md

## Hyperedges (group relationships)
- **Core Rendering Pipeline Crates** — docs_sesmotion_architecture_and_dev_plan_sesmotion_core, docs_sesmotion_architecture_and_dev_plan_sesmotion_anim, docs_sesmotion_architecture_and_dev_plan_sesmotion_layout, docs_sesmotion_architecture_and_dev_plan_sesmotion_render, docs_sesmotion_architecture_and_dev_plan_sesmotion_encode [EXTRACTED 1.00]
- **Agent-Facing MCP & Extension Tools** — docs_api_spec_tool, docs_api_apply_tool, docs_api_validate_tool, docs_api_extend_tool [EXTRACTED 1.00]
- **Session Memory Bank & Navigation** — skills_dev_navigator_skill_dev_navigator, memory_bank_active_context_current_state, memory_bank_progress_phase_tracker, memory_bank_decisions_d001_rust [INFERRED 0.95]

## Communities (11 total, 4 thin omitted)

### Community 0 - "Engine & Agent Interface"
Cohesion: 0.25
Nodes (8): Eight-Tool MCP & CLI Interface, Phase 5: Agent Interface, Content-Hashed Frame Cache, sesmotion-cli, sesmotion-engine, sesmotion-mcp, sesmotion-validate, D-007: Eight Rich MCP Tools

### Community 1 - "Project Governance & Scope"
Cohesion: 0.29
Nodes (8): Naming Contracts, v1 Scope Freeze, Phase 0: Foundations, Won't Build List, Active Context (Phase 0 Not Started), Progress Tracker, Dev Navigator Skill, Session Start/End Protocol

### Community 2 - "Scene Core & Animation"
Cohesion: 0.25
Nodes (8): Post-v1 Roadmap (Phases 11-18), evaluate(scene, frame, subframe), Item Type Registry, Scene Data Model, sesmotion-anim, sesmotion-core, D-006: Seconds to Integer Frames, D-009: Reserved Schema Hooks

### Community 3 - "Static Rendering & Encoding"
Cohesion: 0.29
Nodes (7): Phase 2: Static Rendering & Spike, Renderer Trait, sesmotion-encode, sesmotion-layout, sesmotion-render, D-002: Native Rust Rasterizer, D-003: FFmpeg Pipe Encoding

### Community 4 - "Extension & Tooling API"
Cohesion: 0.33
Nodes (6): extend Tool, Three-Level Extension System, spec Tool, validate Tool, v1 Components, Phase 9: Extension System

### Community 5 - "Transactions & Script Sandbox"
Cohesion: 0.50
Nodes (4): apply Tool, Command & Transaction Model, QuickJS Script Sandbox, sesmotion-script

### Community 6 - "Optional 3D & Tracking"
Cohesion: 0.67
Nodes (3): sesmotion-3d, sesmotion-track, D-011: Optional 3D & Tracking Crates

## Knowledge Gaps
- **16 isolated node(s):** `SesMotion`, `sesmotion-validate`, `sesmotion-cli`, `sesmotion-3d`, `sesmotion-track` (+11 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 24 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `sesmotion-core` connect `Scene Core & Animation` to `Engine & Agent Interface`, `Static Rendering & Encoding`, `Transactions & Script Sandbox`?**
  _High betweenness centrality (0.274) - this node is a cross-community bridge._
- **Why does `sesmotion-script` connect `Transactions & Script Sandbox` to `Engine & Agent Interface`, `Scene Core & Animation`?**
  _High betweenness centrality (0.191) - this node is a cross-community bridge._
- **Why does `QuickJS Script Sandbox` connect `Transactions & Script Sandbox` to `Extension & Tooling API`?**
  _High betweenness centrality (0.189) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Three-Level Extension System` (e.g. with `v1 Components` and `Phase 9: Extension System`) actually correct?**
  _`Three-Level Extension System` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `SesMotion`, `sesmotion-validate`, `sesmotion-cli` to the rest of the system?**
  _16 weakly-connected nodes found - possible documentation gaps or missing edges._