---
type: intent
title: skillpath, a differences course from your home stack to a far stack
source: _bmad-output/brainstorm-agentic-learning-path/ideas.md
challenge: Proxify hackathon "Go beyond your stack" (brief: README.md, to move to docs/CHALLENGE.md)
stack: Rust
home_stack: TypeScript
interface: mobile-friendly server-rendered web UI (no client build step, no TypeScript)
deadline: Wed 9 Dec 09:00 CET
status: ready-for-planning
---

# skillpath: intent

## 1. Product intent

A learner is never empty. skillpath computes a learning path as a diff between what you know and your goal, not a curriculum from zero. A graph-first, deterministic planner over `skills.json` produces the gaps and an ordered path. Each step is a translation from something you already know into the target stack, tagged `Transfers`, `FalseFriend` or `New`. The agent personalises the notes and grades answers. It never invents the path. A change to the path creates a new version, shown as a rebase diff. Everything works offline, so the LLM-failure path is the baseline, built first.

## 2. Demo persona and journey

Persona: a TypeScript developer given Rust overnight. "I don't need to be told what a variable is. Which of my instincts will betray me?"

| # | Journey beat | Capability |
|---|---|---|
| 1 | Open the seeded profile: TS, JS, React, Node with level 1-5 and years; goal = Stack: Rust. Create one more profile to show storage. | Skill profile |
| 2 | See the head start first ("you already cover 6 of 14 concepts"), then the gaps from the graph. Remove one gap, add one skill. | Gap analysis |
| 3 | Open the path: 8-12 steps in topological order. Each step has a known anchor, the difference, a GapKind badge and one check question. Known steps are skipped with the reason "you know this from TypeScript". | Learning path |
| 4 | Answer a check question and attach evidence: the step turns Done and the home screen shows the next step. Change the goal or edit a gap: a new path version appears as a rebase diff (kept / dropped / inserted) and progress is kept. | Progress check |
| 5 | Turn the agent on: personalised bridge notes and grading of an open answer, each with a source badge. Run with `AGENT_FAULT=timeout` to show the graph-only fallback on the same step. | Agent feature |

## 3. Scope

### Must
- **Profile:** skills with level 1-5, years, and goal `Role | Project | Stack`, stored in SQLite. One seeded persona plus create-one. No auth.
- **Gap analysis:** goal node plus its ancestors minus known skills, from `skills.json`. Rust is not in `skills.json`, so graft a Rust node at load time (new root, related to C++ and Golang) as a documented in-memory extension. Do not edit the provided file. Users can add and remove gaps.
- **Head start:** the count of path concepts already covered, shown before the gaps.
- **Transfer table:** a hand-written static file (Rust or TOML) with about 15 TS concepts, each with its Rust counterpart and GapKind. The agent personalises it but never invents it. Minimum false friends: union types vs enums, interfaces vs traits, async/await vs lazy Futures, null/undefined vs Option, try/catch vs Result and `?`. Minimum new ground: ownership, borrowing, lifetimes, no GC, Send/Sync, macros.
- **Path:** topological order of the gaps. Each step has a title, a known anchor, the difference, a GapKind and one check question. Every step cites the graph node(s) it closes. Steps point to The Book or Rust by Example, with no hosted content. The check is a thumb-friendly multiple-choice prediction ("does this compile? what does it print?").
- **Progress:** derived from an append-only evidence log and recomputed on every render. The home screen is the next step, with the map one tap away. A goal change or a gap edit creates a new `path_version`, rendered as a rebase diff (kept / dropped / inserted). Completed steps carry over to the new version.
- **Agent:** a `Tutor` trait with a Claude implementation over reqwest. It writes personalised bridge notes and grades open answers. Every failure mode in section 5 is handled. Each output carries a `graph | agent | cache` source badge. `AGENT_FAULT` switch.
- **Docs:** all of section 6.

### Should
- The agent proposes skills from a pasted package.json or CV paragraph, each one accepted or rejected.
- An "Explain it in my terms" button on each step: the agent re-explains from a concept in the profile.
- An agent-written "why the path changed" note on each new version.
- The last good annotation is cached per path version and shown stale-but-labelled when a later call fails.

### Could
- Profile lint ("React expert but no TS generics, verify?").
- 5-question placement quiz.
- Compiler-error prediction questions.
- Circuit breaker.
- Readiness score.
- htmx (vendored static file) for partial swaps.

### Won't (this time)
- Accounts or auth.
- Leptos hydration.
- A tool-using agent loop: one structured-output call per action instead.
- Spaced repetition.
- Analytics.
- More than one seeded persona plus one created.
- Any TypeScript or client build step.

## 4. Architecture sketch

**Crates:** axum (on tokio), askama (templates checked at compile time), sqlx with SQLite (compile-time checked queries, migrations), serde and serde_json, reqwest, thiserror, tokio.

**Modules.** The domain types carry no web concerns. The pure core is unit-tested.

| Module | Responsibility |
|---|---|
| `graph` | Load `skills.json` once with serde into `Arc<SkillGraph>` in axum state; graft the Rust node; parents and neighbours; newtype `SkillId` |
| `profile` | Profile, claimed skills (level, years, optional "how I know"), goal; SQLite repo |
| `gap` | Pure gap computation (goal + ancestors - known), user add/remove, GapKind from the transfer table, head-start count |
| `path` | Topological ordering, steps, `PathVersion`, rebase diff between versions |
| `progress` | Evidence log, derived `StepState` per version, next step |
| `agent` | `Tutor` trait, `OfflineTutor`, `ClaudeTutor`, `AgentError`, fault injection, validation, cache |
| `web` | axum routes, askama templates, form handlers, mapping errors to degraded view states |

**Storage:** a single SQLite file with three tables: `profiles` (skills as JSON), `path_versions` and `evidence`.

**Key enums**
```rust
enum Goal { Role(String), Project(String), Stack(SkillId) }
enum GapKind { Transfers, FalseFriend, New }
enum StepState { Todo, Done(Evidence), Skipped(Reason), Dropped }
```

**Tutor**
- The trait has async methods `annotate(path, profile)` and `grade(step, answer)`. Each returns typed structs parsed through serde.
- `OfflineTutor` builds deterministic notes from the transfer table. It drives tests and is the fallback.
- `ClaudeTutor` makes one structured-output HTTP call per action, wrapped in `tokio::time::timeout`.

**Errors:** a thiserror `AgentError { Timeout, RateLimited, BadJson, Upstream }`. The web layer maps each variant to a labelled degraded state and never returns a 500 page. Code style: `Result` and `?` everywhere, no `unwrap` outside tests, clippy clean.

**Fault injection:** `AGENT_FAULT=timeout|badjson` (env var, query param optional). It forces the failure path so the demo can show it on demand.

**Secrets:**
- `ANTHROPIC_API_KEY` is read from the environment at startup only, and is never stored, logged or persisted.
- When the key is absent, the app starts in offline graph-only mode.

## 5. Agent feature and failure modes

What the LLM adds over the baseline:
- reads free-text evidence
- writes personalised "why this differs for you" notes
- grades open answers
- (Should) proposes skills from pasted text and explains the path diff

The demo shows the same step with the agent off, then on.

| Failure | Behaviour |
|---|---|
| No API key | Starts in offline mode. Graph and transfer-table annotations, badge `graph`. A first-class mode, not an error. |
| Timeout | A tokio timeout fires. The graph-only path renders immediately with the visible state "agent offline, showing the graph path". |
| Malformed JSON | Retry once with a repair prompt, then fall back to the deterministic annotation. |
| Unknown skill id in the output | Every id is validated against `SkillGraph`. Unknown ids become "suggested additions" the user must accept. They are never silently added. |
| Rate limited / upstream error | Same degraded state as a timeout. Shows the cached last-good annotation if present (badge `cache`, labelled stale). |
| Grading fails during a progress check | The answer is stored as "pending review" and never lost. A retry button re-grades it later. |
| Demo on demand | `AGENT_FAULT=timeout` or `AGENT_FAULT=badjson` triggers the rows above. |

## 6. Documentation and submission deliverables

1. **`README.md` rewritten as the product README.** It replaces the challenge brief. Sections, in order:
   - One-line pitch.
   - Stack: Rust, with axum, askama, sqlx/SQLite, reqwest, tokio.
   - Run locally:
     - `cargo run` with zero secrets runs offline.
     - The port to open.
     - Env vars: `ANTHROPIC_API_KEY` (optional, turns the agent on), `AGENT_FAULT=timeout|badjson`, and the DB path if configurable.
   - Five capabilities table that mirrors the judges' table. Each row gives the route and the module that implements it.
   - Agent feature and failure modes (the table from section 5, condensed) plus fault injection.
   - Tests: `cargo test` and `cargo clippy`, and which pure modules are covered.
   - Repo layout.
   - Links: `.worklog/README.md`, demo video, `docs/CHALLENGE.md`, `AGENTS.md`.
2. **`docs/CHALLENGE.md`:** the original challenge brief, preserved verbatim and linked from `README.md` and `AGENTS.md`.
3. **`.worklog/README.md`:**
   - Fill "About your build": Rust; web UI (server-rendered); Claude Code with Opus 5.5; Claude via HTTP; extensions = the Shoulds built.
   - Log D1..D6 using the template fields. Each entry is committed in the same commit as the first code that carries it out, never written at the end.
   - Each carrying commit ends with a `Decision: Dn` trailer.
   - Delete the example block before submitting.
   - Keep the file under 200 lines.
   - Decisions to log:
     - D1 Rust + axum server-rendered UI
     - D2 Graph-first deterministic planner, LLM as enrichment
     - D3 Rust node grafted onto the skill graph at load time
     - D4 Tutor trait with offline fallback and fault injection
     - D5 SQLite via sqlx
     - D6 Versioned path with rebase diff and derived progress
4. **`AGENTS.md`:** the module layout, idioms (no `unwrap` outside tests, thiserror, `?`, newtype ids, clippy clean), how to run and test, and a link to `docs/CHALLENGE.md`.
5. **`docs/demo-script.md`:** a 3-minute storyboard that follows the persona journey in section 2: profile, gaps add/remove, path, progress plus rebase, agent on, then `AGENT_FAULT` off. Timestamps per beat.
6. **Pre-submit checklist** (in README or docs): run `git log --grep="Decision: Dn" --oneline` for each D1..D6, and `git log --oneline -- .worklog/README.md` to confirm the log grew over time.
7. **Agent files:** submit `.claude/` and the `_bmad` config.
8. **Scrub:** remove local paths, emails and account IDs from session logs.
9. **No secrets:** none in the repo, logs or DB. No `.env` is committed.
10. **Cargo.toml metadata:** description, license, rust-version.
11. **Git history:** no squash, rebase or force-push.

## 7. Build order

1. Domain types and `graph` (load + Rust graft), then `gap`. Pure code with unit tests. Commit D1, D2 and D3 to the worklog alongside it.
2. SQLite profile storage via sqlx migrations (D5).
3. `path`: topological ordering, steps from the transfer table, versions and the rebase diff. Then `progress`, derived from evidence (D6).
4. axum and askama pages: home (next step), profile, gaps, path/map, version diff. Mobile-friendly plain forms.
5. `Tutor` trait with `OfflineTutor`. All five capabilities now work with no LLM (D4).
6. `ClaudeTutor`: timeout, repair-retry, id validation, pending-review grading, source badges, `AGENT_FAULT`.
7. Docs: README rewrite, `docs/CHALLENGE.md`, `AGENTS.md`, worklog About section filled and entries verified.
8. Shoulds, in order of demo value, only if time remains.
9. `docs/demo-script.md`, log scrub, record the video, submit before 09:00 CET.

## 8. Open questions

- Which Claude model id and request shape should `ClaudeTutor` use? Check the current API reference before coding.
- What level threshold counts a claimed skill as "known" for gap subtraction, for example 3 or above?
- Which edges connect the grafted Rust node to existing graph nodes (C++, Golang, others), and which transfer-table concepts map onto graph nodes versus staying finer-grained than the graph?
- htmx (Could) vs pure full-page forms: decide at step 4 based on time left.
