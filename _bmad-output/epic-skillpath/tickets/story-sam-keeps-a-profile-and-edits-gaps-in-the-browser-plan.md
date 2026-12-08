---
title: 'Sam keeps a profile and edits gaps in the browser'
type: feature
ticket: '2'
created: '2026-12-08'
status: blocked
baseline_revision: 'b030806b3b7d729a68b7cd0dbbeed075e211dd61'
route: full
route_source: auto
risk: medium
review: ''
review_source: ''
lenses_ran: []
review_loop_iteration: 0
followup_review_recommended: false
context:
  - _bmad-output/ux-mockups-v2/DESIGN.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
  - _bmad-output/ux-mockups-v2/mockups/02-profile.html
  - _bmad-output/ux-mockups-v2/mockups/03-gaps.html
  - _bmad-output/ux-mockups-v2/mockups/09-phone.html
  - .worklog/README.md
  - README.md
warnings: [oversized]
deferred: []
blocked_at: "2026-12-09"
blocked_reason: "implementation verification failed: static/app.css not generated (permission policy denied running the Tailwind standalone binary bin/tailwindcss); REQ-48 width check and the D1/D5 commit are pending"
---

<intent-contract>

## Intent

**Traces:** REQ-01, REQ-02, REQ-03, REQ-04, REQ-07, REQ-08, REQ-19, REQ-48; INV-3, INV-5, INV-8, INV-9, INV-10

**Problem:** The planner core from story 1 has no user surface: `cargo run` only prints a summary, so nobody can keep a profile or see and edit gaps.

**Approach:** An axum server (D1) renders askama templates in the shadcn look, styled with a Tailwind standalone CLI build that is committed as `static/app.css`, and stores profiles and path versions in SQLite through sqlx (D5). Two screens, `/profile` and `/gaps`, plus a profile switcher. Every action is a plain form post followed by a 303 redirect.

## Boundaries & Constraints

**Always:**
- INV-3: read `ANTHROPIC_API_KEY` once at startup, only as "present or not". The value is never stored, logged, rendered or written to the database.
- INV-5: every profile and gap action works with JavaScript off: `POST`, then `303` to a `GET`. A validation failure re-renders the form with status 422. htmx is loaded with `defer`, and no feature depends on it.
- INV-8: README Run it locally names the real port (3000) and database file. The *(planned)* markers on the run instructions, `/profile` and `/gaps` are removed. Tests and Repository layout describe the new files.
- INV-9: add D1 and D5 to `.worklog/README.md` in this code's commit, with `Decision: D1` and `Decision: D5` trailers.
- INV-10: `cargo clippy --all-targets -- -D warnings` is clean, with no `unwrap`/`expect` outside `#[cfg(test)]` and `tests/`.
- Path versions are append-only rows: insert only, never update or delete. A version is stored as `(profile_id, number, goal, gaps)` and rebuilt with `PathVersion::build`.
- A fresh clone runs with `cargo run` and no extra tools: `static/app.css` and `static/vendor/htmx.min.js` are committed. The Tailwind binary is not committed.

**Never:**
- Planner results from story 1 change (`src/graph.rs`, `transfer.rs`, `gap.rs`, `path.rs`, `progress.rs` logic), or `skills.json` changes.
- Story 3: the `/path` map, step checks, the `/path/versions` diff page, the dashboard at `/`, evidence storage.
- Story 4: any LLM or HTTP client call. Story 5: the Tutor panel, Cmd+K, SSE, slash commands, "I know this" buttons, proposals.
- Story 6: AGENTS.md, the demo script, or deleting the worklog example block.
- Node, npm, a CDN, web fonts or a JavaScript build step.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-19 | Start with no key | No env vars, empty DB | Every page returns 200 and the sidebar shows "Offline mode" | No error page or error log |
| REQ-01 | Seed | Empty DB | One profile "Sam (demo)": TypeScript 4, JavaScript 4, React.js 3, Node.js 3; goal Stack: Rust; path v1 stored | Seeding runs only when the profiles table is empty |
| REQ-02 | Create profile | `POST /profiles` with a valid form | Second profile stored, with path v1; it becomes the selected profile; 303 to `/profile` | Invalid -> 422, as in REQ-04 |
| REQ-02 | Switcher | Two profiles | The switcher lists both; `POST /profile/select` sets the `profile` cookie, then 303 | Unknown or missing cookie id -> the first profile |
| REQ-02 | Restart | Reopen the same DB file | Same profiles, skills, goals and path versions | Migrations are idempotent |
| REQ-03 | Goal kinds | Save Role "Backend developer", then Project "axum API", then Stack Rust | Each kind and value is shown after reload | Role or Project text empty -> "Enter a goal." |
| REQ-04 | Bad years | Years = 99 on one row | 422; "Years must be 0 to 50." under that field with `aria-invalid`; every entered value kept | Also: missing level, unknown skill, duplicate skill, empty name |
| REQ-02 | Unchanged goal | Save with the same goal | Profile saved; no new path version | Deferred item from story 1 |
| REQ-02 | Goal change | Stack Rust -> Stack Golang | Path version n+1 created with `PathEdit::ChangeGoal` | Unknown skill id -> field error |
| REQ-07 | Head start | `GET /gaps` for Sam | "Head start: N of M concepts already covered" appears before the gap table | Goal with no graph node -> 0 of 0, with "Add gaps by hand." |
| REQ-08 | Remove gap | `POST /gaps/remove`, `gap=concept:ownership` | Version n+1 without that gap; 303 to `/gaps` with a "Path v{n+1} created." alert | Gap not present -> 303 with an error alert, no version |
| REQ-08 | Add gap | `POST /gaps/add`, `gap=skill:52` | Version n+1 including the gap | Already present or unknown -> error alert, no version |

</intent-contract>

## Code Map

- `src/main.rs`: replace the summary binary. Load `skills.json`, open `sqlite://skillpath.db?mode=rwc`, run migrations, seed, compute `agent_on`, bind `0.0.0.0:3000`, print `skillpath: offline mode` or `skillpath: agent key found` and `Listening on http://localhost:3000`. Startup errors print to stderr and exit non-zero.
- `src/lib.rs`: add `pub mod db; pub mod web;`. Update the module doc: the six core modules stay pure, and `db` and `web` are the adapters.
- Core APIs to reuse, unchanged:
  - `profile::{Profile, ClaimedSkill, Level, Goal}`: `ClaimedSkill.years` is `u8`.
  - `gap::{Gap, head_start, goal_node}`: `Gap` Displays as `skill:26` or `concept:ownership`, and `Gap::concept(key)` validates a key.
  - `path::{PathVersion::build, PathHistory::{new, from_versions, apply, current}, PathEdit}`.
  - `graph::{SkillGraph::{skills, get, name, contains}, SkillId::*}` and `transfer::{TABLE, concept}`.
  - `Step.title` and `Step.kind()` give the gap row's title and kind badge. `Goal`, `Gap` and `SkillId` are serde types, so store them as JSON text.
- `Cargo.toml`: add the dependencies:
  - axum 0.8, tokio (macros, rt-multi-thread, net), askama 0.16 (render to `String`, return `Html`);
  - sqlx 0.9 (sqlite, runtime-tokio, migrate, macros), axum-extra 0.12 (cookie), tower-http 0.7 (fs).
  - Dev-dependencies: tower (util), http-body-util, tempfile.
- `.gitignore`: already ignores `*.db`. Add `/bin/` for the Tailwind binary.
- Mockups: 02-profile and 03-gaps are the visual target. Leave out their Tutor panel, paste-evidence card, "I know this" buttons and proposal banners.

## Tasks & Acceptance

**Execution:**
- [ ] `migrations/0001_init.sql`:
  - `profiles(id INTEGER PK, name TEXT, goal TEXT json)`;
  - `claimed_skills(profile_id, position, skill_id, level, years, note NULL)`;
  - `path_versions(profile_id, number, goal TEXT json, gaps TEXT json, created_at, PRIMARY KEY(profile_id, number))`.
- [ ] `src/db.rs`:
  - `Db` wraps a `SqlitePool`, with `open(url)` that runs `sqlx::migrate!()` and seeds an empty DB;
  - `list_profiles`, `load_profile(id) -> (Profile, PathHistory)`, `create_profile`, `save_profile`, `append_version`.
  - Use runtime `sqlx::query`/`query_as`, not `query!`, so a clone builds with no `DATABASE_URL`.
  - `DbError` uses thiserror. The seed and new profiles get v1 from `PathHistory::new`.
- [ ] `src/web.rs`, or `src/web/` if it grows past about 400 lines:
  - `AppState { db, graph: Arc<SkillGraph>, agent_on: bool }` and `pub fn router(state) -> Router`.
  - Routes:
    - `GET /`: 303 to `/profile`.
    - `GET /profile`.
    - `POST /profile`: save the selected profile.
    - `GET /profile/new` and `POST /profiles`.
    - `POST /profile/select`.
    - `GET /gaps`, `POST /gaps/add` and `POST /gaps/remove`.
    - `/static` through `ServeDir`.
  - Parse the profile form from `Form<Vec<(String, String)>>`:
    - row fields `s{i}_skill`, `s{i}_level`, `s{i}_years`, `s{i}_note`, `s{i}_remove`;
    - one add row, `new_*`, stored when a skill is chosen;
    - goal fields `goal_kind` (role|project|stack), `goal_text` and `goal_skill`.
  - Validation: name 1 to 60 characters; level 1 to 5 ("Choose a level from 1 to 5."); years 0 to 50 ("Years must be 0 to 50."); note up to 200 characters; skill in the graph and not duplicated; goal per kind.
  - Errors map to typed values; an internal error renders a plain 500 page with no secrets.
  - Gap removal and addition go through `PathHistory::apply` and then `db.append_version`.
  - The add-gap select lists the transfer concepts and graph skills that are not yet gaps.
- [ ] `templates/`:
  - `base.html`: the shell. The sidebar holds a profile switcher form, nav links (Profile, Gaps) and an "Offline mode" / "Agent on" card. Below `lg` it becomes a `<details>` menu.
  - `profile.html` (also used for a new profile), `gaps.html`, `error.html`.
  - `ui/` macros for button, badge, card, field and alert, as DESIGN.md Components.
  - Tables sit in an `overflow-x-auto` wrapper, so the page itself never overflows.
- [ ] `tailwind.config.js` plus `static/input.css`: the shadcn tokens from DESIGN.md (light, plus dark through `prefers-color-scheme`), with colours mapped to `hsl(var(--x) / <alpha-value>)`.
  - Build `static/app.css` with the Tailwind v3.4.17 standalone CLI, downloaded to `bin/tailwindcss` (git-ignored).
  - Commit the generated CSS.
- [ ] `static/vendor/htmx.min.js`: vendor htmx 2.0.11. `base.html` loads it with `defer`.
- [ ] `tests/web.rs`: integration tests that drive `router()` with `tower::ServiceExt::oneshot` on a tempfile DB, one per I/O Matrix row. The restart test reopens the same file. The INV-5 tests assert 303 plus `Location` for each POST.
- [ ] `README.md` (INV-8):
  - Run it locally: `http://localhost:3000`, the `skillpath.db` file in the working directory (git-ignored; delete it to reset), and the Tailwind rebuild command.
  - Remove the matching *(planned)* markers and say `/profile` and `/gaps` are built.
  - Fix the sqlx bullet: queries are checked at runtime, and migrations are embedded at compile time.
  - Update the Tests table and Repository layout.
- [ ] `.worklog/README.md`: add D1 (axum server-rendered with askama, the shadcn look via the Tailwind standalone CLI, vendored htmx) and D5 (SQLite via sqlx; runtime queries and append-only version rows) in template form, with Commits filled after the commit. Set the About Interface field to "Web UI, rendered on the server". Keep the example block.
- [ ] Commit the code, README and worklog together, ending with the trailers `Decision: D1` and `Decision: D5`.

**Acceptance Criteria:**
- REQ-19: WHEN `cargo run` starts in a fresh clone with no environment variables, skillpath shall print the URL and serve `/profile` and `/gaps` with status 200.
- REQ-48: WHEN `/profile` and `/gaps` render at 390 px and 1440 px widths, the page shall show no horizontal scrollbar.
- INV-3: WHEN the database file and the server log are searched for the key value used at startup, the search shall find no match.
- INV-8: WHEN `grep -n "(planned)" README.md` runs, no line shall mark the run port, `/profile` or `/gaps` as planned.
- INV-9: WHEN `git log --grep="Decision: D5" --oneline` runs, it shall list this story's commit; the same holds for D1.
- INV-10: WHEN `cargo clippy --all-targets -- -D warnings` runs, it shall report no warnings.

## Implementation Notes

- `static/app.css` is not generated yet: the Tailwind v3.4.17 binary is downloaded to `bin/tailwindcss`, but running it was blocked by the agent permission policy. Pending: `chmod +x bin/tailwindcss && bin/tailwindcss -c tailwind.config.js -i static/input.css -o static/app.css --minify`, then the REQ-48 screenshot check and the D1/D5 commit.
- Gap rows and the head start follow the mockup minus the Tutor items; the kind filter tabs and "Removed by you / Restore" row of 03-gaps are not built (not in the task list).

## Plan Change Log

## Review Triage Log

## Design Notes

- **Selected profile:** a `profile` cookie set by the switcher (`axum_extra::extract::CookieJar`). With no valid cookie, the lowest id is selected. There are no accounts (epic non-goal).
- **What creates a version:**
  - Gap add, gap remove, and a goal change on save create a version.
  - Skill edits alone do not, because the head start and skipped steps recompute live from the profile.
  - A save with an unchanged goal appends nothing. This settles story 1's deferred item.
- **Role and Project goals:** stored as free text. `goal_node` resolves them by skill name, or else gives no gaps, and the user adds gaps on `/gaps` (epic decision: offline, the user picks from the graph).
- **Form value for a gap:** `skill:<id>` or `concept:<key>`, the existing `Display`. Parse it in `web` with a small `FromStr`-style helper. Validate a concept with `Gap::concept`, and a skill with `graph.contains`.
- **Flash messages without JS:** redirect to `/gaps?created=N` or `/gaps?error=<code>`, and render the alert from a fixed code-to-message map, never from echoed text.

## Verification

**Commands:**
- `cargo test`: expected all pass, including `tests/web.rs` and story 1's unit tests unchanged.
- `cargo clippy --all-targets -- -D warnings`: expected no warnings.
- `git diff --quiet <baseline_revision> -- skills.json src/graph.rs src/transfer.rs src/gap.rs src/path.rs src/progress.rs src/profile.rs`: expected exit 0.
- `grep -n "(planned)" README.md`: expected no hits on the run port, `/profile` or `/gaps`.
- With `ANTHROPIC_API_KEY=sk-test-canary cargo run` serving a few requests, `grep -r sk-test-canary skillpath.db <log>`: expected no match. Use a temp copy of the DB.

**Manual checks:**
- Headless Chrome screenshots of `/profile` and `/gaps` at `--window-size=390,844` and `1440,900`: expected no clipped content and no horizontal scrollbar. Also compare `document.documentElement.scrollWidth <= innerWidth` through `--dump-dom` of a page script or the browser tools, when available.

## Auto Run Result

Status: blocked
Blocking condition: implementation verification failed: static/app.css not generated (permission policy denied running the Tailwind standalone binary bin/tailwindcss); REQ-48 width check and the D1/D5 commit are pending

- Implementation is in the working tree, uncommitted. The implementer reports `cargo test` passing (31 unit + 15 in `tests/web.rs`), clippy clean, the core files unchanged against the baseline, no `(planned)` hits for the port, `/profile` or `/gaps`, and the INV-3 canary check passing.
- To resume, with user approval: `chmod +x bin/tailwindcss && bin/tailwindcss -c tailwind.config.js -i static/input.css -o static/app.css --minify`, then run the 390/1440 px width check, commit with `Decision: D1` / `Decision: D5` trailers, fill in the worklog Commits fields, and re-run this build so review (step 4) happens.
- Review (step 4) has not run.
