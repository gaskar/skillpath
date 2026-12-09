---
title: 'Path step navigation, backend-aware timeout notice, AGENTS.md CLI backend notes'
type: bugfix
ticket: ''
created: '2026-12-09'
status: built
baseline_revision: '369d3f7ed5dc9edc92301d381e3b65ecdcac88e5'
route: oneshot
route_source: auto
risk: low
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context: []
warnings: [multiple-goals]
deferred:
  - summary: >-
      With a live agent, a step click on /path shows "Loading..." until path_page returns, because it awaits the agent step note (up to the 75 s CLI budget); likely the user-visible form of the reported navigation bug.
    evidence: |-
      src/web/path.rs PathPage keys its Resource on the step and renders it in Suspense; server::content awaits state.tutor.note before returning. Browser: delaying the path_page fetch 4 s showed "Loading..." then the right card. Fix: return the step card at once and load the agent note in its own resource (or serve the graph note and fill in the agent note when ready).
    location: >-
      src/web/path.rs:215
    severity: medium
---

<intent-contract>

## Intent

**Problem:** (1) Reported: on `/path`, a client-side click on a step tile or its check link changes the URL (`?step=N`, `/path/steps/N/check`) but not the step card. (2) The timeout notice always says "did not answer in 20 s", though the Claude Code CLI backend's turn budget is 75 s. (3) AGENTS.md does not mention `AGENT_BACKEND=claude-cli`, `SKILLPATH_CLI_MODEL`, `SKILLPATH_CLAUDE_BIN` or the scope guard.

**Approach:** (1) Reproduce with a fresh `cargo leptos build` on port 3100 with JS on; fix if it reproduces, and keep the step selection reading the query and params reactively. (2) `Notice::Timeout` carries the active tutor's turn budget in seconds and the message renders it; stored chat rows with the old bare `"Timeout"` still read back (as 20 s). (3) Add a short paragraph under Run in AGENTS.md and name `cli.rs` in the module table.

</intent-contract>

## Implementation Notes

Oneshot: about 100 changed lines across five files, all small and local.

- (1) Not reproducible on a matching build. `PathPage` and `CheckPage` already key their `Resource` on `use_query_map()` / `use_params_map()` (src/web/path.rs, src/web/check.rs), so they refetch on client navigation. Checked in Chrome on 127.0.0.1:3100 (fresh `cargo leptos build`, JS on, same document throughout, `window` marker kept): tiles 1->3->2->5->1->4, tile -> check link, check -> back, check 2 -> check 5, `/path` -> tile, Tutor query -> tile; offline mode and `AGENT_BACKEND=claude-cli AGENT_FAULT=timeout`. Every time the card id, `aria-current` tile and check heading followed the URL; no console errors. Two ways to see the reported symptom were found: (a) stale assets: a server binary built by plain `cargo build` (no `LEPTOS_OUTPUT_NAME` at compile time) asks for `skillpath_bg.wasm` and 404s, and a cached old `skillpath.js` against a new wasm throws a `LinkError`; either leaves the page unhydrated; (b) with a live agent, `path_page` awaits the step note, so the card shows "Loading..." for as long as the agent takes (up to the 75 s CLI budget) after a click (simulated by delaying the `path_page` fetch 4 s: "Loading..." then the right card). No code change for (1); a JS-on navigation test is not feasible in the `cargo test` harness (no browser), so the browser check above stands in for it.
- (2) `Notice::Timeout { secs }` with `Notice::timeout(Duration)`; `ClaudeTutor` builds it from `self.turn_budget` (20 s HTTP, 75 s CLI via `with_budget`). `message()` now returns `String`. Deserialization goes through `NoticeWire` (untagged: current shape, or legacy bare `"Timeout"` -> 20 s) because `ItemView::Failure` rows store the notice as JSON. Tests: `the_timeout_notice_names_the_active_turn_budget`, `a_stored_timeout_notice_reads_back_old_and_new`. Browser on 3100 with the CLI backend and a timeout fault: "did not answer in 75 s".
- (3) AGENTS.md Run section and module table.

Files: src/web/mod.rs, src/agent/claude.rs, src/web/chat.rs, tests/web.rs, AGENTS.md.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 4 findings — high 0, medium 1, low 3, false 0, maybe-false 0
- findings:
  - `[medium]` `[defer]` Live-agent step clicks wait on the agent note in path_page (up to 75 s on the CLI), so the card shows "Loading..." — pre-existing, not caused by this diff; recorded in `deferred` with the suggested fix.
  - `[low]` `[patch]` `Notice::timeout` truncated sub-second budgets (300 ms -> "0 s") — now rounds up; asserted in `a_stored_timeout_notice_reads_back_old_and_new`.
  - `[low]` `[patch]` Legacy decode not tested through the stored `ItemView` row (internally tagged) — added a `{"kind":"failure",...,"notice":"Timeout"}` decode to the same test; passes.
  - `[low]` `[reject]` Untagged `NoticeWire` gives a generic error for a malformed stored notice — diagnostics only, the row fails either way; not met in normal use.

## Verification

**Commands:**
- `cargo fmt --check` -- expected: clean
- `cargo clippy --all-targets --features ssr -- -D warnings` -- expected: no warnings
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` -- expected: no warnings
- `cargo test --features ssr` -- expected: all pass

**Manual checks (if no CLI):**
- Port 3100, JS on: clicking step tiles and check links swaps the card without a full load; with `AGENT_BACKEND=claude-cli AGENT_FAULT=timeout` the notice reads "did not answer in 75 s".

## Auto Run Result

Status: built

- (2) Timeout notice shows the active backend's turn budget (20 s API, 75 s Claude Code CLI); old stored rows read back as 20 s. Unit tests added; browser on 3100 shows "did not answer in 75 s" with the CLI backend.
- (3) AGENTS.md documents `AGENT_BACKEND=claude-cli`, `SKILLPATH_CLI_MODEL`, `SKILLPATH_CLAUDE_BIN` and the scope guard; README timeout row updated.
- (1) Not reproducible on a fresh `cargo leptos build` (client-side navigation verified in Chrome on 3100, JS on); no code change. Residual risk: with a live agent the card waits on the agent note (deferred, medium); a stale or mismatched wasm bundle also produces the symptom.
- Gates: fmt, clippy ssr + hydrate, `cargo test --features ssr` green.
