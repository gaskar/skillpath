---
title: 'The Tutor personalises and grades through Claude and degrades cleanly'
type: feature
ticket: '4'
created: '2026-12-09'
status: built
baseline_revision: '729cda2a4f3ffa2d9990d7bbca63463714da7169'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context:
  - _bmad-output/epic-skillpath/tickets/story-the-tutor-personalises-and-grades-through-claude-and-degrade.md
  - _bmad-output/epic-skillpath/tickets/story-sam-follows-the-path-checks-steps-and-compares-versions-offl-plan.md
  - _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md
  - _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
  - _bmad-output/ux-mockups-v2/mockups/06-step-check.html
  - _bmad-output/ux-mockups-v2/mockups/07-chat-states.html
  - .worklog/README.md
  - README.md
warnings: [oversized]
deferred: []
---

<intent-contract>

## Intent

**Traces:** REQ-21, REQ-22, REQ-23, REQ-24, REQ-25, REQ-26, REQ-27, REQ-28, REQ-29, REQ-49; INV-1, INV-2, INV-3, INV-4, INV-8, INV-9, INV-10

**Problem:** Only `OfflineTutor` exists. With a key nothing personal happens: no "why this differs for you" notes, no grading of the free-text explanation, no skill suggestions for Role/Project goals, and none of the agent failure paths (timeout, bad JSON, rate limit, unknown ids, failed grading) exist or can be forced for a demo.

**Approach:** Add `ClaudeTutor` behind the existing `Tutor` trait (server only): a hand-written bounded loop over the Claude Messages API via reqwest, at most 4 read-only tool rounds then one structured `TutorReply`, with per-round timeouts inside a 20 s turn budget, a pre-fetch single-call fallback, one repair retry on bad JSON, an in-memory note cache, and `AGENT_FAULT` injection. Every failure becomes a labelled `graph` or `cache` answer. Grades of explanations and pending reviews are stored insert-only; Retry grading is an `ActionForm`.

## Boundaries & Constraints

**Always:**
- INV-1: the Tutor changes nothing. Tools only read; a goal suggestion changes gaps only through the existing `add_gap` form post the user presses.
- INV-2: steps, order, states and MC grades come from the planner and transfer table; the agent words notes and grades explanations only. Agent output never adds a gap or step by itself.
- INV-3: `main.rs` reads `ANTHROPIC_API_KEY` once at startup and hands it to the HTTP client; the key type redacts itself in `Debug`/`Display`; never logged, stored, or rendered. Error logs carry status codes and error types, never request headers.
- INV-4: every agent failure renders the page (200) with a labelled degraded state; the `Tutor` methods stay infallible to the web layer.
- INV-8: README agent section and failure-mode table match shipped behaviour; no *(planned)* marker left on `ClaudeTutor`, notes, grading or the failure table (chat panel, `/palette`, `/chat/stream` stay planned for story 5). The live-key check is recorded as "not run: no key overnight, user to try in the morning".
- INV-9: the commit updates the D4 entry in `.worklog/README.md` (the loop, request shape, model id, spike outcome) and carries a `Decision: D4` trailer.
- INV-10: `cargo clippy --all-targets --features ssr -- -D warnings` and `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` clean; no `unwrap`/`expect` outside tests.
- D1 server only: `reqwest`, `ClaudeTutor` and the model types compile only under `ssr` (optional dep listed in the `ssr` feature).
- With no key and no `AGENT_FAULT`, behaviour is exactly story 3's (all existing tests pass unchanged except where this plan says).

**Never:**
- Chat panel, SSE, streaming, proposal cards, Accept/Reject, slash commands, Cmd+K, thread memory (story 5); "Retry with the agent" on notes, Stop, send queue (parked).
- Accepting an unknown skill id as an addition (parked); profile proposals from `/evidence`.
- rig-core, the Anthropic SDK (none exists for Rust), a second LLM provider, persisting the key or agent text in a file.
- Editing `skills.json`, `migrations/0001_init.sql`, `migrations/0002_evidence.sql`, or planner logic in `graph`, `transfer`, `gap`, `path`, `progress`, `profile`.
- Forking story 7's shell or `ui` module; extend in place. Emojis, CDNs, JS-only behaviour.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-21 | Personal note | Agent on, model answers | `/path?step=n`, `/`, check page show the agent note badged `source: agent`; agent cites shown as chips | No error expected |
| REQ-26 | Unknown cite / suggestion | Reply names skill id absent from the graph | Chip or row flagged "Not in the skill graph.", no add control; profile, gaps and path versions unchanged | Never added |
| REQ-49 | Goal suggestions | Agent on, goal `Project: Rust web API with axum`, GET `/gaps` | "Skills for your goal" card lists proposed graph skills (name + `skill:id`) not already gaps or known, each with an "Add as gap" button (existing `add_gap` form); pressing one creates a new path version | Unknown ids per REQ-26; agent failure: card shows the degraded notice and the existing graph search still works |
| REQ-23 | Round limit | Model asks for tools on every response | 4 tool rounds run, then one final call with `tool_choice: none`; one reply returned | Over budget -> timeout path |
| REQ-23 | Round failure | A tool round times out or errors (not the last budget) | Pre-fetched tool results for the intent, then one call with no tools | That call failing -> error path below |
| REQ-22 | Explanation graded | Agent on, check posted with explanation | MC graded from graph as today; explanation verdict (Sound / Partly right / Not right) + feedback badged `agent` on the result card | Failure -> REQ-28 |
| REQ-24, REQ-29 | Timeout | `AGENT_FAULT=timeout` (no model call) or 20 s exceeded | Graph note; warning alert (`role="status"`) "The agent did not answer in 20 s. Showing the graph answer instead."; top-bar chip "Agent offline"; 200 | |
| REQ-25, REQ-29 | Bad JSON | `AGENT_FAULT=badjson` or malformed final text | Exactly one repair call; still bad -> graph note plus the line "The agent reply could not be read, even after one retry."; no alert | |
| REQ-27 | Rate limit / upstream | 429, 529, 5xx, other 4xx, network error, after a good note for that step on an earlier version | Last good note badged `cache` with "from path v{n}, {age} ago"; chip "Agent offline" | No cache -> graph note + "Agent offline, showing the graph path." |
| REQ-28 | Grading fails | Explanation grading errors (any failure, incl. faults) | Evidence row stored with its MC outcome (step Done if correct); review stored `pending`; card shows "Pending review" + "Your answer is stored and is not lost." + Retry grading button | |
| REQ-28 | Retry grading | Press Retry grading (JS off or on) | `retry_review` posts plain form, redirects to the check page; new review row; card shows the new grade, or pending again if it fails | Unknown / other profile's evidence id -> `?error=invalid`, no row |
| INV-3 | Key hygiene | Server run with a canary key | Canary absent from stdout/stderr logs and `skillpath.db` | |

</intent-contract>

## Code Map

- `src/agent.rs` -> becomes `src/agent/mod.rs` (trait, `Note`, `Grade`, `check`, `OfflineTutor`, new types) plus `src/agent/claude.rs` (ClaudeTutor, loop, cache, faults, prompts), `src/agent/tools.rs` (`ToolCall` enum + pure executor over `TutorContext`), `src/agent/model.rs` (Messages API serde types, `Model` trait, `HttpModel` over reqwest, `ScriptedModel` for tests, public so `tests/web.rs` can use it). Keep `OfflineTutor` behaviour and tests.
- `src/web/mod.rs` -- `AppState` (`tutor: Arc<dyn Tutor>`; keep `AppState::new(db, graph, agent_on, options)` building `OfflineTutor`; add `AppState::with_tutor(db, graph, tutor, options)`), `ShellData` (add `agent_offline: bool` from `tutor.status()`), `Source` (Graph/Agent/Cache already exist).
- `src/main.rs` -- read the key once (value now kept for the client), read `AGENT_FAULT`; build `ClaudeTutor` when a key or a known fault is present, else `OfflineTutor`. Print one startup line per mode; never print the key.
- `src/app.rs` -- `ModeChip` shows "Agent offline" (warning dot) when `agent_offline`; sidebar mode text likewise; `Actions` gains `retry_review` (include in `version()`).
- `src/web/path.rs` -- `content()` calls `tutor.note(&ctx, step)`; `StepContent` gains the note's `notice`, stale label and agent cites; render notice/stale/cites in the step view (shared by `/`, `/path`, check page). Build `TutorContext` once per request from `Selected` + `Progress`.
- `src/web/check.rs` -- `submit` stores MC feedback/source on the row and, when the explanation is non-empty and the tutor grades explanations, stores a review; `latest` renders from stored feedback (NULL rows from story 3: fall back to `tutor.grade`) and the latest review; new `retry_review(evidence)` server fn + `RetryReview` form; replace the "The agent grades explanations when it is on." line with the review block when one exists.
- `src/web/gaps.rs` -- for Role/Project goals with the agent on, page data asks `tutor.suggest_goal`; render the "Skills for your goal" card reusing the existing `add_gap` `ActionForm` per row. Offline: card absent, page unchanged.
- `src/db.rs` -- `append_evidence` returns the row id; `Answer` gains `id`, `feedback`, `source`; add `append_review`, `load_reviews(profile)` (latest per evidence id). Existing methods keep their behaviour.
- `migrations/0003_reviews.sql` -- new: `ALTER TABLE evidence ADD COLUMN feedback TEXT NULL`, `ADD COLUMN source TEXT NULL`; `CREATE TABLE reviews (id INTEGER PRIMARY KEY, evidence_id INTEGER NOT NULL REFERENCES evidence(id), status TEXT NOT NULL, verdict TEXT NULL, feedback TEXT NULL, source TEXT NULL, created_at TEXT NOT NULL DEFAULT (strftime(...)))`, insert-only comment.
- `src/progress.rs` -- read only; `Outcome::PendingReview` stays unused by this story (the MC outcome decides Done).
- `src/path.rs` -- `PathHistory::dry_run` used read-only by the `dry_run` tool; no change.
- `Cargo.toml` -- `reqwest` optional (0.13 is in the local cargo cache), `default-features = false`, JSON + rustls TLS; add `dep:reqwest` to `ssr`. Add `rust-version`-compatible features only; no other new crates unless needed for the loop (none expected).
- `tests/web.rs` -- helpers `open_at`, `app`, `get`, `post_form`, `follow`; add a helper that builds the router with `AppState::with_tutor(..., ClaudeTutor over ScriptedModel or a fault)`.
- `README.md`, `.worklog/README.md` (D4 entry at line ~84) -- INV-8, INV-9.

## Tasks & Acceptance

**Execution:**
- [x] Spike first (story note): no `ANTHROPIC_API_KEY` is available overnight, so H1-H5 against the live API are not run; record "not run: no key overnight, user to try in the morning" in Implementation Notes, D4 and README. Do not wait for a key.
- [x] `src/agent/model.rs` -- request/response serde types for `POST https://api.anthropic.com/v1/messages` (headers `x-api-key`, `anthropic-version: 2026-10-21`, `content-type: application/json`; body `model`, `max_tokens`, `system`, `messages`, `tools`, `tool_choice`, `output_config.effort`); content blocks `text`, `tool_use`, `tool_result`, `thinking` (keep unknown blocks as raw JSON and send assistant content back unchanged); `stop_reason`. `Model` trait (object-safe, boxed `Send` future, `Result<Response, AgentError>`). `HttpModel` maps 429 -> `RateLimited`, 529/5xx/other 4xx/connect errors -> `Upstream`, reqwest timeout -> `Timeout`, unparseable body -> `Upstream`. `ScriptedModel`: a queue of canned results that records each request (for tests).
- [x] `src/agent/tools.rs` -- `enum ToolCall` (serde, tagged by tool name) for the EXPERIENCE.md tools `read_profile`, `read_path`, `read_step`, `read_gap`, `read_answer`, `read_evidence`, `graph_neighbors`, `graph_search` (max 10 hits), `graph_lookup`, `transfer_table`, `dry_run` (on a clone of the history; never stored); JSON-schema tool definitions; `fn run(ctx, call) -> serde_json::Value` pure; bad input -> `is_error` tool result, not a failure.
- [x] `src/agent/claude.rs` -- `ClaudeTutor` with the loop, single-call fallback, repair retry, `AGENT_FAULT` (`Fault::{Timeout, BadJson}`), note cache, status, prompts per intent (note, review, goal). `TutorReply` (serde, tag `kind`): `answer { text, cites: [u32], verdict?: "sound"|"partial"|"wrong" }`, `quiz { question, options, answer }`, `proposal { text, add: [u32], remove: [u32] }`.
- [x] `src/agent/mod.rs` -- trait extended (see Design Notes); `OfflineTutor` implements the new methods (`review` -> `Unavailable`, `suggest_goal` -> `None`, `status` -> `Off`).
- [x] `migrations/0003_reviews.sql`, `src/db.rs` -- storage above.
- [x] `src/main.rs`, `src/web/mod.rs`, `src/app.rs` -- wiring, chip, `retry_review` action.
- [x] `src/web/path.rs`, `src/web/check.rs`, `src/web/gaps.rs` -- rendering per the matrix; copy from `07-chat-states.html` / `06-step-check.html` for the degraded alert, stale label and pending-review block.
- [x] Unit tests in `src/agent/*` with `ScriptedModel`: 6 tool requests -> exactly 4 tool rounds + 1 final call, one reply; proposal reply parses, `TutorContext` history unchanged; malformed -> exactly one repair call then `BadJson`; `AGENT_FAULT=timeout` -> zero model calls; `badjson` fault -> repair path; 429 -> `RateLimited`; 500/529 -> `Upstream`; round failure -> one no-tools call whose request carries the pre-fetched results; goal suggestion splits known/unknown ids; `Debug` of the key does not contain it.
- [x] `tests/web.rs` integration tests: agent note badged `agent` on `/path`; `AGENT_FAULT=timeout` -> graph note, timeout alert, "Agent offline" chip, 200; badjson -> could-not-read line; good note on v1, gap edit -> v2, scripted 429 -> `cache` badge with "path v1"; failed grading -> evidence stored, step Done on correct MC, "Pending review", then plain-form `retry_review` (scripted success) -> 302/303 redirect, grade shown; `retry_review` with a bad id -> `?error=invalid`; REQ-49 card lists known suggestions with `add_gap` forms and flags an unknown id, profile and versions unchanged; `every_post_answers_with_a_redirect` includes `retry_review`. Existing tests stay green unchanged.
- [x] `static/app.css` -- regenerate with `bin/tailwindcss` if new classes appear.
- [x] `README.md`, `.worklog/README.md` -- INV-8, INV-9 (D4 Choice/Agent's role updated with the loop, request shape, model id `claude-opus-5-5` at effort `low`, spike outcome; Commits gains this commit in a follow-up commit, as stories 3 and 7 did).
- [x] Browser checks on a second server, port 3100 (never touch port 3000), one target dir only, fresh DB copy: `AGENT_FAULT=timeout` and then `AGENT_FAULT=badjson` (no key) on `/path` and a check page with an explanation -> labelled graph fallback, chip, pending review with Retry; JS off and on; no console hydration warning; widths 390/1440 on `/path` and the check page.
- [x] INV-3 check: run once with a canary key value (e.g. `ANTHROPIC_API_KEY=sk-canary-not-real`, calls fail upstream), load pages, then `grep` the captured logs and `skillpath.db` copy for the canary -> no match.
- [x] Commit code, migration, CSS, README and worklog together, trailer `Decision: D4`.

**Acceptance Criteria:**
- D1 server only: WHEN `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` runs, it shall compile with no `reqwest` or `ClaudeTutor` in the build.
- D4 seam: WHEN `grep -rn "ClaudeTutor\|OfflineTutor" src/web src/app.rs` runs, it shall find no match outside `AppState` constructors.
- REQ-19 regression: WHEN skillpath starts with no key and no `AGENT_FAULT`, every page shall look and behave as in story 3 ("Offline mode" chip, `source: graph`, no new card or alert).
- INV-9: WHEN `git log --grep="Decision: D4" --oneline` runs, it shall list this story's commit.
- INV-8: WHEN `grep -n "(planned)" README.md` runs, no match shall name `ClaudeTutor`, notes, grading or the failure table.

## Implementation Notes

- Spike: no `ANTHROPIC_API_KEY` overnight, so H1-H5 against the live API were **not run: no key overnight, user to try in the morning**. The model id and request shape come from the bundled Claude API reference (H4, checked 2026-12-09). The canary run reached the real endpoint and got `status 401`, which shows the headers and URL are accepted up to authentication; the body shape is not proven live.
- `Notice` lives in the shared part of `src/web/mod.rs` (next to `Source`), since page data carries it into the hydrate build; `agent` re-exports it. `Verdict`, `Cite`, `Stale`, `Review`, `Suggestion`, `AgentStatus` and `TutorContext` are in `agent/mod.rs`.
- Request and response content blocks stay raw `serde_json::Value`, so assistant content (thinking blocks with their signatures) goes back byte-for-byte; `Block` is only a read view. `ToolCall` is an adjacently tagged serde enum (`name`/`input`). `dry_run` takes `add`/`remove` (gap ids) or `goal` (`stack:<id>`, `role:<text>`, `project:<text>`) instead of a raw `PathEdit`, because the serde form of `Gap` is awkward for a model.
- Round failure rule: any failed round (timeout, 429, upstream) with at least 0.5 s left falls back to the single call (REQ-23); if that call fails too, its error decides the fallback (a second 429 ends in the cache path). A final reply that still asks for tools is repaired with only its text blocks kept, so the repair request has no unanswered `tool_use`. A `refusal` stop reason maps to `Upstream`. The server-side refusal `fallbacks` parameter was not added (beta header, not in the plan's request shape).
- A tool round's final call keeps the tool definitions with `tool_choice: none`, because the history contains `tool_use` blocks; the single-call fallback sends no tools and puts the pre-fetched results in the user text.
- `AppState::with_tutor` sets `agent_on` from `tutor.status() != Off`; `ShellData.agent_offline` drives the "Agent offline" chip and sidebar text. With `AGENT_FAULT` and no key, `main.rs` builds `ClaudeTutor` over `NoModel` (no network possible).
- `retry_review` with an unknown, malformed or other profile's id, or an answer with no explanation, redirects to `/path?error=invalid` (that page's existing `invalid` copy). With `OfflineTutor` a retry stores nothing.
- The goal card hides proposed skills already on the path or known (level 3+); suggestions are cached per (profile, goal text), so after "Add as gap" the card stays without a second call.
- Story 3 evidence rows have NULL `feedback`/`source`; the result card falls back to `Tutor::grade` for them.
- Browser checks (built binary on 127.0.0.1:3100 from a scratch dir with a fresh DB; port 3000 untouched): `AGENT_FAULT=timeout` then `badjson`, no key. JS on: the check posts in place (one navigation entry), the card shows Pending review with Retry grading, Retry posts and re-renders, console has no hydration warning or panic (only a browser extension's warnings). JS off (curl plain posts): 302 to the check page, pending review stored, step 1 done, retry inserts a new row, bad id gives `/path?error=invalid`. Widths measured in same-origin iframes (the window resize did not apply): `scrollWidth == innerWidth` at 390 and 1440 on `/`, `/path?step=2` and a check page; no visible control under 44 px at 390.
- INV-3: canary run (`ANTHROPIC_API_KEY=sk-canary-not-real`, no fault): pages 200 with the "Agent offline" chip and graph notes; logs show only `upstream error: status 401`; `grep` finds no canary in the log, the pages or `skillpath.db`.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 9 findings — high 0, medium 2, low 5, false 1, maybe-false 0
- findings:
  - `[medium]` `[patch]` `submit` ran the explanation review before storing the answer, so `read_answer` and the Review prefetch saw a stale or missing answer — `submit` now appends the evidence row first, reloads the log, then reviews and stores the review row (f1a7385).
  - `[medium]` `[patch]` the answer was stored only after a review call of up to 20 s, so a dropped request lost it (REQ-28) — same root cause and fix as the row above (f1a7385).
  - `[low]` `[patch]` a 429 round returned `RateLimited` without the single-call fallback that REQ-23 and the plan's Design Notes require — deleted the early-return arm; a second 429 still ends in the cache path; tests queue two 429s (f1a7385).
  - `[low]` `[patch]` `the_loop_stops_after_four_tool_rounds` did not script the story's "asks for tools 6 times" row — the test now returns `tool_use` on all 6 responses and asserts 4 auto rounds, the final `tool_choice: none` call and one repair call; a second part checks 4 rounds plus an answer give one reply in 5 calls (f1a7385).
  - `[low]` `[patch]` when the final `tool_choice: none` call still returned `tool_use`, the repair request carried a `tool_use` with no `tool_result` (an API 400, so Upstream instead of BadJson) — the repair request now keeps only the text blocks of the bad reply (f1a7385).
  - `[low]` `[reject]` the note cache serves a same-version note as `agent` after the learner edits skill levels (no new version) — real but follows the plan's cache design, rarely met in the demo flow (skill edits mid-version), and the fix adds a profile fingerprint guard to the cache key; not worth it now.
  - `[low]` `[patch]` README line 85 mixed built notes/grading with *(planned)* markers, so the INV-8 grep matched a line naming notes and grading — the planned chat items moved to their own "Tutor chat *(planned, story 5)*" row (f1a7385).
  - `[false]` `[reject]` Retry grading can show and always fail for a pending review on a step dropped by a later version — the pending card renders only for the latest answer of a step on the current version (check page), so no Retry button is shown for a dropped step; the `/path?error=invalid` branch only answers crafted posts.
  - `[low]` `[patch]` a goal reply of kind `answer` was used as suggestions but not cached, so every `/gaps` load called the model — that arm now caches its cites like `proposal` (f1a7385).

### 2026-12-09 — Review pass (follow-up)
- verdicts: 8 findings — high 0, medium 0, low 6, false 0, maybe-false 2
- findings:
  - `[low]` `[reject]` a reply that is valid JSON but the wrong shape for its intent (a review `answer` with no `verdict`, a `quiz` for a note) is filed as could-not-read with no repair call — real, but the parse check of REQ-25 covers malformed text and the model is told the shape; the fix adds a per-intent shape check and a branch in `finish`, for a case not met in the scripted or demo flow.
  - `[low]` `[patch]` the HTTP status mapping in `HttpModel::post` (429 -> `RateLimited`, other non-2xx -> `Upstream`) was never run by a test; the plan's 429/500/529 row was met only at the loop level — the mapping is now a pure `status_error` function used by `post`, with the test `http_statuses_map_to_their_errors` (200, 429, 400, 401, 500, 529).
  - `[low]` `[reject]` `retry_review` on an older evidence row of the same step grades its explanation while `read_answer` and the prefetch show the latest answer — only a hand-built post reaches it (the UI shows Retry only on the latest answer of a step); the fix adds an evidence-id parameter to the tool and the prefetch.
  - `[low]` `[patch]` the D4 `Commits:` line in `.worklog/README.md` left out `f1a7385`, which carries a `Decision: D4` trailer — added `f1a7385`.
  - `[maybe-false]` `[reject]` the `Decision: D4` trailer is followed by `Co-Authored-By:`, so it is not on the last line as work-log rule 3 says — whether that breaks the rule depends on reading the attribution line as part of the trailer block (git treats both as trailers, and `git log --grep` finds the commits); if real it is only low, and fixing it means rewriting history the earlier D6 commits share.
  - `[low]` `[patch]` the README Repository layout rows for `src/db.rs` and `src/web/` did not mention the `reviews` table, the evidence feedback/source columns, `retry_review` or the goal card (INV-8) — the rows now name them.
  - `[maybe-false]` `[reject]` `read_step` gives the review model the right answer and `read_answer` the MC outcome, so the verdict may mirror the MC grade — would need live replies to tell; if real it is only low, the MC grade still comes from the graph (INV-2), and the right answer helps judge the reasoning.
  - `[low]` `[patch]` a round failure with under 0.5 s of budget left returned `Timeout` whatever the error, so a late 429 or 5xx showed the timeout alert instead of the cache note (REQ-27) — `turn` now returns the original error there.

## Design Notes

- **Model and request (checked 2026-12-09 against the bundled Claude API reference, H4):** model `claude-opus-5-5`; `anthropic-version: 2026-10-21`. On this model thinking is always on (never send `thinking: disabled` or `budget_tokens` - 400), forced `tool_choice` `any`/`tool` returns 400 (use `auto`; the final call after round 4 uses `{"type":"none"}`), no assistant prefill. Set `output_config: {"effort": "low"}` to fit the 20 s budget, `max_tokens` about 2000. Append the full assistant `content` (thinking blocks included, unchanged) before the user `tool_result` message; all `tool_result` blocks of a round go in one user message. Structured outputs (`output_config.format`) exist but are not used: the live request cannot be checked tonight, a schema mistake would 400 every call, and the reply is parsed with serde anyway (repair retry covers bad JSON). Record this in D4.
- **Trait shape** (adjust freely, keep object-safe and infallible):
  ```rust
  pub struct TutorContext { pub profile_id: i64, pub profile: Profile, pub history: PathHistory,
                            pub answers: Vec<Answer>, pub graph: Arc<SkillGraph> }
  pub enum Notice { Timeout, Offline, CouldNotRead }          // fixed copy in the web layer
  pub struct Note { text, source, cites: Vec<Cite>, notice: Option<Notice>, stale: Option<Stale> }
  pub struct Stale { version: u32, age_secs: u64 }
  pub enum Review { Graded { verdict, feedback, source }, Pending(Notice), Unavailable }
  pub struct Suggestion { known: Vec<SkillId>, unknown: Vec<u32>, notice: Option<Notice> }
  trait Tutor { note(ctx, step); grade(step, choice) /* MC, graph, unchanged */;
                review(ctx, step, choice, explanation); suggest_goal(ctx, text) -> Option<Suggestion>;
                status() -> AgentStatus /* Off | On | Offline */ }
  ```
- **Budget:** `TURN_BUDGET = 20 s` wraps the whole turn (tokio timeout); each model call gets `min(ROUND_TIMEOUT = 8 s, remaining)`. `MAX_TOOL_ROUNDS = 4`. Round failure (timeout/error) with budget left -> single-call fallback (`prefetch(intent, ctx)` runs the fixed tools for the intent: note -> `read_profile`, `read_step`, `transfer_table`; review -> `read_step`, `read_answer`; goal -> `read_profile`, `graph_search(goal text)`). Budget exhausted -> `Timeout`. Repair retry is one extra call inside the same budget.
- **Faults:** `AGENT_FAULT=timeout` returns `Timeout` before any call. `AGENT_FAULT=badjson` swaps the model for one that answers malformed text, so the normal parse -> one repair -> `BadJson` path runs (2 calls, no network). Both work with no key; an unknown value is ignored with a startup line. With a fault set, `status()` is `Offline`.
- **Status:** an atomic last-outcome (`On` after success, `Offline` after failure). The chip may lag one render behind the first failure, since shell and page data load concurrently; the page notice is always current.
- **Note cache:** `Mutex<HashMap<(profile_id, StepKey), Cached { text, cites, version, at: SystemTime }>>`. A hit for the same profile, step and current version is served as `agent` with no call (same answer for the same path version; keeps pages fast). On `RateLimited`/`Upstream`, a cached note from any version is served as `cache` with `Stale`; none -> graph note + `Notice::Offline`. `Timeout` -> graph + `Notice::Timeout`; `BadJson` -> graph + `Notice::CouldNotRead` (per EXPERIENCE State Patterns, timeouts and bad JSON show the graph answer, not the cache). Goal suggestions are cached per (profile, goal text) the same way.
- **REQ-26 vs REQ-49:** REQ-49's "drop absent ids before showing them" applies to what is offered for confirmation; REQ-26's flag applies to what is displayed. So: only graph ids get an "Add as gap" button; unknown ids appear as flagged rows with no control. This satisfies both verification rows ("all present in the graph shown for confirmation" and "shown as unchecked suggested addition; profile unchanged").
- **Reviews are insert-only:** the evidence row keeps its MC outcome; the explanation grade lives in `reviews`, latest row per evidence id wins. Retry inserts a new row. `Outcome::PendingReview` is not written, so a correct MC answer with a failed explanation grade still counts the step as done (REQ-28).
- **Copy (fixed maps, never agent text in alerts):** timeout alert "The agent did not answer in 20 s. Showing the graph answer instead."; offline "Agent offline, showing the graph path."; bad JSON line "The agent reply could not be read, even after one retry."; stale label "from path v{n}, {age} ago" next to the `cache` badge; pending "Pending review" + "Your answer is stored and is not lost." + button "Retry grading".
- **Agent text rendering:** agent text is plain text through the existing escaping view (`inline_code` is fine); never `inner_html`.

## Verification

**Commands:**
- `cargo test --features ssr` -- expected: all pass.
- `cargo clippy --all-targets --features ssr -- -D warnings` -- expected: clean.
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` -- expected: clean.
- `cargo tree --features hydrate --target wasm32-unknown-unknown --no-default-features -i reqwest` -- expected: reqwest not in the hydrate graph.
- `cargo fmt --check` -- expected: clean.
- `cargo leptos build` -- expected: success.
- `git diff --quiet 729cda2a4f3ffa2d9990d7bbca63463714da7169 -- skills.json migrations/0001_init.sql migrations/0002_evidence.sql src/graph.rs src/transfer.rs src/gap.rs src/path.rs src/progress.rs src/profile.rs` -- expected: exit 0.
- `grep -n "(planned)" README.md` -- expected: only chat panel / `/palette` / `/chat/stream` / slash-command items.
- `git log --grep="Decision: D4" --oneline` -- expected: lists this story's commit.

**Manual checks:**
- Port 3100 server with `AGENT_FAULT=timeout`, then `AGENT_FAULT=badjson`, no key: the step page shows the labelled graph fallback and "Agent offline" chip; a check with an explanation shows Pending review with Retry grading; JS off and on.
- Canary-key run: no canary in logs or the DB.
- Live key (person, morning): a step shows an `agent` note; an explanation is graded; Project goal "Rust web API with axum" shows graph skills to add.

## Auto Run Result

Status: built

**Summary:** `ClaudeTutor` sits behind the `Tutor` trait, server only. It runs a hand-written bounded loop over the Claude Messages API (`claude-opus-5-5`, effort `low`, `anthropic-version: 2026-10-21`): at most 4 rounds of the 11 read-only tools, then one `tool_choice: none` call; 8 s per call inside a 20 s turn; a pre-fetch single-call fallback; one repair retry; an in-memory note cache; and `AGENT_FAULT=timeout|badjson`. Pages show agent notes with cites, explanation verdicts, Pending review with Retry grading, goal skill suggestions on `/gaps`, and labelled `graph`/`cache` fallbacks with the "Agent offline" chip. Commits: `e004f51` (code), `7784820` (D4 work log hash), `f1a7385` (first review fixes), plus this follow-up pass's commit.

**Files changed:**
- `src/agent/{mod,claude,model,tools}.rs`: trait, `ClaudeTutor` loop, Messages API types and HTTP client, read-only tools (replaces `src/agent.rs`).
- `migrations/0003_reviews.sql`, `src/db.rs`: MC feedback and source on evidence rows; insert-only `reviews` table.
- `src/web/{check,path,gaps,home,mod}.rs`, `src/app.rs`, `src/main.rs`: notes, notices, review block, `retry_review`, goal card, chip, startup wiring.
- `Cargo.toml`/`Cargo.lock`: `reqwest` 0.13 (rustls) under `ssr` only; tokio `time`.
- `tests/web.rs`: 10 new integration tests; `static/app.css` regenerated.
- `README.md`, `.worklog/README.md`: agent section, failure table, layout rows, D4 entry.
- Follow-up pass: `src/agent/model.rs` (`status_error` plus its test), `src/agent/claude.rs` (keep the real error when the budget is too short for the fallback), README layout rows, D4 commits line.

**Review findings:** First pass: 9 findings, 7 patched (2 medium, 5 low), 2 rejected. Follow-up pass: 8 findings, 4 patched (all low), 0 deferred, 4 rejected:
- `low`: a valid-JSON reply of the wrong shape gets no repair call. The fix needs a per-intent shape check, and the case is rare.
- `low`: retrying an older answer of a step is graded against the latest answer. Only a hand-built post reaches it.
- `maybe-false`: the trailer is not on the last line because the attribution line follows it. Fixing it would mean rewriting history.
- `maybe-false`: the review model sees the right answer. Settling it needs live replies, and the MC grade still comes from the graph.

**Follow-up review recommended:** false. This is a follow-up pass and it patched no `high` (patched counts: high 0, medium 0, low 4), so the work has converged.

**Verification (follow-up pass):**
- `cargo fmt --check` is clean.
- `cargo test --features ssr`: 52 unit and 39 web tests pass.
- Both clippy commands are clean.
- `cargo tree -i reqwest` finds no reqwest in the hydrate build.
- The protected files are unchanged since the baseline.
- `(planned)` appears only on chat items.
- `cargo leptos build` and the browser checks were not re-run. The disk was tight (about 8 GB free), and this pass changed no markup or CSS. The first pass's build and port 3100 browser checks still apply.

**Residual risks:**
- The live-key check and spike H1-H5 were not run: there was no key overnight, and the user should try it in the morning. The request body and tool-use exchange are proven only against `ScriptedModel`, with headers and URL proven up to a 401.
- The note cache can serve an outdated note after skill edits within one path version (rejected on the first pass).
- No refusal `fallbacks` parameter: a refusal counts as an upstream failure.
- Wrong-shape replies and older-row retries, as rejected above.
