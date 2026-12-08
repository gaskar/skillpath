---
title: "Agent library for skillpath: LangChain port vs rig-core vs our own Tutor trait"
template: tech-evaluation
version: 1.0.0
category: decisions
status: final
created: "2026-12-08"
updated: "2026-12-08"
revision: 2 (agentic chat added to scope)
view: offer
mode: fast
sources:
  - README.md
  - _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - docs/CHALLENGE.md
  - crates.io API and cargo info for langchain-rust, langchain-ai-rust, langchain, rig-core (checked 2026-12-08)
  - downloaded crate sources langchain-rust 8.0.0 and rig-core 0.47.2 (grep, 2026-12-08)
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md (Tutor chat concept, 2026-12-08)
worklog_decision: D4
---

# Agent library for skillpath: LangChain port vs rig-core vs our own Tutor trait

## Table of Contents

- [Executive summary](#executive-summary): the pick, runner-up, why
- [Decision scope and disqualifiers](#decision-scope-and-disqualifiers): the problem, pass/fail gates, locked weights
- [Candidates](#candidates): four options with checked facts
- [Evaluation matrix](#evaluation-matrix): weighted scores
- [TCO and lock-in](#tco-and-lock-in): effort, dependencies, exit cost
- [Spike and verification](#spike-and-verification): a one-hour check before committing
- [Recommendation](#recommendation): decision D4 and when to revisit it
- [Revision 2: agentic chat](#revision-2-agentic-chat): new scope, re-score, updated D4
- [Open questions](#open-questions): the model ID, and rig-core's dependency size

## Executive summary

**Revision 2 (agentic chat).** The UX v2 design ("Tutor as pair-planner") adds two of the triggers for revisiting this decision: a bounded multi-step tool loop and conversation memory. After re-scoring, the pick is unchanged: our own `Tutor` trait, now with a hand-written bounded tool loop. Our trait scores 4.5 against 3.4 for rig-core. See [Revision 2: agentic chat](#revision-2-agentic-chat). The rest of this summary is the original evaluation.


- **Pick:** our own `Tutor` trait, with two versions (`OfflineTutor` and `ClaudeTutor`). `ClaudeTutor` calls the Claude Messages API over `reqwest`, with serde types and a thiserror `AgentError`. Weighted score 4.8 out of 5.
- **Runner-up:** rig-core 0.47.2, at 3.4. It is the backup if we ever need Claude to call tools in a loop, and it would sit behind the same trait.
- **Ruled out:** the LangChain Rust ports. The most used one is a community port that we couldn't confirm handles timeouts or structured output, and it scores lowest on idiomatic Rust.
- **Decisive trade-off:**
  - The two scored criteria, idiomatic Rust and how the agent behaves when the LLM fails, are both about code we write ourselves.
  - A framework doesn't cover the timeout, the repair retry, the skill-ID checks, the "pending review" state or the cache fallback.
  - So a framework adds dependencies without taking work off us.
- **Cost:** about 150 to 200 lines of our own code [ASSUMPTION: estimate, not measured]. There is no licence cost for any option. Usage costs for the Claude API are the same whichever option we pick.
- **Next step:** a one-hour test (spike) of `ClaudeTutor` against the real API, with the pass criteria listed below.

## Decision scope and disqualifiers

**Problem.** The agent feature of skillpath, a Rust web app built with axum, needs one structured LLM call per action:
- `annotate(path, profile)`: notes on the path for this learner
- `grade(step, answer)`: grade an answer to a check question
- (Should) suggest skills from text the learner pastes in

It must degrade cleanly on a timeout, malformed JSON, rate limits and unknown skill IDs. Only one person builds and runs it: the solo hackathon entrant.

**Disqualifiers (pass/fail):**

| # | Disqualifier |
|---|---|
| X1 | Licence not OSI-approved permissive (MIT or Apache-2.0). |
| X2 | No Anthropic (Claude) provider, and no reasonable way to point it at the Messages API. |
| X3 | Does not build on the local toolchain (cargo 1.100.1, edition 2024 crate). |
| X4 | Needs a JavaScript, TypeScript or Python runtime or build step (the challenge requires the solution to be in Rust). |
| X5 | Would force keys into files, logs or storage (the challenge rule "never keep a secret"). |

**Criteria, locked before scoring:**

| Criterion | Weight % | 1 means | 5 means |
|---|---|---|---|
| Idiomatic Rust (scored by judges) | 30 | Ported abstractions, stringly-typed chains, opaque errors | Our own enums, `Result` and `?`, serde types, a trait at the boundary |
| Behaviour on LLM failure (scored by judges) | 30 | Errors hidden or flattened, hard to inject faults | Every failure is a typed variant we map to a degraded UI state; faults injectable |
| Delivery risk by Wed 9 Dec 09:00 CET | 20 | New API to learn, unclear docs, risk of breaking changes | Known HTTP shape, nothing new to learn |
| Testability and offline mode | 10 | Needs network or heavy mocking | A second implementation of the trait drives the tests and offline mode |
| Dependency weight and health | 10 | Large dependency tree, thin maintenance | Few crates, all well maintained |

## Candidates

All facts were checked on 2026-12-08 with crates.io (`cargo search`, `cargo info`, the crates.io API) and by grepping the downloaded crate sources.

| Candidate | Version | Licence | Updated | Downloads (total / recent) | Claude support | Notes | Status |
|---|---|---|---|---|---|---|---|
| **Own `Tutor` trait over `reqwest`** | n/a | ours (MIT) | n/a | n/a | Direct HTTP to the Messages API | We already use reqwest, serde, thiserror and tokio | Shortlisted (the build option) |
| **rig-core** | 0.47.2 | MIT | 2026-12-02 | 5.2M / 2.6M | `providers/anthropic` | Has a `structured_output` module; needs Rust 1.97.1 or later (we have 1.100); version 0.x, so the API can change | Shortlisted |
| **langchain-rust** | 8.0.0 | MIT | 2026-11-03 | 168k / 14k | `llm/claude` | Community port, edition 2021; no `timeout` or `json_schema` matches found in its Claude module | Shortlisted, weak |
| **langchain-ai-rust** | 5.0.1 | not checked | not checked | not checked | not checked | A competing community port | Not scored: same model as langchain-rust, and less evidence |
| **langchain** | 0.2.2 | not checked | not checked | not checked | not checked | Early-stage port | Not scored: too early (0.2) for an overnight build |

No candidate is ruled out by X1 to X5 on the evidence above. The two lesser LangChain ports are left out for lack of evidence, not because a disqualifier ruled them out.

## Evaluation matrix

| Criterion (weight) | Own Tutor trait | rig-core 0.47.2 | langchain-rust 8.0.0 |
|---|---|---|---|
| Idiomatic Rust (30) | **5**: our own enums, a trait, serde structs and thiserror, all visible to the judges | **4**: idiomatic library, but its types sit in the middle of our agent module | **2**: models chains on the Python and JS LangChain design; reads as a port |
| Behaviour on LLM failure (30) | **5**: `AgentError { Timeout, RateLimited, BadJson, Upstream }` maps directly from the HTTP status, from `tokio::time::timeout` and from serde errors; `AGENT_FAULT` is a few lines | **3**: we map rig's errors onto ours; injecting faults needs a wrapper [ASSUMPTION: rig error variants not inspected in detail] | **2**: no timeout or structured-output options found; we would wrap it with our own timeout and JSON parsing anyway |
| Delivery risk (20) | **4**: the Messages API is a well-known JSON POST; the risk is writing the request and response types by hand | **3**: a new API to learn overnight; version 0.x churn | **2**: thinner docs and community; unknown edge cases |
| Testability / offline (10) | **5**: `OfflineTutor` is the second version of the trait; no mocking needed | **4**: still behind our trait; rig has `test-utils` | **3**: behind our trait too, but nothing extra |
| Dependency weight (10) | **5**: no new crates beyond the ones the app already needs | **3**: many sub-crates and optional features [ASSUMPTION: dependency tree size not measured] | **2**: a large surface (31 optional features) and a small maintainer base |
| **Weighted total** | **4.8** | **3.4** | **2.1** |

Weighted totals are the sum of weight times score, divided by 100:
- Own trait: 1.5 + 1.5 + 0.8 + 0.5 + 0.5 = 4.8.
- rig-core: 1.2 + 0.9 + 0.6 + 0.4 + 0.3 = 3.4.
- langchain-rust: 0.6 + 0.6 + 0.4 + 0.3 + 0.2 = 2.1.

**What separates the top two:** failure handling and how much of our own code judges get to read. rig-core would win only if we needed multi-step tool use, conversation state or several providers, and the scope rules out all three.

## TCO and lock-in

| | Own Tutor trait | rig-core | langchain-rust |
|---|---|---|---|
| Licence / usage cost | none / Claude API usage | none / the same | none / the same |
| Build effort tonight | 150 to 200 lines [ASSUMPTION: estimate] | about 80 to 120 lines of glue plus time to learn the API [ASSUMPTION] | similar glue plus our own timeout and JSON handling |
| Ongoing maintenance | We follow Messages API changes ourselves (rare, versioned header) | Follow rig 0.x releases | Follow a community port with low adoption |
| Exit cost | Low: the trait is the seam; rig can be put behind it later | Low, if kept behind our trait | Low, if kept behind our trait; high if chains leak into the domain |
| Hidden cliffs | Must write the JSON-schema prompt and the repair retry ourselves (we need these anyway) | Breaking changes between 0.x versions | The port falls behind upstream; features don't match the Python and JS versions |

Whichever option wins, the `Tutor` trait stays our own boundary. That is the real protection against lock-in.

## Spike and verification

A one-hour test of `ClaudeTutor`, before building the web layer on top of it.

| Hypothesis | Pass criteria | What would flip the choice to rig-core |
|---|---|---|
| H1: we can call the Messages API with serde types and parse a structured annotation | A `ClaudeTutor::annotate` call returns a typed struct for the seeded persona | Request and response types take more than 45 minutes to get right |
| H2: every failure maps to an `AgentError` variant | Tests with `AGENT_FAULT=timeout` and `AGENT_FAULT=badjson` produce `Timeout` and `BadJson`; a bad key produces `Upstream`; none of them panic | Not applicable: this is our code under either option |
| H3: the key never leaks | Grepping the logs and the SQLite file for the key finds nothing | Not applicable |
| H4: the request shape and model ID are current | Checked against the current Claude API reference before writing the code | Not applicable |

## Recommendation

**Decision D4: build our own `Tutor` trait, with `OfflineTutor` and `ClaudeTutor` over `reqwest`.**

**Scores:**
- Own trait: 4.8
- rig-core: 3.4
- langchain-rust: 2.1

**Why it beats rig-core:**
- Both scored criteria are about code we write: the failure mapping and the domain types.
- The scope needs one structured call per action, which takes no framework.
- Keeping the trait as the boundary means rig-core can be added later at almost no cost.

**Downsides we accept:**
- We write the request and response types and the repair retry by hand.
- We track Messages API changes ourselves.

**Revisit when any of these happens:**
- The scope adds multi-step tool use or conversation memory. Then put rig-core behind `Tutor`.
- We need a second LLM provider.
- The test fails H1 within its time box.

**Next action:**
- Run the test while doing step 6 of the build order.
- Log D4 in `.worklog/README.md` in the same commit as the first `Tutor` code, with a `Decision: D4` trailer.

## Revision 2: agentic chat

**What changed.** The Tutor chat from UX v2 (`_bmad-output/ux-mockups-v2/EXPERIENCE.md`) needs:
- **A bounded tool loop:** at most 4 rounds of read-only tools (`read_profile`, `graph_neighbors`, `read_path`, `read_evidence`), then one structured `TutorReply`. That reply is an answer, a quiz or a proposed `PathEdit`.
- **Memory:** the last 6 messages.
- **Streaming:** replies stream to the page over SSE.
- **A fallback with the same interface:** the server fetches the tool results itself and makes a single call.

The pass/fail gates are unchanged. On weights, delivery risk goes up because the scope grew. The new weights are idiomatic Rust 30, LLM failure 25, delivery risk 25, testability 10, dependency weight 10.

**New evidence (checked 2026-12-08):**
- rig-core 0.47.2 describes itself as "portable contracts for agent runtimes".
- Its source has `tool/` contracts and `conversation/` types.
- I found no ready-made multi-turn agent runner with a turn limit in rig-core itself [ASSUMPTION: it may live in another rig crate, which I didn't check].
- So rig-core does not clearly save us from writing the loop, and it adds a new API to learn tonight.

| Criterion (weight) | Own trait + own loop | rig-core behind the trait |
|---|---|---|
| Idiomatic Rust (30) | **5**: a tagged serde `enum ToolCall`, an exhaustive `match` to dispatch it, the turn limit as a constant, `TutorReply` as an enum | **4**: rig's tool traits are idiomatic, but they are rig's types rather than our domain types |
| Behaviour on LLM failure (25) | **5**: each round has its own timeout, a round limit, typed `AgentError`; a failed round falls back to the single-call or graph-only reply | **3**: errors inside the loop come through rig's types; injecting a fault mid-loop needs a wrapper [ASSUMPTION] |
| Delivery risk (25) | **3**: the loop adds about 120 lines [ASSUMPTION: estimate]; the tool-use message format must be right | **3**: less loop code if a runner exists, but the runner wasn't confirmed and the API is new to us |
| Testability / offline (10) | **5**: `OfflineTutor` answers slash commands and quizzes; a scripted fake model drives the loop tests | **4** |
| Dependency weight (10) | **5** | **3** |
| **Weighted total** | **4.5** | **3.4** |

Totals:
- Own trait and loop: 1.5 + 1.25 + 0.75 + 0.5 + 0.5 = 4.5.
- rig-core: 1.2 + 0.75 + 0.75 + 0.4 + 0.3 = 3.4.

**Updated D4: keep our own `Tutor` trait, and write the bounded tool loop ourselves.**

**How to build it:**
- `enum ToolCall` and `enum TutorReply { Answer, Quiz, Proposal(PathEdit) }`, both serde.
- `const MAX_TOOL_ROUNDS: usize = 4`.
- Every tool is read-only. Only `Proposal` can change anything, and only after the user clicks Accept, through `path::dry_run` and then a new path version.

**If the time box runs out:** ship Sally's single-call fallback (the server fetches the tool results itself). The interface is identical, so the demo doesn't change.

**The test (spike) gets a new hypothesis:**
- H5: a two-round tool exchange followed by a structured `TutorReply` works end to end in under 60 minutes.
- If it fails, ship the single-call fallback; don't switch to rig-core.

## Open questions

- Which Claude model ID and request shape? Check against the current API reference (H4) before coding.
- The size of rig-core's dependency tree wasn't measured. It only matters if rig-core is brought back in.
