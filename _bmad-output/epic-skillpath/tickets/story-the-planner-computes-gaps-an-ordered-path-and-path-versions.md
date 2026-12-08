---
id: 1
type: story
title: "The planner computes gaps, an ordered path and path versions for Sam"
parent: epic-skillpath
covers: [REQ-05, REQ-06, REQ-09, REQ-11, REQ-12, REQ-15, REQ-17, REQ-18]
okrs: []
invariants: [INV-2, INV-6, INV-7, INV-8, INV-9, INV-10]
context: [_bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md, _bmad-output/ux-mockups-v2/ux-quick-skillpath-v2.md, skills.json, .worklog/README.md, README.md]
after: []
refined: true
hitl: false
risk: medium
---

# The planner computes gaps, an ordered path and path versions for Sam

## Description

The deterministic planner is the riskiest product logic and every later story renders it, so it lands first as pure, unit-tested Rust with no web or database code. It loads `skills.json` with Rust grafted in, reads the transfer table, and turns a profile and goal into gaps, an ordered path, path versions with a rebase diff, and step states derived from evidence. Carries worklog decisions D2 (graph-first deterministic planner, LLM as enrichment), D3 (Rust node grafted onto `skills.json` at load time) and D6 (versioned path with rebase diff and derived progress).

## Requirements

- **REQ-05 — Rust graft:** WHEN the planner loads `skills.json`, the planner shall add a Rust node to the in-memory graph.
- **INV-6 — File untouched:** WHEN the planner loads `skills.json`, the planner shall leave the file's bytes unchanged.
- **REQ-06 — Gap set:** WHEN a goal is set, the planner shall return as gaps the goal node and its ancestors minus the profile's known skills.
- **REQ-06 — Known threshold:** The planner shall treat a claimed skill at level 3 or above as known.
- **REQ-11 — Transfer table:** The planner shall read each concept's GapKind, TypeScript anchor and TypeScript/Rust snippet pair from a hand-written transfer table.
- **REQ-11 — Check content:** The transfer table shall give each concept multiple-choice options, the correct answer and a The Book or Rust by Example link.
- **REQ-11 — False friends present:** The transfer table shall list unions vs enums, interfaces vs traits, async/await vs Futures, null vs Option and try/catch vs Result as FalseFriend.
- **REQ-11 — New ground present:** The transfer table shall list ownership, borrowing, lifetimes, no GC, Send/Sync and macros as New.
- **REQ-09 — Prerequisite order:** WHEN the planner builds a path, the planner shall place each prerequisite step before its dependents.
- **REQ-09 — Step citation:** The planner shall attach to each step the graph node ids it closes.
- **REQ-09 — Step check:** The planner shall attach to each step one check question from the transfer table.
- **REQ-12 — Known step skipped:** WHEN a step's concept is already known, the planner shall mark it skipped with a reason naming the known skill.
- **REQ-15 — Derived progress:** WHEN asked for step states, the planner shall compute them from the evidence log for that path version.
- **REQ-18 — Progress carry-over:** WHEN the planner creates a new path version, the planner shall keep steps done that were done in the previous version.
- **REQ-17 — Rebase diff (core):** WHEN given two path versions, the planner shall classify every step as kept, dropped or inserted.
- **INV-7 — Edits make versions:** WHEN a path edit is applied, the planner shall return a new path version and leave the earlier version unchanged.
- **INV-7 — Dry run:** WHEN asked to dry-run a path edit, the planner shall return the resulting diff without creating a version.
- **INV-9 — Worklog entries:** The first commit carrying this code shall add D2, D3 and D6 to `.worklog/README.md` with `Decision: D2`, `Decision: D3` and `Decision: D6` trailers.
- **INV-8 — README update:** The story's commit shall update `README.md` Tests and Repository layout sections to describe the shipped modules.
- **INV-8 — README markers:** The story's commit shall remove the *(planned)* markers for the shipped modules.

## Invariants & Boundaries

- Binding invariants: `INV-2` (planner owns the path), `INV-6` (graph file untouched), `INV-7` (versions append-only), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: `skills.json`, `docs/CHALLENGE.md`.
- Out: web routes, templates, SQLite, any LLM call.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-05 | Load `skills.json` | Graph has 101 nodes including Rust; file hash unchanged | Unit test |
| REQ-06 | Seeded persona (TS, JS, React, Node), goal Stack: Rust | Gaps exclude known skills; a level-2 skill stays a gap | Unit test |
| REQ-11 | Transfer table | About 15 concepts; the 5 named false friends and 6 named new-ground concepts present | Unit test |
| REQ-09 | Concepts with prerequisites | No step precedes one of its prerequisites | Unit test |
| REQ-12 | A concept the profile knows | Step state Skipped with reason naming the known skill | Unit test |
| REQ-15, REQ-18 | Evidence for 3 steps, then a goal change | New version shows the same 3 steps done; states recompute from evidence | Unit test |
| REQ-17 | Version 1 vs version 2 after a gap removal | Each step classified kept, dropped or inserted | Unit test |
| INV-7 | Dry-run of a gap removal | Diff returned; version count unchanged | Unit test |
| INV-10 | `cargo clippy -- -D warnings` | No warnings | CLI |
| INV-8 | `grep -n "(planned)" README.md` | No marker left on the Tests and layout rows for the pure modules | CLI |
| INV-9 | `git log --grep="Decision: D3" --oneline` | Lists this story's commit | CLI |

Handoff: stories 2, 3 and 5 consume the planner, transfer table (checks, snippets, links), path edit and dry run built here.

Verify: `cargo test` passes and lists tests for the graft, gap set, ordering, skip, diff, dry run, carry-over and derived states.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- intent — _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md, sections 3-4 and 7
- design — _bmad-output/ux-mockups-v2/ux-quick-skillpath-v2.md, section Architecture impact (PathEdit, dry_run, TS/Rust snippet pairs)
- template — .worklog/README.md, section Decisions

## Notes

- Setup folded in: add serde, serde_json and thiserror to `Cargo.toml` here (user brief: fold setup into the first story that needs it).
- Assumption: a claimed skill counts as known at level 3 or above (intent suggestion).
- Assumption: the grafted Rust node is a root with no parent; Rust path concepts come from the transfer table, not graph ancestors.
- Open question: which edges or relations connect the Rust node to C++ (id 90) and Golang (id 52), and which transfer-table concepts map onto graph nodes? Settle during the build and record the answer in the D3 worklog entry.
- Decision: 2026-12-08: the `PathEdit` type and dry run land here because forms (story 2) and proposals (story 5) share them (UX v2 Architecture impact).
