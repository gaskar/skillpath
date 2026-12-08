---
title: 'Sam follows the path, checks steps and compares versions offline'
type: feature
ticket: '3'
created: '2026-12-09'
status: built
baseline_revision: '578d5f8c7ae00eaf16ca315e2aac08122f162b90'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context:
  - _bmad-output/epic-skillpath/tickets/story-sam-follows-the-path-checks-steps-and-compares-versions-offl.md
  - _bmad-output/epic-skillpath/tickets/story-sams-profile-and-gaps-pages-run-on-leptos-in-the-shadcn-look-plan.md
  - _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md
  - _bmad-output/ux-mockups-v2/DESIGN.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
  - _bmad-output/ux-mockups-v2/mockups/01-dashboard.html
  - _bmad-output/ux-mockups-v2/mockups/04-path.html
  - _bmad-output/ux-mockups-v2/mockups/05-path-versions.html
  - _bmad-output/ux-mockups-v2/mockups/06-step-check.html
  - _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - .worklog/README.md
  - README.md
warnings: [oversized]
deferred: []
---

<intent-contract>

## Intent

**Traces:** REQ-10, REQ-13, REQ-14, REQ-16, REQ-17, REQ-20, REQ-48; INV-2, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10

**Problem:** Only `/profile` and `/gaps` exist. Sam cannot see the path, answer a check, see the next step on the home screen, or compare path versions, and no evidence log is stored, so progress is always zero.

**Approach:** Add Leptos SSR routes `/` (dashboard), `/path` (map plus the selected step), `/path/steps/:n/check` and `/path/versions` inside story 7's app shell. Add an insert-only `evidence` table, and a `submit_check` server function behind an `ActionForm` that grades through a new `Tutor` trait (server only), implemented by `OfflineTutor`, which grades and writes notes from the transfer table labelled `source: graph`. Progress, the next step and carry-over come from story 1's `progress` and `path` functions.

## Boundaries & Constraints

**Always:**
- INV-2: steps, order, states and grades come from `path`, `progress`, `transfer` and the graph; the Tutor only words notes and grades.
- INV-4: a bad `?step=`, `:n`, `from`, `to` or result code shows an in-page message or alert inside the shell (status 200 or the NotFound page), never a 500 or an error page; internal action failures use story 7's `finish_action` (`?error=server`).
- INV-5: every page renders on the server; `submit_check` posts as a plain form with JS off and redirects (302/303) to a GET that shows the result; with JS on, no hydration panic or warning.
- INV-7: evidence and path versions are insert-only rows; nothing updates or deletes them.
- INV-8: README capability rows and routes/modules match the app, with no *(planned)* marker left for profile, gaps, path or progress.
- INV-9: the commit that first adds the `Tutor` trait adds a D4 entry to `.worklog/README.md` (between D3 and D5) and ends with `Decision: D4` and `Decision: D6` trailers (one line each).
- INV-10: both clippy commands clean; no `unwrap`/`expect` outside tests.
- Web code gets notes and grades only through `Tutor` (e.g. `Arc<dyn Tutor>` in `AppState`), never by naming `OfflineTutor` outside startup and tests. `Tutor`, `OfflineTutor` and the `evidence` storage compile under `ssr` only.

**Never:**
- Change profile or gap behaviour, existing flash codes or messages, validation, `migrations/0001_init.sql`, or story 1's planner logic in `graph`, `transfer`, `gap`, `path`, `progress`, `profile` (adding a doc-comment is fine; no behaviour change), or `skills.json`.
- Fork story 7's shell or `ui` module: extend `Nav`, `Sidebar`, `Actions` and `ui` in place.
- `ClaudeTutor`, any network call, `AGENT_FAULT` handling, pending-review/retry grading (story 4); the Tutor chat panel, "Ask about this step", "Explain in my terms", "I already know this", proposals, Restore, Cmd+K (story 5); demo script / AGENTS.md (story 6). Mockup controls for those are left out, not stubbed.
- JS-only behaviour, new crates, CDNs, emojis.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-10 | Path map | GET `/path` for Sam | Every step of the current version in step order with number and state (Done / Next / To do / Skipped "You know this from TypeScript"), kind badge; first non-done step selected | No error expected |
| REQ-10 | Step content | GET `/path?step=N` | Title, known anchor ("You know (TypeScript)"), difference, GapKind badge, TS/Rust snippets, check question, cited node chips, reference link, `source: graph` note; link to the check | N out of range or non-numeric -> "That step is not on your path." alert, first step shown |
| REQ-13, REQ-14 | Correct answer | POST `/api/submit_check` with `step`, `choice` = answer index, `explanation` | Evidence row (profile, current version, step key, `Correct`, choice, note) appended; redirect to `/path/steps/N/check?result=correct`; page shows "Correct" `source: graph` and the step state Done | No error expected |
| REQ-13 | Wrong answer | Wrong `choice` | Evidence row `Incorrect`; page shows "Not quite"; step stays To do; "Try again" | No error expected |
| REQ-14 | Explanation / note | `explanation` text (optional, up to 500 chars) | Stored on the evidence row; shown back as "Your explanation" on the result page | Empty -> NULL; over 500 chars -> no row, `?error=long` alert |
| REQ-14 | Bad post | Unknown step key, missing or out-of-range `choice` | No evidence row; redirect to the check page (or `/path`) with `?error=invalid` alert | Never a 500 |
| REQ-16 | Home | GET `/` | Next step (first neither Done nor Skipped) with content and "Answer the check question" link; head start "X of Y"; progress "D of T steps done on path vN" | All done -> "Every step is done." ; empty path -> "No steps yet. Add gaps." link |
| REQ-16 | After correct answer | Correct on the next step, then GET `/` | Next step is the following To-do step; done count +1 | |
| REQ-17 | Version diff | Remove a gap, GET `/path/versions?from=1&to=2` | Kept, inserted, dropped rows with counts; "{k} completed steps carried over."; list of all versions with Compare links | Missing params -> from = current-1, to = current; one version only -> "Only one version so far."; unknown numbers -> alert, no 500 |
| REQ-17 | Carry-over | Step done in v1, then gap edit -> v2 | Diff counts it as carried; step shows Done in v2 on `/path` | |
| REQ-20 | Source badge | Any note or grade on `/`, `/path`, check page | `source: graph` badge on each | |
| REQ-48 | Widths | 390 and 1440 px on `/`, `/path`, a check page, `/path/versions` | `scrollWidth <= innerWidth`; phone tap targets 44 px (story 7 `max-lg:` pattern) | Code blocks `overflow-x-auto` inside a `min-w-0` container |
| INV-5 | JS off / on | Every page and the check form | Works with JS off (plain post + redirect); with JS on the check saves with no console hydration warning | |

</intent-contract>

## Code Map

- `src/web/mod.rs` -- `AppState` (add `tutor: Arc<dyn Tutor>`; `AppState::new` keeps its signature and builds `OfflineTutor`, so `tests/web.rs` `open_at` and `main.rs` keep working), `Selected`/`selected()`, `finish_action`, `internal`, `Flash`, `goal_label`, `router` (remove the axum `/` -> `/profile` redirect so the Leptos `/` route serves the dashboard). Add `pub mod path;` (and `home`/`versions` if split).
- `src/app.rs` -- `App` routes (add `/`, `/path`, `/path/steps/:n/check`, `/path/versions`, all `SsrMode::Async`), `Actions` (add `submit_check`, include it in `version()`), `Nav` (add `Home`, `Path`, `Versions`), `Sidebar` (add "Next step" `/`, "Path" `/path`, "Versions" `/path/versions` links with `aria-current`; `next` hidden field for the switcher should return to the current page), `Logo` href -> `/`.
- `src/web/gaps.rs` -- pattern to copy: page-data server fn + `Resource` + `Suspense` + `ServerError`, `kind_badge` (reuse: move it to `web/mod.rs` server module or make it `pub(crate)`; one copy only), `NodeChip`, `SourceBadge`.
- `src/ui.rs` -- `Badge`, `SourceBadge(name)`, `NodeChip`, `Card`, `CardHeader`, `Alert`, `Button`, `LinkButton`, `Icon`; add components only if a mockup element repeats (e.g. a code block, a step-state badge).
- `src/progress.rs` -- `Evidence`, `Outcome`, `StepState`, `derive_states(version, profile, log)`, `next_step`. Use as is.
- `src/path.rs` -- `PathVersion::steps`, `Step { key, gap, title, concept, anchor, cites }`, `Step::kind/question`, `PathHistory::{current, get, versions}`, `diff()`, `PathDiff::{entries, count}`, `Change`. Use as is.
- `src/transfer.rs` -- `Concept { difference, ts_snippet, rust_snippet, question, options, answer, link, kind, anchor }`.
- `src/gap.rs` -- `head_start(graph, profile)` for the dashboard.
- `src/db.rs` -- add `append_evidence(profile, &Answer)` and `load_evidence(profile) -> Vec<Answer>` (ordered by row id); existing methods unchanged.
- `migrations/0002_evidence.sql` -- new: `evidence(id INTEGER PRIMARY KEY, profile_id REFERENCES profiles(id), version INTEGER, step TEXT, outcome TEXT, choice INTEGER NULL, note TEXT NULL, created_at TEXT DEFAULT now)`, insert-only comment.
- `src/agent.rs` (new, `#[cfg(feature = "ssr")]` in `lib.rs`) -- `Tutor` trait, `OfflineTutor`. `Source` enum (`Graph`, `Agent`, `Cache`, serde, `as_str`) lives where both builds see it (e.g. `src/web/mod.rs` shared part) since page data carries it.
- `src/main.rs` -- unchanged unless `AppState::new` changes.
- `tests/web.rs` -- helpers `app()`, `get`, `post`/`post_form`, `follow`, `versions`; update `offline_start_serves_every_page_in_the_shell` (`/` now 200 dashboard; add new pages to the loop) and `every_post_answers_with_a_redirect` (add `submit_check`).
- `README.md`, `.worklog/README.md` -- INV-8, INV-9.

## Tasks & Acceptance

**Execution:**
- [x] Tracer bullet: `migrations/0002_evidence.sql`, `src/db.rs`, `src/agent.rs`, `src/web/path.rs`, `src/app.rs` -- `/path/steps/:n/check` renders Sam's next step check; `submit_check` grades through `Tutor`, stores evidence, redirects; with JS off (`curl` form post) the result page shows "Correct" -- proves every layer before breadth.
- [x] `src/agent.rs` -- `Tutor` trait (object-safe, boxed `Send` futures, infallible: returns `Note`/`Grade` carrying `Source`), `OfflineTutor`: `note(step)` from the concept difference (generic text for skill steps), `grade(step, choice)` from `Concept::answer`; doc comments name D4 and the story-4 `ClaudeTutor` seam.
- [x] `src/web/path.rs` (split into `home.rs`/`versions.rs` if over ~500 lines) -- page-data server fns (`home_page`, `path_page(step)`, `check_page(n)`, `versions_page(from, to)`), `submit_check`, and the four page components per mockups 01, 04, 05, 06 minus story 4/5 items.
- [x] `src/app.rs`, `src/web/mod.rs` -- routes, nav, `Actions`, `AppState.tutor`, drop the `/` redirect.
- [x] `tests/web.rs` -- integration tests: correct answer (row + Done + "Correct"), wrong answer (row + To do + "Not quite"), explanation stored, invalid post (no row, alert, redirect), next step and done count on `/` after a correct answer, version diff after `remove_gap` with kept/dropped/inserted and carried count, bad `from`/`to`/`step`/`n` give 200 with a message, every new page 200 in the shell with "Offline mode" and `source: graph`, `submit_check` answers with a redirect; existing tests updated only where `/` changed.
- [x] `static/app.css` -- regenerate with `bin/tailwindcss` (present locally) and commit.
- [x] `README.md` -- capability table routes (`/`, `/path`, `/path/steps/:n/check`, `/path/versions`) and modules (`path`, `progress`, `agent`, `web`); replace the "(planned)" paragraph; Tests and Repository layout tables for the new module, migration and tests.
- [x] `.worklog/README.md` -- D4 entry per the tech evaluation (own `Tutor` trait, `OfflineTutor` now, `ClaudeTutor` with the bounded loop in story 4); add this story's commit to D6 Commits after it lands (follow-up commit, like story 7).
- [x] Browser checks on a second server (never stop port 3000; e.g. `LEPTOS_SITE_ADDR=127.0.0.1:3100`, `LEPTOS_RELOAD_PORT=3102`, own `--target-dir` or run the built binary with `LEPTOS_SITE_ROOT=target/site`, fresh DB copy): JS off and JS on run of the check; widths at 390/1440 px on the four pages; 44 px tap targets at 390 px.
- [x] Commit code, CSS, README and worklog together with trailers `Decision: D4` and `Decision: D6`.

**Acceptance Criteria:**
- D1: WHEN `/`, `/path`, `/path/steps/1/check` and `/path/versions` are requested with no key, skillpath shall answer 200 with each page inside the app shell showing "Offline mode".
- REQ-14: The check page shall contain an `ActionForm` posting to `/api/submit_check` with the option radios and an "explanation" textarea.
- Tutor seam (D4): WHEN `grep -rn "OfflineTutor" src/web src/app.rs` runs, it shall find no match outside `AppState::new`.
- Tutor seam (server only): WHEN `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` runs, it shall compile without the `agent` module.
- INV-5: WHILE JavaScript is on, submitting the check shall show the result with no hydration warning or panic in the console.
- INV-9: WHEN `git log --grep="Decision: D4" --oneline` runs, it shall list this story's commit.
- INV-8: WHEN `grep -n "(planned)" README.md` runs, no match shall name the profile, gaps, path or progress capability or their routes and modules.

## Implementation Notes

- Split: `src/web/path.rs` (`/path`, shared step types, the `Progress`/`content` helpers), `src/web/check.rs` (check page and `submit_check`), `src/web/home.rs` (`/`), `src/web/versions.rs` (`/path/versions`); `path.rs` was about 900 lines before the check page moved out.
- `Source` and the single `kind_badge` live in the shared part of `src/web/mod.rs`; `gaps.rs` now uses that copy (no behaviour change).
- `agent::check(step)` (a plain function, not a trait method) gives the transfer-table question or the self-check for graph-skill steps; `OfflineTutor::grade` grades against it. The result card re-derives its feedback through `Tutor::grade` from the stored choice; the outcome shown is the stored row's outcome, and `?result=` only decides whether the card is shown (a result code with no stored answer shows nothing, an unknown code shows an info alert).
- The profile switcher's `next` allow-list gained `/`, `/path` and `/path/versions` so it returns to the current page (a step check returns to `/path`). Existing targets are unchanged.
- The shell `Logo` link (now `/`) gained `max-lg:min-h-11`: it was the one control under 44 px at 390 px.
- Transfer-table text uses backticks; a `ui::inline_code` helper renders those spans as `<code>` on notes, questions, options and feedback.
- Story 4 note (left with `tickets.py note`): the check result card re-calls `Tutor::grade` on every view, and the evidence row stores only outcome, choice and note; story 4 should store the grade feedback and its source on the row before `ClaudeTutor` sits behind the trait.
- Browser checks ran on the built binary on port 3100 with a fresh DB (port 3000 untouched): widths `scrollWidth == innerWidth` at 1440 and 390 on `/`, `/path`, a check page and `/path/versions`; no visible control under 44 px at 390; JS on: submit stayed in the same document, navigated to `?result=`, console empty; JS off: plain post, 302, full load, result and explanation shown. Headless Chrome pauses `requestAnimationFrame` when the tab is `hidden`, which stops leptos_router's redirect after a server action; the harness brings the page to the front first.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- Context: an earlier quick pass in this run's predecessor applied patches (home "skipped" count when every step is done, no bad-step alert on an empty path, 44 px "Add gaps." link, the DiffCard "Go to path vN" label keyed to the current version, an unknown-step `gone` code, and the `path_map_and_step_content` test) but stopped on a full disk before logging its findings. Those patches were kept and are part of the diff this pass reviewed.
- verdicts: 5 findings — high 0, medium 1, low 3, false 1, maybe-false 0
- findings:
  - `[low]` `[patch]` `submit` redirected an unknown step key to `/path?error=gone`, not the `?error=invalid` the REQ-14 "Bad post" row names — restored `/path?error=invalid`; `/path` now uses a `path_error` map whose `invalid` text reads "That step is no longer on your path. Nothing was saved." (other codes fall back to `check_error`); removed the `gone` code; test updated.
  - `[low]` `[patch]` versions `pair()` accepted same-version and reversed pairs (`?from=1` on a one-version profile rendered "v1 to v1, 0 carried" instead of "Only one version so far."; `?from=2&to=1` swapped inserted/dropped) — `pair` now returns `None` unless `from < to`, so those show the bad-params alert and the latest pair (or "Only one version so far."); `?from=2&to=1` and `?from=2&to=2` added to the bad-params test. The `?to=1` sub-claim (from defaults to 0, alert shown) is consistent: v0 is not on the path.
  - `[medium]` `[patch]` `OfflineTutor::grade_now` told every wrong answer "That is the TypeScript instinct, and it does not hold here", untrue for `Transfers`/`New` concepts and labelled `source: graph` — the instinct wording now applies only to `GapKind::FalseFriend`; other wrong answers read "Not quite. {difference}"; unit test asserts the split.
  - `[false]` `[reject]` result card feedback can disagree with the stored grade because `latest` re-calls `Tutor::grade` — with `OfflineTutor`, the only Tutor this story ships, grading is deterministic, so card and stored outcome always agree; the `ClaudeTutor` risk is story 4's, recorded as a note on story 4 and in Implementation Notes.
  - `[low]` `[patch]` explanation `<textarea>` had no `maxlength` though the label says up to 500 characters — added `maxlength="500"`; the server check stays.

## Design Notes

- **Steps with no transfer concept** (the grafted Rust node `skill:5000` is step 1 of Sam's path; every step of a non-Rust goal is a graph skill): they have no question, yet the next step must be checkable or the dashboard is stuck. `OfflineTutor` gives them a self-check: question "Have you worked through {title}?" with options `["Yes, I can use it", "Not yet"]`, answer 0, graded `Correct`/`Incorrect` like any check and labelled `source: graph`. Keep this in `agent.rs`, not in `transfer.rs`. The page shows the step's graph-node chip and no snippets.
- **One explanation field:** REQ-14's explanation field and "attach evidence note" are the same textarea ("Why? (optional)"), stored as the evidence row's `note` (mockup 06 shows one field). Story 4 grades it.
- **Step addressing:** pages use the 1-based position `n` in the current version (`/path?step=n`, `/path/steps/:n/check`, per EXPERIENCE IA). The form posts the stable `StepKey` (hidden `step`), so a version change between render and post cannot misfile evidence; the server finds the key in the current version and redirects to its current position.
- **Result display:** redirect with a fixed code (`result=correct|wrong`, `error=invalid|long|server`), rendered from fixed maps like story 7's flashes; never echo user text into an alert. The explanation is shown back from the stored latest evidence row for that step, escaped.
- **Dashboard counts:** head start = `gap::head_start`; progress = Done states / `steps.len()` of the current version; next step = `progress::next_step` (PendingReview cannot occur offline).
- **Carried over** = steps Done in `derive_states(from)` that are `Kept` in `diff(from, to)`. Versions list shows numbers, goal labels and a Compare link (`from=n-1&to=n`); no timestamps needed.
- **Tutor trait shape** (sketch, adjust freely):
  ```rust
  pub type TutorFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
  pub trait Tutor: Send + Sync {
      fn note<'a>(&'a self, step: &'a Step) -> TutorFuture<'a, Note>;
      fn grade<'a>(&'a self, step: &'a Step, choice: usize) -> TutorFuture<'a, Grade>;
  }
  ```

## Verification

**Commands:**
- `cargo test --features ssr` -- expected: all pass (story 1 units, existing and new `tests/web.rs`).
- `cargo clippy --all-targets --features ssr -- -D warnings` -- expected: no warnings.
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` -- expected: no warnings.
- `cargo fmt --check` -- expected: clean.
- `cargo leptos build` -- expected: success.
- `git diff --quiet 578d5f8c7ae00eaf16ca315e2aac08122f162b90 -- skills.json migrations/0001_init.sql src/graph.rs src/transfer.rs src/gap.rs src/profile.rs` -- expected: exit 0; `git diff 578d5f8c -- src/path.rs src/progress.rs` shows no logic change.
- `grep -n "(planned)" README.md` -- expected: no match on the profile, gaps, path or progress rows or their routes/modules.
- `git log --grep="Decision: D4" --oneline` and `--grep="Decision: D6"` -- expected: list this story's commit.

**Manual checks:**
- Second server (port 3100): JS off, answer the next step's check correctly, `/` shows the following step with done +1; remove a gap, `/path/versions` shows kept/dropped/inserted and carried count. JS on: same check, console clean.
- Headless Chrome at 390x844 and 1440x900 on `/`, `/path`, a check page, `/path/versions`: `scrollWidth <= innerWidth`; no visible control under 44 px at 390.

## Auto Run Result

Status: built

**Summary:** Story 3 adds the dashboard (`/`), the path map and step page (`/path`), the step check with `submit_check` graded through the server-only `Tutor` trait (`OfflineTutor`, `source: graph`), the insert-only `evidence` table, and the version diff page (`/path/versions`) with carried-over counts. The code landed in `f002cee`, and the D4/D6 work-log commit is `4627de8`. This run resumed at review after the previous run stopped on a full disk. It compiled and verified that run's uncommitted review patches, ran a fresh quick review, and applied four more patches.

**Files changed in this review commit:**
- `src/agent.rs`: false-friend-only "TypeScript instinct" feedback, plus a unit assert.
- `src/web/check.rs`: unknown step key redirects to `/path?error=invalid`; `maxlength="500"` on the explanation.
- `src/web/path.rs`: `path_error` map for `/path`; no bad-step alert on an empty path; 44 px "Add gaps." link.
- `src/web/home.rs`: the all-done card says how many skipped steps are not counted as done.
- `src/web/versions.rs`: `pair` requires `from < to`; the DiffCard button label is keyed to the current version.
- `tests/web.rs`: `path_map_and_step_content`, the skipped-aware all-done test, the redirect code, and extra bad version pairs.

**Review findings:** 5 findings. 4 patches (1 medium, 3 low), 0 deferred, 1 rejected (`false`: re-grading on view is deterministic with `OfflineTutor`; the story 4 risk is left as a note on story 4).

**Follow-up review recommended:** false. Patched counts by verdict: high 0, medium 1, low 3.

**Verification:**
- `cargo test --features ssr`: 33 unit tests and 29 web tests pass.
- `cargo clippy --all-targets --features ssr -- -D warnings`: clean.
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `cargo leptos build`: success.
- Regenerating `static/app.css` with `bin/tailwindcss` gives no change.
- The protected files are unchanged since the baseline (`git diff --quiet` exit 0); `src/path.rs` and `src/progress.rs` are untouched.
- The only `(planned)` markers in the README are agent and chat items.
- `Decision: D4` and `Decision: D6` both list `f002cee`.
- `OfflineTutor` appears only in `AppState::new`.

**Residual risks:** The browser checks (widths, 44 px tap targets, JS on and off) were not re-run after this pass's markup patches. The patches add one attribute and reuse existing classes, the CSS is unchanged, and the previous run's browser checks passed.
