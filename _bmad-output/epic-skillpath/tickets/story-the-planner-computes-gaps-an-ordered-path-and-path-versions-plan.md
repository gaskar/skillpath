---
title: 'Planner core: graph with Rust graft, transfer table, gaps, ordered path, versions, diff, derived progress'
type: feature
ticket: '1'
created: '2026-12-08'
status: built
baseline_revision: '5bc562fb755c440eaa45d84d181c8e2a8b9e25ef'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - _bmad-output/ux-mockups-v2/ux-quick-skillpath-v2.md
  - skills.json
  - .worklog/README.md
  - README.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** REQ-05, REQ-06, REQ-09, REQ-11, REQ-12, REQ-15, REQ-17, REQ-18; INV-2, INV-6, INV-7, INV-8, INV-9, INV-10

**Problem:** Every later story renders the planner's gaps, path, versions and progress. None of it exists yet: `src/main.rs` is Hello World.

**Approach:** A pure Rust library core (no web, no DB, no LLM) covered by unit tests:
- `skills.json` loaded into a graph, with Rust grafted in;
- a static TypeScript-to-Rust transfer table;
- gap computation, topologically ordered path steps, append-only path versions, a dry-run diff, and step states derived from an evidence log.

## Boundaries & Constraints

**Always:**
- INV-2: gaps and steps come only from the graph and the transfer table.
- INV-6: `skills.json` bytes are never written.
- INV-7: applying an edit returns a new version, and earlier versions stay unchanged. A dry run returns a diff without creating a version.
- INV-8: README Tests and Repository layout describe the shipped modules, and their *(planned)* markers are removed.
- INV-9: D2, D3 and D6 are added to `.worklog/README.md` in this code's commit, with `Decision: D2`, `Decision: D3` and `Decision: D6` trailers. The About table is filled.
- INV-10: `cargo clippy --all-targets -- -D warnings` is clean, with no `unwrap`/`expect` outside `#[cfg(test)]`.
- A claimed skill counts as known at level 3 or above.

**Never:**
- axum, askama, sqlx, reqwest or tokio. Routes, templates and SQLite belong to story 2. Any LLM call belongs to story 4.
- Editing `skills.json` or `docs/CHALLENGE.md`.
- Crates beyond serde, serde_json and thiserror.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-05 / INV-6 | Load graph | `skills.json` | 101 nodes including Rust; file hash identical before and after | Missing file or bad JSON -> `GraphError`, no panic |
| REQ-06 | Gap set, graph goal | Goal Stack: Angular (181); profile TS(26) level 4, JS(7) level 2 | Gaps = {Angular, JavaScript}; TypeScript excluded | Unknown goal id -> `PlanError::UnknownSkill` |
| REQ-06 | Gap set, Rust goal | Seeded persona, goal Stack: Rust | Gaps = Rust node plus every transfer concept | No error expected |
| REQ-11 | Transfer table | Static table | About 15 concepts; the 5 named FalseFriends and 6 named New present; each has options, a correct answer index within range, a link and a snippet pair | Unit test asserts table integrity |
| REQ-09 | Ordering | Concepts with prerequisites, and graph parent chains | No step precedes a prerequisite; ties keep table order | A cycle -> `PlanError::Cycle` |
| REQ-12 | Known concept | Transfers concept anchored on TypeScript; profile TS level 4 | Step state Skipped, with a reason naming TypeScript | No error expected |
| REQ-15 / REQ-18 | Derived progress and carry-over | Correct evidence on 3 steps in v1, then a goal change to v2 | v2 shows the same 3 steps Done; states recompute from the evidence log | Evidence for an unknown step is ignored |
| REQ-17 | Diff | v1 vs v2 after removing a gap | Each step classified Kept, Dropped or Inserted | No error expected |
| INV-7 | Dry run | Dry-run of a gap removal | Diff returned; version count unchanged | An edit naming an unknown gap -> `PlanError` |

</frozen-after-approval>

## Code Map

- `Cargo.toml`: package `skillpath`, edition 2024, no dependencies yet. Add serde (derive), serde_json and thiserror.
- `src/main.rs`: Hello World. Keep it as a thin binary that loads the graph and prints a one-line summary. Story 2 replaces it with axum.
- `skills.json`: an array of `{id, name, parent_id|null}`, 100 nodes, 40 roots, max id 1628. Relevant ids: JavaScript 7, TypeScript 26 (parent 7), Node.js 33 (parent 7), React.js (check its id at load time), C++ 90, Golang 52. There is no Rust node.
- New `src/lib.rs`: module tree for `graph`, `transfer`, `profile`, `gap`, `path`, `progress`. Library crate, so story 2 can reuse it.

## Tasks & Acceptance

**Execution:**
- [x] `Cargo.toml`: add the dependencies; set `rust-version` to the local toolchain. Setup folded into the first story.
- [x] `src/graph.rs`:
  - `SkillId` newtype; `Skill`; `SkillGraph::load(path)` reads with serde.
  - Graft `Rust` with id `SkillId::RUST` (5000, outside the file's range) as a root.
  - Add `related` links to C++ (90) and Golang (52). These are informational, not prerequisites.
  - `ancestors(id)`, `get(id)`, `find_by_name`, `GraphError` (thiserror).
- [x] `src/transfer.rs`: a static `&[Concept]` of about 15 concepts. Each concept has:
  - `key`, `title`, `kind: GapKind`, `anchor: Option<SkillId>` (the TS-side skill), `difference`;
  - `ts_snippet` and `rust_snippet`, `prerequisites: &[&str]`;
  - `question`, `options`, `answer`, `link` (The Book or Rust by Example).
  - Include the 5 false friends and 6 new-ground concepts named in REQ-11.
- [x] `src/profile.rs`: `Level` (1 to 5, validated), `ClaimedSkill {skill, level, years, note}`, `Goal {Role(String), Project(String), Stack(SkillId)}`, `Profile`, and `knows(skill)` at level 3 or above.
- [x] `src/gap.rs`: `Gap` enum (`Skill(SkillId)` or `Concept(&'static str)`), `compute_gaps(graph, profile)`, and the head-start count.
- [x] `src/path.rs`:
  - `Step` with a stable `StepKey`, cited node ids and the check question.
  - `PathVersion` (number, goal, gaps, steps) with topological ordering (Kahn's algorithm, stable on table order).
  - `PathEdit {AddGap, RemoveGap, ChangeGoal}`.
  - `PathHistory` (append-only `Vec<PathVersion>`) with `apply(edit)` returning the new version and `dry_run(edit)` returning a `PathDiff`.
  - `diff(a, b)` classifies each step as Kept, Dropped or Inserted.
- [x] `src/progress.rs`:
  - `Evidence {version, step, outcome: Correct | Incorrect | PendingReview}`;
  - `StepState {Todo, Done, Skipped(reason), PendingReview}`;
  - `derive_states(version, profile, log)`: Done when correct evidence for that key exists in this version or an earlier one; Skipped when the anchor is known;
  - `next_step`.
- [x] Unit tests in each module (`#[cfg(test)]`) for every I/O Matrix row, including the file-hash check for INV-6.
- [x] `README.md`: describe the shipped modules in Tests and Repository layout, and drop their *(planned)* markers. Leave routes and the run port planned.
- [x] `.worklog/README.md`:
  - Fill the About table: Rust; web UI, rendered on the server (planned); Claude Code with Claude Opus 5.5, driven by BMad; Claude via the Messages API (planned); no extensions yet.
  - Add D2, D3 and D6 in template form. D3 records the Rust edge answer: a root, with related links to C++ and Golang.
  - Keep the example block until story 6.
- [x] Commit with the trailers `Decision: D2`, `Decision: D3` and `Decision: D6`.

**Acceptance Criteria:**
- INV-10: WHEN `cargo clippy --all-targets -- -D warnings` runs, the build shall report no warnings.
- INV-8: WHEN `grep -n "(planned)" README.md` runs, no Tests or layout row for the pure modules shall carry the marker.
- INV-9: WHEN `git log --grep="Decision: D3" --oneline` runs, it shall list this story's commit.

## Implementation Notes

## Plan Change Log

## Review Triage Log

Pass 1 (quick lens): 2 medium, 3 low patched; 2 deferred (1 low, 1 low process); 1 false; 1 maybe-false rejected.

| # | Finding | Verdict | Route | Evidence / action |
|---|---|---|---|---|
| 1 | Skip limited to Transfers concepts; worklog D6 cites the edge-case matrix as its source | low | patch | Code matches REQ-12's intent (a false friend is not "known"), but the worklog's "Agent's role" gives the wrong source. Fix the D6 wording to name it a build-time product call. |
| 2 | `TABLE` not in teaching order (iterators before traits) | low | patch | `iterators` (index 10) lists `traits` (index 11). Move `traits` before `iterators`. |
| 3 | Concept prerequisites are direct only; chains through a removed concept are lost | medium | patch | `Step::build` filters direct `prerequisites` against the gaps; after `RemoveGap(borrowing)`, `closures` has no edge to `ownership`. Resolve transitively through absent concepts. |
| 4 | `PathVersion::build` and `from_versions` accept duplicate gaps and version numbers | maybe-false | rejected | `propose` rejects duplicate AddGap (path.rs:330); stored rows come from valid versions, and story 2's table key will enforce unique numbers. If true, only low. |
| 5 | `current()` indexes and could panic | false | rejected | `versions` is private; `new` builds one version and `from_versions` returns None when empty, so the index is always valid. |
| 6 | ChangeGoal to the same goal appends an identical version | low | defer | Real, but a no-op guard adds a branch and an error variant; logged to deferred-work for story 2's form handling. |
| 7 | Carry-over test changes to an equivalent goal, so the path never changes | medium | patch | `carry_over_keeps_done_steps_in_new_version` uses Stack(RUST) to Role("Rust"). Add a test where v2 drops or inserts steps and the 3 done steps stay Done. |
| 8 | `Decision:` trailers are not the last line (Co-Authored-By follows) | low | defer | `git log --grep` still finds the commit; history can't be amended. Process question for the user; logged to deferred-work. |
| 9 | D2/D3/D6 Commits fields carry no short hash | low | patch | Fill `547497b` in each. |

## Design Notes

- **Rust as a goal:** for Stack: Rust, the gaps are the Rust node plus every transfer concept, because the Rust concepts live in the table, not as graph ancestors. For any other goal, the gaps are the goal node and its ancestors minus known skills, and each gap skill becomes a generic step with no transfer content.
- **Carry-over without copying:** evidence is keyed by `StepKey`, with the version it was recorded in. Deriving states for version n counts evidence from versions up to n. Carry-over (REQ-18) needs no copying, and earlier versions stay unchanged (INV-7).
- **The table is Rust code:** a static table in Rust rather than a parsed file, so it can't fail at runtime. A test checks its integrity: answer index in range, prerequisites resolve, no cycles.

## Verification

**Commands:**
- `cargo test`: expected all pass, with tests named for graft, gap set, ordering, skip, diff, dry run, carry-over and derived states.
- `cargo clippy --all-targets -- -D warnings`: expected no warnings.
- `git diff --quiet 5bc562fb755c440eaa45d84d181c8e2a8b9e25ef -- skills.json`: expected exit 0.
