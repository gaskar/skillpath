---
id: 4
type: story
title: "The Tutor personalises and grades through Claude and degrades cleanly"
parent: epic-skillpath
covers: [REQ-21, REQ-22, REQ-23, REQ-24, REQ-25, REQ-26, REQ-27, REQ-28, REQ-29, REQ-49]
okrs: []
invariants: [INV-1, INV-2, INV-3, INV-4, INV-8, INV-9, INV-10]
context: [_bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, _bmad-output/ux-mockups-v2/EXPERIENCE.md, _bmad-output/ux-mockups-v2/mockups/06-step-check.html, _bmad-output/ux-mockups-v2/mockups/07-chat-states.html, .worklog/README.md, README.md]
after: [3]
refined: true
hitl: true
risk: high
---

# The Tutor personalises and grades through Claude and degrades cleanly

## Description

This is the riskiest path in the build: `ClaudeTutor` behind the existing `Tutor` trait, calling the Claude Messages API over reqwest with a hand-written bounded loop of read-only tools that ends in one structured `TutorReply` (answer, quiz or proposal). With a key, steps get personal notes and open answers get graded, badged `agent`; every failure, real or forced with `AGENT_FAULT`, falls back to a labelled graph or cache answer. A person exports `ANTHROPIC_API_KEY` in their shell for the live check. Carries worklog decision D4 (trailer; entry logged in story 3, updated here with the loop and the spike result).

## Requirements

- **REQ-49 — Free-text goals:** WHILE the agent is on, WHEN a user enters a Role or Project goal, the Tutor shall propose graph skill ids to confirm.
- **REQ-49 — Goal id check:** skillpath shall drop proposed goal skill ids absent from the graph before showing them.
- **REQ-21 — Personal notes:** WHILE the agent is on, the Tutor shall write a "why this differs for you" note on each path step.
- **REQ-21 — Agent badge:** skillpath shall label each `ClaudeTutor` note `source: agent`.
- **REQ-22 — Open-answer grading:** WHILE the agent is on, the Tutor shall grade a free-text answer to a step check.
- **REQ-23 — Round limit:** The Tutor shall stop calling tools after 4 rounds in one turn.
- **REQ-23 — Structured reply:** The Tutor shall end each turn with one reply parsed as an answer, a quiz or a path-edit proposal.
- **REQ-23 — Read-only tools:** The Tutor shall offer the model only the read-only tools listed in EXPERIENCE.md Agent loop and tools.
- **REQ-23 — Round timeout:** The Tutor shall apply a timeout to each tool round within the 20 s turn budget.
- **REQ-23 — Pre-fetch fallback:** IF a tool round fails, THEN the Tutor shall pre-fetch the tool results for the intent.
- **REQ-23 — Single-call fallback:** IF a tool round fails, THEN the Tutor shall make one structured call with the pre-fetched results.
- **REQ-24 — Agent status:** WHILE the agent is offline or degraded, skillpath shall show an "Agent offline" chip in story 7's top-bar chip slot.
- **REQ-24 — Timeout fallback:** IF the agent does not answer within 20 s, THEN skillpath shall show the graph answer with an "Agent offline" notice.
- **REQ-25 — Bad JSON repair:** IF an agent reply is malformed, THEN the Tutor shall retry once with a repair prompt.
- **REQ-25 — Bad JSON fallback:** IF the repaired reply is still malformed, THEN skillpath shall show the graph answer with the could-not-read notice.
- **REQ-26 — Unknown skill ids:** IF agent output names a skill id absent from the graph, THEN skillpath shall flag it "Not in the skill graph." and leave it unchecked.
- **REQ-26 — No silent add:** IF agent output names an unknown skill id, THEN skillpath shall leave the profile and gaps unchanged.
- **REQ-27 — Stale cache:** IF the agent is rate limited or upstream fails, THEN skillpath shall show the last good answer labelled `cache` with its path version and age.
- **REQ-27 — No cache:** IF no cached answer exists on such a failure, THEN skillpath shall show the graph answer with the "Agent offline" notice.
- **REQ-28 — Pending review:** IF grading fails, THEN skillpath shall store the answer as pending review.
- **REQ-28 — Retry button:** IF grading fails, THEN skillpath shall show a retry-grading button.
- **REQ-28 — Step still done:** IF grading of the explanation fails, THEN skillpath shall count the step done from its multiple-choice grade.
- **REQ-28 — Retry grading:** WHEN Sam presses retry grading, the Tutor shall grade the stored answer again.
- **REQ-29 — Fault injection:** WHEN `AGENT_FAULT` is `timeout`, the Tutor shall raise the timeout failure without calling the API.
- **REQ-29 — Bad JSON injection:** WHEN `AGENT_FAULT` is `badjson`, the Tutor shall raise the malformed-reply failure path.
- **D1 — Server only:** `ClaudeTutor` and its reqwest client shall compile under the `ssr` feature, never into the WASM bundle.
- **REQ-22 — Grade form:** The open-answer grade and retry grading shall run through server functions behind `ActionForm`s that work with JavaScript off.
- **INV-10 — Clippy both targets:** `cargo clippy` shall report no warnings with `--features ssr` and with `--features hydrate --target wasm32-unknown-unknown`.
- **INV-3 — Key read once:** skillpath shall read `ANTHROPIC_API_KEY` only at startup.
- **INV-3 — Key never written:** skillpath shall never write `ANTHROPIC_API_KEY` to logs, the database or pages.
- **INV-4 — No error page:** IF any agent call fails, THEN skillpath shall render the page with a labelled degraded state.
- **INV-9 — Worklog update:** The story's commit shall update the D4 entry with the loop and spike outcome, with a `Decision: D4` trailer.
- **INV-8 — README agent section:** The story's commit shall make the README agent feature and failure-mode table match shipped behaviour.
- **INV-8 — README markers:** The story's commit shall remove the *(planned)* markers for the agent feature.

## Invariants & Boundaries

- Binding invariants: `INV-1` (agent never writes state), `INV-2` (planner owns the path), `INV-3` (no secrets), `INV-4` (no error page on agent failure), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: offline behaviour from story 3 when no key is set; story 7's app shell and `ui` module (extend, do not fork).
- Out: the chat panel, SSE streaming, proposal cards, slash commands (story 5).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-23 | Scripted fake model asking for tools 6 times | Loop stops after 4 rounds; one reply returned | Unit test |
| REQ-23 | Scripted fake model returning a proposal | Reply parses as a proposal; no state written | Unit test |
| REQ-21, REQ-22 | Live key, Sam's next step, an open answer | Note badged `agent`; grade shown | Manual (person supplies key) |
| REQ-49 | Live key, Project goal "Rust web API with axum" | Proposed skill ids, all present in the graph, shown for confirmation; confirming updates the gaps | Manual (person supplies key); unit test with a scripted fake model for the id check |
| REQ-24, REQ-29 | `AGENT_FAULT=timeout` | Graph note, "Agent offline" notice, no error page | Integration test |
| REQ-25, REQ-29 | `AGENT_FAULT=badjson` | One repair retry, then graph note with the could-not-read line | Integration test |
| REQ-26 | Fake reply with an unknown skill id | Shown as unchecked suggested addition; profile unchanged | Unit test |
| REQ-27 | Upstream 429 after one good note | Cached note badged `cache` with path version and age | Integration test |
| REQ-28 | Grading fails | Answer stored pending review; retry grades it | Integration test |
| INV-8 | `grep -n "(planned)" README.md` | No marker left on the agent feature or failure table | CLI |
| INV-3 | `grep` logs and the database for the key value | No match | CLI |
| INV-10, D1 server only | Both clippy commands | No warnings; the hydrate build has no reqwest or `ClaudeTutor` | CLI |
| REQ-28 | JavaScript off; press Retry grading | Grade re-runs through the form post and redirect | Integration test |

Handoff: story 5 renders this loop's tool rows, replies and proposals in the chat panel, including `graph_search` and `dry_run`.

Verify: with a key, a step shows an `agent` note; restart with `AGENT_FAULT=timeout`, then `AGENT_FAULT=badjson`, and the same step shows the labelled graph fallback while a failed open-answer grade shows pending review with Retry.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- decision — _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, section Decision
- architecture — _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, sections Spike and verification (H1-H4) and Revision 2: agentic chat (H5)
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#agent-loop-and-tools, _bmad-output/ux-mockups-v2/EXPERIENCE.md#state-patterns
- design — _bmad-output/ux-mockups-v2/mockups/06-step-check.html, _bmad-output/ux-mockups-v2/mockups/07-chat-states.html

## Notes

- Decision: 2026-12-08: no plan checkpoint; the user wants no approval stops in the overnight build, so the high-risk extra check below carries the risk (user; recorded in replan 2026-12-09).
- Decision: 2026-12-09: re-sliced for the Leptos frontend: grade and retry forms are server functions behind `ActionForm`s; `ClaudeTutor` lives behind the `ssr` feature (replan).
- High-risk extra check: before the web wiring, run the tech evaluation's spike (H1-H5) against the real API; if H5 fails in 60 minutes, ship the single-call fallback and do not switch to rig-core.
- Person step: export `ANTHROPIC_API_KEY` in the shell for the live check; never put it in a file.
- Open question: which Claude model id and Messages API request shape (tool use, structured output)? Verify against the current Claude API docs at build time and record the answer in the D4 entry.
- Decision: 2026-12-09: if story 7's 01:30 CET gate fails, this story reverts to its 2026-12-08 askama wording in git history (replan).
- Story 3's check result card (src/web/check.rs latest) re-calls Tutor::grade on every view; the evidence row stores only outcome, choice and note. Before ClaudeTutor sits behind the trait, store the grade feedback and its source on the evidence row (new insert-only migration) and render from it.
- Orchestrator 2026-12-09 overnight: the user is away until morning and no ANTHROPIC_API_KEY is available. Do not wait for one. Build ClaudeTutor fully, verify it with a scripted fake model (tool rounds, timeout, bad JSON with repair retry, rate limit and upstream errors, unknown ids, pending review), and verify the AGENT_FAULT paths in the browser. Record the live-key check as 'not run: no key overnight, user to try in the morning' in the plan and README. Check the current Claude Messages API reference for the model id and request shape before coding. Single target dir only (disk budget); browser checks on port 3100. Decide everything yourself; use bmad-party-mode for real disagreements.
