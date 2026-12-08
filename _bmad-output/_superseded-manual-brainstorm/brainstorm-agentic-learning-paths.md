---
type: intent
source: ideas.md (BMAD brainstorming, autonomous, 2026-12-08)
challenge: Go beyond your stack (README.md)
stack: Rust
deadline: Wed 9 Dec 09:00 CET
---

# skillpath: intent

## Product intent

skillpath is a sat-nav for skills: a Rust web app (axum, server-rendered) that knows where the learner is, what they
already know from their home stack, and the next turn toward their goal. A deterministic planner
over `skills.json` (parent_id = prerequisite) is the floor and makes every capability work
offline; the LLM only enriches (goal parsing, bridge notes, done-check grading). When the goal or
gaps change, the path reroutes: completed steps are kept and only the remaining route is
recomputed. Output speaks like the learner's tools (compiler-style diagnostics, diffs). Failure
handling is a feature, not a fallback.

## Target user and example journey

- User: any developer moving to an unfamiliar stack; any goal expressible in `skills.json`
  (role, project or stack). Product is generic; home-stack diff is the differentiator.
- Journey (TypeScript dev, goal "backend dev with Go"):
  1. `profile`: adds skills with level 1-5, years, evidence note; home stack TypeScript.
  2. `goal "backend dev with Go"`: LLM maps text to skill IDs, validated, shown for confirmation.
  3. `gaps`: missing skills plus missing ancestors, tagged blocker/core/nice; user adds/removes.
  4. `path`: topological order; each step has why, done-when, bridge note from TypeScript.
  5. `done <step>` with proof: agent grades proof against done-when, shows verdict reason.
  6. `next`: "you are here, next turn" card, not the full list.
  7. Goal or gap change -> `reroute`: kept/dropped/added diff, completed steps preserved.

## Core capabilities -> chosen behaviour

| Capability | Chosen behaviour |
|---|---|
| Skill profile | Skills with level 1-5, years, evidence note; goal as role, project or stack; home stack recorded |
| Gap analysis | Goal skills minus profile, plus missing ancestors via parent_id; tagged blocker/core/nice; add/remove supported; warn when removing a prerequisite (show steps that lose their foundation) |
| Learning path | Topological sort of gaps; step = skill, why (which goal needs it), done-when, bridge note (LLM) or generic note (fallback) |
| Progress check | `done`/`next`/`status`; reroute on goal or gap change shows kept/dropped/added diff and keeps completed steps |
| Agent feature | Free-text goal intake, home-stack bridge notes, proof grading against done-when; every output labeled by source; works degraded |

Web app screens (axum + askama templates + htmx, all Rust; no TypeScript frontend so the entry stays in the assigned stack): Next turn (home), Profile and goal, Gaps, Route, Progress/reroute, offline banner. Mockups: https://claude.ai/artifact/KMG341r4zCZNXS9Mjmttxi. Multi-user via a simple profile picker, no auth.

## Agent feature and failure handling

- `trait LlmClient` with three impls, selected by `SKILLPATH_LLM=real|fixture|broken` (env/config):
  - Real: one provider via reqwest + serde.
  - Fixture: recorded responses; deterministic demo and tests.
  - Broken: always fails; demo flag to show failure handling live in the video.
- Every agent output carries a source label (`llm` or `fallback`) and, when degraded, a visible
  reason.
- Validation (LLM output is untrusted):
  - Every skill ID checked against `skills.json`; unknowns dropped or fuzzy-matched.
  - Typed serde parse; one repair retry; then fallback.
  - Prerequisite cycles proposed by LLM rejected; graph order used.
  - Goal text passed as data in a structured prompt; output validated against schema (injection).
- Transport: bounded retry with backoff on timeout/429, then fallback; a request never hangs.
- Missing API key: start in offline mode with a clear banner; all five capabilities still work.
- Fallbacks per feature: goal intake -> keyword match + role archetypes (`goals.toml`: backend,
  frontend, devops, data); bridge note -> generic note; done-check -> self-attest with warning.
- LLM never asked for resource URLs (hallucination risk); asks for practice tasks instead.
- Optional: cache LLM responses by input hash (cost control).

## Scope (MoSCoW)

- MUST: profile; goal intake with validation and fallback; gaps with ancestors, tags, add/remove;
  path with why/done-when/bridge note; done/next/status with reroute diff; LlmClient
  Real/Fixture/Broken with source labels; done-check grading with self-attest fallback.
- SHOULD: append-only JSONL event log as store (state = fold over events); `scan ./repo` seeds
  profile from manifests (package.json, Cargo.toml, go.mod); readiness % and ETA per goal.
- COULD: ratatui dashboard (tree with "you are here"); Markdown/Mermaid export; compare two goals.
- WON'T: web UI, auth, database, LLM-generated resource URLs, streaks.

Extensions do not add points but break ties; show each one in the video.

## Constraints

- Rust (assigned stack); web app interface (responsive, server-rendered); single JSON/JSONL file store via serde.
- Deadline: Wed 9 Dec 09:00 CET. Solo. First commit after kick-off; no squash/rebase/force-push.
- No secrets: key only from env var, never persisted, redacted in logs; none in repo, logs, data.
- Idiomatic Rust is scored: traits for LLM backends, enums for step state and goal kind,
  thiserror/anyhow, `Result` everywhere, no `unwrap` in non-test code.
- Tests: unit tests for planner, gap analysis, fallback paths; snapshot tests optional.
- Decision log: template in `.worklog/`, under 200 lines, entries D1..Dn; commits reference the
  decision ID via a commit trailer.
- Submission: public repo, README (stack + run locally), video under 3 min showing all five
  capabilities, agent files and sanitized session logs.
- Demo script: same scenario with SKILLPATH_LLM=real, then restart with SKILLPATH_LLM=broken to show the offline banner.

## Candidate decision-log entries

- D1 Rust web app (axum + askama + htmx) over a CLI or a TS frontend: visual demo, mobile-friendly, whole codebase stays in Rust.
- D2 Append-only JSONL event store: history and reroute diffs for free; no database.
- D3 Deterministic graph planner is the floor: every capability works offline.
- D4 LlmClient trait with validation and fallback: LLM enriches, never decides unchecked.
- D5 Fixture mode: deterministic demo and tests; Broken mode to demo failure handling.
- D6 Source labels on every agent output: honest degradation is visible, not silent.
- D7 No LLM-generated URLs: practice tasks instead, to avoid hallucinated resources.

## Open questions

- LLM provider and model for Real impl; env var name for the key.
- Fuzzy-match unknown skill IDs, or drop them? Threshold if matching.
- Blocker/core/nice tagging rule: graph-derived (depth, ancestor of goal) or goal archetype data?
- Event log (SHOULD) vs plain JSON snapshot for MUST scope given the deadline.
- ETA needs a measured pace: what signal (timestamps of `done` events)?
- Proof format for done-check: snippet, link, or both; limits on size.
- Exact commit trailer key for decision references.
- Name: skillpath (chosen working name) vs alternatives (pathc, stackbridge, wayfinder).
