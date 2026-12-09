---
title: 'Render step cards at once; load the Tutor note in its own Suspense'
type: bugfix
ticket: ''
created: '2026-12-09'
status: built
baseline_revision: 'c0909b3a103dd1e1579c2445316301f4dbfbb075'
route: full
route_source: pinned
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: true
context: [AGENTS.md]
warnings: []
deferred:
  - summary: >-
      On a direct load (not client navigation) of `/`, `/path` or a check page, everything after the note Suspense in document order, including the Tutor chat panel and the hydration script, waits for the agent note (up to the 75 s CLI budget).
    evidence: |-
      SsrMode::InOrder stops flushing at the first pending Suspense; Shell renders TutorSlot after <main>, and the module hydration script runs only once the document is fully parsed. Before this change (SsrMode::Async) the whole page waited, so this is the remaining part of the pre-existing block, not a new one. The card itself (title, snippets, badges) now flushes at once. Possible fix: serve the cached or graph note on the first render and fill the agent note in through the client, with a noscript or refresh path for JS-off.
    location: >-
      src/app.rs:104
    severity: medium
---

<intent-contract>

## Intent

**Problem:** With a live agent (AGENT_BACKEND=claude-cli), `server::content` in `src/web/path.rs` awaits `state.tutor.note` before any step data returns, so `/path` step clicks, `/` and the check page show "Loading..." for 10-75 s and a click looks dead (deferred item in `plan-path-nav-timeout-agents-fixes.md`).

**Approach:** Build `StepContent` from the graph only (sync); move the note fields into a `StepNote` served by a new `step_note(key)` server function. A `TutorNote` component loads it in its own Resource + Suspense with a skeleton "Tutor is writing a note...", then the note with its `source:` label (or the graph note if the call itself errors). The three routes switch from `SsrMode::Async` to `SsrMode::InOrder` so a direct load streams the card first and the note when it resolves, with no JavaScript needed.

## Boundaries & Constraints

**Always:** INV-2 (step data from the graph, never the agent); INV-4 (agent failure = labelled fallback, status 200); INV-5 (JS-off still shows the note, the page may wait for it); fixed fallback notices and `source:` labels unchanged; no `unwrap` outside tests; clippy `-D warnings` for ssr and hydrate.

**Never:** change the Tutor trait or agent code; make check grading (submit) non-blocking; touch port 3000; change other pages; push.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| N1 | Client nav to `/path?step=k`, slow agent | hydrated, CLI backend | card (title, snippets, kind badge, check link) within 1 s, note skeleton, then note `source: agent` | No error expected |
| N2 | Agent fault/timeout | `AGENT_FAULT=timeout` | graph note, timeout alert `role=status`, `source: graph` | existing notice |
| N3 | `step_note` server fn fails | DB/network error | graph note from `StepContent.fallback` with `source: graph` | no error page |
| N4 | JS off, any of `/`, `/path`, check | plain GET | full HTML includes the note text and `source:` label | page waits for note |
| N5 | Step key not in current version | stale key | graph fallback shown | no error page |

</intent-contract>

## Code Map

- `src/web/path.rs` -- `StepContent` (drop note/source/notice/stale/cites, add `fallback: String`), new `StepNote`, `server::content` (sync, graph only), new `server::note(state, ctx, key)`, new server fn `step_note(key)`, `StepDetails` (note area becomes `<TutorNote>`), `PathPage`.
- `src/web/home.rs` -- `page_data` calls sync `content`; header `SourceBadge` from note source removed (note box carries it).
- `src/web/check.rs` -- `check_page` calls sync `content`; `latest` unchanged.
- `src/app.rs:104-106` -- `/`, `/path`, check route `SsrMode::Async` -> `SsrMode::InOrder`.
- `src/agent/mod.rs` `OfflineTutor::note_now` -- reuse for the fallback text. Read-only.
- `tests/web.rs` -- existing assertions on `source: agent|graph|cache`, alerts, cites must stay green (bodies are fully read, in-order stream includes the note).

## Tasks & Acceptance

**Execution:**
- [x] `src/web/path.rs` -- split note out of `StepContent`; add `StepNote`, `step_note` server fn, `TutorNote` component with skeleton; reorder Rust box so the Rust snippet precedes the note -- card renders from the graph at once
- [x] `src/web/home.rs`, `src/web/check.rs` -- use sync `content`; drop header note badge -- no page awaits the agent for its main content
- [x] `src/app.rs` -- InOrder SSR for the three routes -- direct loads stream the card before the note, JS-off still gets the note
- [x] `tests/web.rs` -- add a test that `step_note` path returns the agent note and that `/path` HTML carries the card plus note; existing tests stay green

**Acceptance Criteria:**
- WHEN the user clicks a step tile on `/path` with the CLI backend, the system shall show the new step's card within 1 s and the Tutor note after it arrives.
- WHILE the note is loading, the system shall show a skeleton line labelled "Tutor is writing a note...".
- WHEN `/` or a check page is opened, the system shall render the main content without waiting on the agent note (client navigation).
- WHEN JavaScript is off, the system shall serve the note text and its `source:` label in the page HTML.

## Implementation Notes

- The `#[server]` macro derives a struct named after the fn (`StepNote`), clashing with the data type; the server fn is declared with `name = GetStepNote` (endpoint stays `/api/step_note`).
- `step_note` returns `Option<StepNote>`: `None` for a key not on the current version (N5); `TutorNote` maps `None` and `Err` to `StepNote::graph(fallback)` (N3).
- The timeout alert now renders inside the note box (it belongs to the note), not above the snippet grid. The note box carries a "Tutor note" label plus its `SourceBadge`.
- Tests added: `step_note_returns_the_agent_note_by_key`, `path_html_carries_the_card_then_the_note`.
- Live check (debug build, port 3100, fresh scratch DB, fake CLI wrapped with a 4 s sleep per call): direct `/path` load streams the card at 0.0 s and the note at ~8 s; `/api/path_page`, `/api/home_page`, `/api/check_page` answer in ~2 ms; hydrated tile click shows the new card within 300 ms, the skeleton, then `source: agent` at ~8 s; no app console errors.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 5 findings — high 0, medium 3, low 2, false 0, maybe-false 0
- findings:
  - `[medium]` `[defer]` Direct load: the chat panel and hydration wait for the note under InOrder — the baseline Async render blocked the whole page, so this is the rest of the pre-existing block; recorded in `deferred` with a suggested fix.
  - `[medium]` `[patch]` `TutorNote` keyed on `actions.version()` gave two `step_note` requests per version bump (old and remounted instance) — keyed on the step key only.
  - `[medium]` `[patch]` README not updated (INV-8) — module map entry for `path.rs` and the Agent row of the test table updated.
  - `[low]` `[patch]` No decision entry for the SsrMode change (INV-9) — added D9 to `.worklog/README.md`; the commit carries `Decision: D9`.
  - `[low]` `[patch]` Test ordering check could match the hydration-data copy of the note — now searches only after the `data-slot="tutor-note"` marker.

## Design Notes

The note is keyed by the stable step key (not position) so a version change between card and note fetch cannot show another step's note; the Resource is keyed on the step key only; the outer page remounts it on a version change (review pass 1 removed `actions.version()` from the key). InOrder streaming flushes HTML up to the first pending Suspense, so placing the note after the Rust snippet keeps title, both snippets and badges in the first flush; the home page's "Coming up" and the check page's trailing details card wait on direct load only.

Build constraints: disk is tight (~3.7 GB free). Use the existing `target/` dir only, debug profile only (no `--release`), no extra target dirs. Never bind or touch port 3000. Do not commit; the orchestrator stages and commits.

## Verification

**Commands:**
- `cargo fmt --check` -- expected: clean
- `cargo clippy --all-targets --features ssr -- -D warnings` -- expected: clean
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` -- expected: clean
- `cargo test --features ssr` -- expected: all green

**Manual checks (if no CLI):**
- `cargo leptos build`, serve on port 3100 with `AGENT_BACKEND=claude-cli` and a fresh scratch DB; click 3 steps on `/path`: card switches within 1 s, skeleton, then note; `/` renders at once.

## Auto Run Result

Status: built

- Summary: the step card (title, snippets, kind and state badges, check link) on `/path`, `/` and the check page now builds from the graph with no Tutor call; the Tutor note loads through a new `step_note(key)` server function in its own Suspense with a "Tutor is writing a note..." skeleton, then the note with its `source:` label, or the graph note if the request fails. The three routes stream with `SsrMode::InOrder`, so JS-off pages still get the note inline.
- Files: `src/web/path.rs` (StepContent/StepNote split, `step_note`, `TutorNote`, `NoteBody`); `src/web/home.rs` and `src/web/check.rs` (sync `content`, header note badge removed on home); `src/app.rs` (InOrder for three routes); `tests/web.rs` (two tests); `README.md`, `.worklog/README.md` (D9).
- Review: 4 patches applied (2 medium, 2 low), 1 deferred (medium: on a direct load the chat panel and hydration still wait on the note), 0 rejected.
- Follow-up review recommended: true. Two medium entries were patched. Unverified risk: the key-only note Resource after the patch was not re-checked in a browser.
- Verification: `cargo fmt --check` clean; clippy ssr and hydrate with `-D warnings` clean; `cargo test --features ssr` 85 lib and 65 web tests pass. Live check by the implementer before the review patch: debug `cargo leptos build`, port 3100, fresh scratch DB, `AGENT_BACKEND=claude-cli` with the fake CLI fixture slowed by 4 s per call. A tile click showed the new card in under 300 ms, then the skeleton, then the `source: agent` note at about 8 s; the three page server functions answer in about 2 ms; a no-JS GET streams the card at once and the note later.
- Residual risks: the deferred direct-load item; not run against the real Claude CLI; the browser check predates the key-only Resource patch; the timeout alert moved inside the note box (visual change).

