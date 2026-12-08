---
type: epic
title: "skillpath: a differences course from TypeScript to Rust"
okrs: [OKR-1]
invariants: [INV-1, INV-2, INV-3, INV-4, INV-5, INV-6, INV-7, INV-8, INV-9, INV-10]
sources:
  - _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - docs/CHALLENGE.md
companions:
  - _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
  - _bmad-output/ux-mockups-v2/DESIGN.md
  - _bmad-output/ux-mockups-v2/ux-quick-skillpath-v2.md
  - _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md
after: []
refined: true
risk: high
---

# skillpath: a differences course from TypeScript to Rust

## Description

skillpath is a Rust web app for the "Go beyond your stack" hackathon, with a Leptos 0.8 frontend rendered on the server and hydrated in WASM. It plans a learning path as the difference between what a TypeScript developer knows and the goal Rust. A deterministic planner over `skills.json` and a hand-written transfer table produces gaps and an ordered, versioned path. The Tutor (an agent with a bounded read-only tool loop) personalises notes, grades answers and proposes path edits that apply only on accept. Everything works offline first. Intent: [brainstorm-agentic-learning-path.md](../brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md).

## Outcome

A judge watching a demo of 3 minutes or less sees all five core capabilities work, offline and with the agent, including the agent's failure paths, before Wed 9 Dec 09:00 CET.

## OKRs

| ID | Measure | Baseline | Passable | Good | Excellent | How Measured | Owning Stories |
| --- | --- | --- | --- | --- | --- | --- | --- |
| OKR-1 | Core capabilities shown working in the demo video of 3 minutes or less | 0 of 5 | 5 of 5 | 5 of 5 plus the timeout and bad-JSON fallbacks on screen | Good plus at least one extension on screen | Dry run of `docs/demo-script.md` before recording | 6 |

## Invariants

- **INV-1 — Agent never writes state:** The Tutor shall change the profile, gaps, goal or path only through a form post the user accepts.
- **INV-2 — Planner owns the path:** skillpath shall derive every gap and path step from the skill graph and transfer table, never from agent output.
- **INV-3 — No secrets:** skillpath shall never store, log or persist `ANTHROPIC_API_KEY`.
- **INV-4 — No error page on agent failure:** IF any agent call fails, THEN skillpath shall render a labelled degraded state instead of an error page.
- **INV-5 — Offline baseline:** skillpath shall run all five core capabilities with no API key and with JavaScript off.
- **INV-6 — Graph file untouched:** skillpath shall never modify `skills.json`.
- **INV-7 — Versions append-only:** skillpath shall record every path change as a new path version, never rewriting an earlier version.
- **INV-8 — README current:** Each story shall update `README.md` for what it ships, removing the matching *(planned)* markers.
- **INV-9 — Decision trail:** Each story shall log its first-carried `Dn` entry in `.worklog/README.md` in that code's commit, tagged `Decision: Dn`.
- **INV-10 — Idiomatic Rust:** skillpath source shall pass `cargo clippy -- -D warnings` with no `unwrap` outside tests.

## Requirements

Profile

- **REQ-01 — Seeded persona:** WHEN skillpath starts on an empty database, skillpath shall seed one TypeScript-developer profile with goal Stack: Rust.
- **REQ-02 — Profile storage:** WHEN a user saves a profile, skillpath shall store each skill's level 1-5, years, optional note and the goal.
- **REQ-03 — Goal kinds:** skillpath shall accept a goal of kind Role, Project or Stack.
- **REQ-04 — Profile validation:** IF a profile field is invalid, THEN skillpath shall show the message under the field and keep the entered values.

Gap analysis

- **REQ-05 — Rust graft:** WHEN skillpath loads `skills.json`, skillpath shall add a Rust node to the in-memory graph.
- **REQ-06 — Gap set:** WHEN a goal is set, skillpath shall list as gaps the goal node and its ancestors minus the profile's known skills.
- **REQ-07 — Head start:** WHEN the gaps page renders, skillpath shall show the count of path concepts already covered before the gap list.
- **REQ-08 — Gap edits:** WHEN a user adds or removes a gap, skillpath shall create a new path version.

Learning path

- **REQ-09 — Prerequisite order:** WHEN a path version is created, skillpath shall order its steps so each prerequisite precedes its dependents.
- **REQ-10 — Step content:** skillpath shall show for each step a title, known anchor, difference, GapKind badge, check question, cited graph nodes and reference link.
- **REQ-11 — Transfer table:** skillpath shall read GapKind, anchors and TypeScript/Rust snippet pairs from a hand-written transfer table of about 15 concepts.
- **REQ-12 — Known step skipped:** WHEN a step's concept is already known, skillpath shall mark the step skipped with a reason naming the known skill.

Progress check

- **REQ-13 — Check grading:** WHEN a user answers a multiple-choice check, skillpath shall grade the answer from the transfer table.
- **REQ-14 — Evidence log:** WHEN a user answers a check, skillpath shall append the answer to the evidence log.
- **REQ-15 — Derived progress:** WHEN a page renders, skillpath shall compute each step's state from the evidence log.
- **REQ-16 — Next step:** WHEN the home screen renders, skillpath shall show the first step that is neither done nor skipped.
- **REQ-17 — Rebase diff:** WHEN a user opens a version comparison, skillpath shall show kept, dropped and inserted steps between the two versions.
- **REQ-18 — Progress carry-over:** WHEN a new path version is created, skillpath shall keep completed steps done in the new version.

Agent feature

- **REQ-19 — Offline mode:** IF `ANTHROPIC_API_KEY` is absent at startup, THEN skillpath shall run in offline mode without showing an error.
- **REQ-20 — Source badge:** skillpath shall label every generated block with its source: `graph`, `agent` or `cache`.
- **REQ-21 — Personal notes:** WHILE the agent is on, the Tutor shall write a "why this differs for you" note per path step.
- **REQ-22 — Open-answer grading:** WHILE the agent is on, the Tutor shall grade free-text answers to step checks.
- **REQ-23 — Bounded loop:** The Tutor shall end each agent turn within 4 read-only tool rounds with one structured reply.
- **REQ-24 — Timeout fallback:** IF the agent does not answer within 20 s, THEN skillpath shall show the graph answer with an "Agent offline" notice.
- **REQ-25 — Bad JSON repair:** IF an agent reply is malformed, THEN the Tutor shall retry once with a repair prompt before using the graph answer.
- **REQ-26 — Unknown skill ids:** IF agent output names a skill id absent from the graph, THEN skillpath shall show it as an unchecked suggested addition.
- **REQ-27 — Rate limit and upstream errors:** IF the agent is rate limited or upstream fails, THEN skillpath shall show the last good answer labelled stale.
- **REQ-28 — Pending review:** IF grading fails, THEN skillpath shall store the answer as pending review with a retry-grading button.
- **REQ-29 — Fault injection:** WHEN `AGENT_FAULT` is `timeout` or `badjson`, the Tutor shall take the matching failure path.

Tutor chat

- **REQ-30 — Context chip:** WHEN a user sends a Tutor message, skillpath shall attach the selected step, gap or version as context.
- **REQ-31 — Streaming:** WHILE the agent replies, skillpath shall stream reply text and tool rows into the thread.
- **REQ-32 — Proposal preview:** WHEN the Tutor proposes a path edit, skillpath shall show a dry-run diff card before anything changes.
- **REQ-33 — Accept:** WHEN a user accepts a proposal, skillpath shall create a new path version and add a version event to the thread.
- **REQ-34 — Reject:** WHEN a user rejects a proposal, skillpath shall record the rejection and leave the path unchanged.
- **REQ-35 — Out-of-date proposal:** IF the path changed after a proposal was made, THEN skillpath shall mark the card out of date with a re-check.
- **REQ-36 — Slash commands:** WHEN a user sends a listed slash command, skillpath shall run it without the agent.
- **REQ-37 — Command menu:** WHEN a user presses Cmd+K or opens `/palette`, skillpath shall list the Ask row, matching commands and go-to results.
- **REQ-38 — Memory:** The Tutor shall send the last 6 thread items with each agent turn.
- **REQ-39 — Thread persistence:** skillpath shall keep one Tutor thread per profile across restarts.
- **REQ-40 — Quiz before skip:** WHEN a user asks to skip a step, the Tutor shall ask one quiz question before proposing its removal.
- **REQ-41 — Change note:** WHEN a proposal creates a path version, skillpath shall show a "why the path changed" note on the version diff.

Submission

- **REQ-42 (OKR-1) — Demo script:** The repository shall contain `docs/demo-script.md`, a timestamped 3-minute storyboard of the persona journey.
- **REQ-43 — Agent guide:** The repository shall contain `AGENTS.md` with module layout, idioms, run and test commands and a link to `docs/CHALLENGE.md`.
- **REQ-44 — Log scrub:** IF submitted session logs contain local paths, emails or account IDs, THEN the submitter shall remove them before submission.
- **REQ-45 — Worklog final:** The decision log shall hold a filled About section and D1-D6, with the example deleted, under 200 lines.
- **REQ-46 — Crate metadata:** `Cargo.toml` shall declare `description`, `license` and `rust-version`.
- **REQ-47 — Decision trace:** WHEN pre-submit checks run, `git log --grep` shall list at least one commit for each of D1-D6.
- **REQ-48 — Responsive layout:** skillpath screens shall show no horizontal overflow at 1440 px and 390 px viewport widths.
- **REQ-49 — Free-text goals:** WHILE the agent is on, WHEN a user enters a Role or Project goal, the Tutor shall propose graph skill ids to confirm.

## Story Coverage Matrix

| Story | Chunky Vertical Slice | Requirements Covered | Binding Invariants | OKRs Moved |
| --- | --- | --- | --- | --- |
| **1** | Planner core: graph + Rust graft, transfer table, gaps, ordered path, versions, diff, derived progress, unit-tested | REQ-05, REQ-06, REQ-09, REQ-11, REQ-12, REQ-15, REQ-17 (core), REQ-18 | INV-2, INV-6, INV-7, INV-8, INV-9, INV-10 | |
| **2** | Sam keeps a profile and edits gaps in the browser on SQLite (built backend-only; styling and REQ-48 moved to 7) | REQ-01, REQ-02, REQ-03, REQ-04, REQ-07, REQ-08, REQ-19, REQ-48 | INV-3, INV-5, INV-8, INV-9, INV-10 | |
| **7** | Profile and gaps ported to Leptos SSR + hydration in the shadcn look, app shell, toolchain setup, 01:30 CET fallback gate | REQ-01, REQ-02, REQ-03, REQ-04, REQ-07, REQ-08, REQ-19, REQ-48 | INV-3, INV-5, INV-8, INV-9, INV-10 | |
| **3** | Sam follows the path, checks steps and compares versions offline with OfflineTutor | REQ-10, REQ-13, REQ-14, REQ-16, REQ-17, REQ-20, REQ-48 | INV-2, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10 | |
| **4** | ClaudeTutor with the bounded tool loop and every failure path | REQ-21 - REQ-29, REQ-49 | INV-1, INV-2, INV-3, INV-4, INV-8, INV-9, INV-10 | |
| **5** | Tutor chat panel: streaming, proposals, slash commands, Cmd+K | REQ-30 - REQ-41, REQ-48 | INV-1, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10 | |
| **6** | Docs and submission package | REQ-42 - REQ-47 | INV-3, INV-8, INV-9 | OKR-1 |

## Done when

- `cargo test --features ssr`, `cargo clippy --all-targets --features ssr -- -D warnings` and `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` pass on a clean checkout (INV-10).
- `cargo leptos serve` with no environment variables shows all five capabilities working with JavaScript off (INV-5).
- With a key set, the Tutor answers a step question with tool rows and the `agent` badge; `AGENT_FAULT=timeout` and `AGENT_FAULT=badjson` show labelled graph fallbacks (INV-4).
- A dry run of `docs/demo-script.md` shows 5 of 5 capabilities in 3 minutes or less (OKR-1).
- `git log --grep="Decision: Dn"` lists commits for each of D1-D6, and the worklog is under 200 lines with the example removed (INV-9).
- The person submits on the challenge page before Wed 9 Dec 09:00 CET.

## Boundaries

- Non-goal: accounts or auth; spaced repetition; analytics; Leptos islands or 0.9 pre-releases; any TypeScript or JavaScript build step (the WASM bundle is built from Rust by cargo-leptos).
- Non-goal: more than one seeded persona plus one created profile.
- Non-goal: hosted course content; steps link to The Book or Rust by Example.
- Parked (user decision 2026-12-08, 8 h budget): Tutor Stop button, rate-limit send queue ("sends again at {t}"), "Not sent" bubble, and "Restore v{n-1}" on accepted proposals (EXPERIENCE.md State Patterns).
- Parked: accepting an unknown skill id as a suggested addition (goes with profile proposals below); story 4 only flags it.
- Parked: skill proposals from a pasted package.json or CV (`/evidence` profile proposals), profile lint, placement quiz, compiler-error questions, circuit breaker, readiness score; build only if time remains after story 6's script is drafted.

## References

- intent — _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md, sections 3-7
- rules — docs/CHALLENGE.md, sections The five core capabilities, Submission checklist
- architecture — _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, section Revision 2: agentic chat (D4)
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md (wins on conflict), _bmad-output/ux-mockups-v2/DESIGN.md
- design — _bmad-output/ux-mockups-v2/ux-quick-skillpath-v2.md, section Architecture impact
- decision — _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md (revised D1; wins over the 2026-12-08 D1 wording)
- template — .worklog/README.md, section Linking decisions to your git history

## Notes

- Decision: 2026-12-08: one standalone epic with stories, not an initiative, because this is a single overnight hackathon build by one person (user).
- Decision: 2026-12-08: no John/PRD and no further Sally/Winston runs; discovery is settled by the intent doc, tech evaluation D4 Revision 2 and UX v2 (user).
- Decision: 2026-12-08: brainstorm, tech-evaluation and UX folders stay where they are and are cited in place (user).
- Source conflict: intent section 3 Won't lists "a tool-using agent loop"; tech evaluation Revision 2 and UX v2 require a bounded tool loop.
- Decision: 2026-12-08: the bounded tool loop of D4 Revision 2 wins, with the single-call fallback if the time box runs out (user brief).
- Source conflict: the intent says mobile-friendly and htmx is a Could; UX v2 is desktop-first with vendored htmx and SSE.
- Decision: 2026-12-08: UX v2 wins: desktop-first at 1440 x 900, responsive to 390 px, vendored htmx + SSE (user brief). (htmx part superseded 2026-12-09 by Leptos; SSE kept.)
- Decision: 2026-12-08: Cmd+K palette and slash commands ship in story 5, settling UX v2's open question on Cmd K (user brief).
- Decision: 2026-12-08: every story updates `README.md` for what it ships and logs its Dn entries in its first carrying commit (standing user rule).
- Decision: 2026-12-08: worklog decisions D1-D6 as named in the intent, with D1 widened to the shadcn look via askama + Tailwind standalone CLI and D4 per the tech evaluation (user brief). (D1 superseded 2026-12-09 by the decision record.)
- Decision: 2026-12-08: slicing: six stories in the intent's build order; the ClaudeTutor loop stays at story 4 behind the offline baseline, guarded by a plan checkpoint and the single-call fallback (Sofia, pending user approval).
- Decision: 2026-12-08: slicing: D1 is logged with story 2, the first commit with axum and askama code, not with the pure core (Sofia, pending user approval). (Superseded 2026-12-09: D1 is logged with story 7.)
- Assumption: a claimed skill counts as known for gap subtraction at level 3 or above (intent suggestion).
- Assumption: the grafted Rust node is a root with no parent (intent: "new root"); Rust path concepts come from the transfer table, not graph ancestors.
- Open question: which edges or relations connect the grafted Rust node to C++ and Golang, and which transfer-table concepts map onto graph nodes? Owner: build, story 1. Non-blocking.
- Open question: which Claude model id and Messages API request shape? Verify against the current Claude API docs at build time. Owner: build, story 4. Non-blocking.
- Decision (2026-12-08, user): Role and Project goals are free text; with the agent on, the Tutor maps the text to graph skill ids, validated against the graph and confirmed by the user (REQ-49, story 4); offline, the user picks skills from the graph search (story 2).
- Decision (2026-12-08, user): park the UX v2 states Stop, rate-limit send queue, "Not sent" bubble and "Restore v{n-1}"; they may return as extensions if time remains.
- Decision (2026-12-09, user): the frontend moves from server-rendered axum + askama + htmx to Leptos 0.8 SSR with hydration on axum via cargo-leptos, per the accepted decision record; React and Angular were rejected under the challenge stack rule. This supersedes the 2026-12-08 D1 wording and the htmx half of the UX v2 decision; the axum SSE route for Tutor streaming stays.
- Decision (2026-12-09, user): INV-5 stays as written: pages render on the server and every `ActionForm` posts as a plain form with JavaScript off; the WASM bundle is progressive enhancement only.
- Decision (2026-12-09, user): the run command becomes `cargo leptos serve`, after `rustup target add wasm32-unknown-unknown` and `cargo install cargo-leptos --locked --version 0.3.13`; "runs with plain `cargo run`" is dropped.
- Decision (2026-12-09, user): fallback gate at 01:30 CET: the cargo-leptos build serves `/profile` from the shared `Db` and one `ActionForm` works with JavaScript off and on. IF it fails, THEN story 7 styles the askama pages, D1 is logged in its original form, stories 3 to 5 revert to their 2026-12-08 wording, and the record is noted as rejected in the worklog's Looking back.
- Decision (2026-12-09, user): story 2 was committed backend-only (422454f); its styling, REQ-48 width check, D1 entry and review move to new story 7, ordered before story 3. D1 is logged with the first Leptos commit.
- Decision (2026-12-09, user): no approval stops: `plan_checkpoint = false` on stories 4 and 7 (decided 2026-12-08); story 4 stays hitl for the live key check.
- Decision (2026-12-09, replan): stories 3, 4 and 5 re-sliced in place: Leptos routes, server functions and `ActionForm`s replace askama templates and form routes; story 5 keeps the axum SSE route read by a hydrated `EventSource` component.
