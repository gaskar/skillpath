---
id: 7
type: story
title: "Sam's profile and gaps pages run on Leptos in the shadcn look"
parent: epic-skillpath
covers: [REQ-01, REQ-02, REQ-03, REQ-04, REQ-07, REQ-08, REQ-19, REQ-48]
okrs: []
invariants: [INV-3, INV-5, INV-8, INV-9, INV-10]
context: [_bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, _bmad-output/epic-skillpath/tickets/story-sam-keeps-a-profile-and-edits-gaps-in-the-browser-plan.md, _bmad-output/ux-mockups-v2/DESIGN.md, _bmad-output/ux-mockups-v2/EXPERIENCE.md, _bmad-output/ux-mockups-v2/mockups/02-profile.html, _bmad-output/ux-mockups-v2/mockups/03-gaps.html, _bmad-output/ux-mockups-v2/mockups/09-phone.html, .worklog/README.md, README.md]
after: [2]
refined: true
hitl: false
risk: high
---

# Sam's profile and gaps pages run on Leptos in the shadcn look

## Description

Story 2's `/profile`, `/profile/new` and `/gaps` move from unstyled askama pages to Leptos 0.8 SSR with hydration on axum, built by cargo-leptos, in the shadcn look inside the app shell, on story 2's unchanged SQLite layer. Every state change is a server function behind an `ActionForm` that works with JavaScript off and on. Toolchain setup is folded in and runs without a person. Carries worklog decision D1 in its revised form (decision record) and ends at an explicit 01:30 CET fallback gate.

## Requirements

Setup and gate

- **D1 — Toolchain:** The builder shall install the `wasm32-unknown-unknown` target and cargo-leptos 0.3.13 with the decision record's two install commands.
- **D1 — Pinned versions:** The crate shall depend on leptos, leptos_axum, leptos_router and leptos_meta 0.8, never 0.9 pre-releases.
- **D1 — Feature split:** The crate shall build a `ssr` server feature and a `hydrate` WASM feature, with sqlx and `Db` only under `ssr`.
- **D1 — Fallback gate:** WHEN 01:30 CET arrives, the cargo-leptos build shall serve `/profile` from the shared `Db`.
- **D1 — Gate form:** WHEN 01:30 CET arrives, one `ActionForm` shall save successfully with JavaScript off and with JavaScript on.
- **D1 — Gate failure:** IF the 01:30 CET gate fails, THEN the builder shall stop the Leptos port.
- **D1 — Askama kept:** IF the 01:30 CET gate fails, THEN the builder shall keep story 2's askama pages.
- **D1 — Fallback scope:** IF the gate fails, THEN this story shall deliver the styling, width check, README and D1 entry on the askama pages instead.

Pages

- **REQ-19 — Offline start:** IF `ANTHROPIC_API_KEY` is absent at startup, THEN `cargo leptos serve` shall serve every page in offline mode without an error.
- **REQ-01 — Seeded persona:** WHEN skillpath starts on an empty database, skillpath shall show the seeded "Sam (demo)" profile with goal Stack: Rust.
- **REQ-02 — Profile save:** WHEN Sam saves the profile form, the `save_profile` server function shall store each skill's level, years, note and the goal.
- **REQ-02 — Create profile:** WHEN Sam submits the new-profile form, the `create_profile` server function shall create and select a second profile.
- **REQ-02 — Profile switcher:** The sidebar profile switcher shall list every stored profile.
- **REQ-02 — Select profile:** WHEN Sam picks a profile in the switcher, the `select_profile` server function shall select it.
- **REQ-02 — Restart survives:** WHEN skillpath restarts, skillpath shall show the same profiles, gaps and path versions as before.
- **REQ-03 — Goal kinds:** The profile form shall accept a goal of kind Role, Project or Stack.
- **REQ-03 — Goal field without JS:** WHILE JavaScript is off, the profile form shall let Sam enter each goal kind without CSS `:has()`.
- **REQ-04 — Profile validation:** IF a profile field is invalid, THEN the page shall show story 2's message under that field and keep the entered values.
- **REQ-07 — Head start:** WHEN `/gaps` renders, skillpath shall show the head start count before the gap list.
- **REQ-08 — Remove gap:** WHEN Sam removes a gap, the `remove_gap` server function shall create a new path version without that gap.
- **REQ-08 — Add gap:** WHEN Sam adds a skill as a gap, the `add_gap` server function shall create a new path version including that gap.
- **REQ-08 — Version conflict:** IF two saves race for the same path version number, THEN skillpath shall show an error alert instead of a 500 page.

Look and shell

- **D1 — App shell:** Every page shall render inside an app shell whose sidebar holds the profile switcher and the Profile and Gaps links.
- **D1 — Top bar:** The app shell shall include a top bar with a status chip slot for later stories.
- **REQ-19 — Mode badge:** The app shell shall show an "Offline mode" or "Agent on" badge from the startup key check.
- **D1 — UI module:** The pages shall use a Rust `ui` module of hand-ported shadcn components: Button, Badge, Card, Field, Alert and Sheet.
- **D1 — Stylesheet:** The builder shall generate the committed `static/app.css` by running `bin/tailwindcss` with `content` scanning `src/**/*.rs`.
- **D1 — CSS served:** cargo-leptos shall serve `static/app.css` through `style-file` without downloading Tailwind.
- **REQ-48 — Responsive layout:** The `/profile`, `/profile/new` and `/gaps` pages shall show no horizontal overflow at 1440 px and 390 px viewport widths.
- **INV-5 — Forms without JavaScript:** WHILE JavaScript is off, every profile and gap action shall complete through a plain form post and redirect.
- **INV-5 — Forms with JavaScript:** WHILE JavaScript is on, every profile and gap action shall complete with no hydration panic.

Docs and trail

- **INV-9 — Worklog D1:** The first commit carrying Leptos code shall add the revised D1 entry to `.worklog/README.md` with a `Decision: D1` trailer.
- **INV-9 — About field:** The worklog About Interface field shall read "Web UI, server-rendered with Leptos and hydrated in WASM".
- **INV-8 — README run:** The story's commit shall make README Run it locally name `cargo leptos serve` and the two install commands.
- **INV-8 — README stack:** The story's commit shall replace the askama and htmx Stack lines with Leptos, cargo-leptos and the Tailwind CLI.
- **INV-8 — README note removed:** The story's commit shall remove the "Frontend change in progress" note from `README.md`.
- **INV-10 — Clippy both targets:** `cargo clippy` shall report no warnings with `--features ssr` and with `--features hydrate --target wasm32-unknown-unknown`.

## Invariants & Boundaries

- Binding invariants: `INV-3` (no secrets), `INV-5` (offline baseline), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: story 1's planner modules and `skills.json`; story 2's migrations, `Db` behaviour, validation messages and flash code-to-message map.
- Carry over from story 2: `tests/web.rs` cases on database and redirect behaviour, with request paths moved to server-function URLs; askama HTML-string assertions are replaced, not kept.
- Thrown away on success: `templates/`, the askama dependency, `static/vendor/htmx.min.js` and the `ServeDir` route.
- Out: dashboard, path, step check and version pages (story 3); the Tutor panel and SSE route (story 5); leptos-shadcn-ui and islands.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| D1 gate | 01:30 CET, `cargo leptos serve` | `/profile` shows Sam from the shared `Db`; one form saves with JS off and on | Browser check, recorded in the plan |
| D1 gate failure | Gate not met at 01:30 | Port stopped; askama pages styled and committed instead | Plan log |
| REQ-19, REQ-01 | Fresh clone, no env vars, `cargo leptos serve` | Pages return 200; "Offline mode" badge; Sam (demo) with Stack: Rust | Integration test + manual |
| REQ-02 | Create a second profile, switch, restart | Both profiles listed and selectable after restart | Integration test |
| REQ-03 | JS off; save Role, Project, then Stack goals | Each kind stored and shown after reload | Browser check |
| REQ-04 | Years = 99 | "Years must be 0 to 50." under the field; other values kept | Integration test |
| REQ-07 | Open `/gaps` for Sam | Head start count above the gap list | Manual |
| REQ-08 | Remove one gap, add one skill, JS off then JS on | One new path version per edit | Integration test + browser check |
| REQ-08 conflict | Two concurrent saves on one version | Error alert; no 500 | Integration test |
| REQ-48 | 390 px and 1440 px on `/profile`, `/profile/new`, `/gaps` | `scrollWidth <= innerWidth`; no horizontal scrollbar | Headless browser check |
| INV-5 | JS disabled in the browser | Every POST answers with a redirect and the change shows | Integration test + browser check |
| INV-10 | Both clippy commands from the decision record | No warnings | CLI |
| INV-8 | `grep -n -i "askama\|htmx\|Frontend change in progress" README.md` (on gate success) | No match; Run it locally names `cargo leptos serve` | CLI |
| INV-9 About | Open `.worklog/README.md` About | Interface reads the Leptos wording | Read |
| INV-9 | `git log --grep="Decision: D1" --oneline` | Lists this story's first Leptos commit | CLI |
| INV-3 | Start with a canary key; grep DB copy and log | No match | CLI |

Handoff: stories 3, 4 and 5 extend this story's app shell (sidebar and top-bar chip slot), `ui` module, `ssr`/`hydrate` feature split and server-function pattern.

Verify: on a fresh clone with the two install commands run and no env vars, `cargo leptos serve`, open `/profile` and `/gaps` with JavaScript off and then on, save the profile and add and remove a gap each way; the pages look like the mockups at 1440 and 390 px and a restart keeps every change.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- decision — _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, sections Decision, Consequences (fallback gate), Confirmation
- plan — _bmad-output/epic-skillpath/tickets/story-sam-keeps-a-profile-and-edits-gaps-in-the-browser-plan.md, sections I/O & Edge-Case Matrix and Design Notes
- design — _bmad-output/ux-mockups-v2/DESIGN.md, sections Components and Tailwind build
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#foundation, _bmad-output/ux-mockups-v2/EXPERIENCE.md#state-patterns
- design — _bmad-output/ux-mockups-v2/mockups/02-profile.html, _bmad-output/ux-mockups-v2/mockups/03-gaps.html, _bmad-output/ux-mockups-v2/mockups/09-phone.html
- template — .worklog/README.md, section Decisions

## Notes

- Decision: 2026-12-09: story added by replan for the Leptos frontend; it takes the styling, REQ-48 width check, D1 entry and review that story 2 moved out (user).
- Decision: 2026-12-09: setup is folded in and needs no person: the builder runs `rustup target add wasm32-unknown-unknown` and `cargo install cargo-leptos --locked --version 0.3.13` (user).
- Decision: 2026-12-09: the user approved running `bin/tailwindcss`; it is verified against the official v3.4.17 checksum (user).
- Decision: 2026-12-09: no plan checkpoint; risk high because the port and the gate decide the frontend for stories 3 to 5 (user).
- High-risk extra check: before closing, disable JavaScript in the browser and run every form on all three pages, then repeat with JavaScript on and watch the console for hydration warnings.
- Assumption: on a path-version number conflict, the server function retries once with the next number before showing the error alert.
- Open question: build the 03-gaps kind-filter tabs and the "Removed by you / Restore" row here? Not REQ lines; default out. Owner: user. Non-blocking.
- Open question: an empty Years field saves as 0 in story 2; keep that, or require a value? Owner: user. Non-blocking; keep story 2's behaviour until answered.
- Orchestrator 2026-12-09 00:30: toolchain already installed (wasm32-unknown-unknown target, cargo-leptos 0.3.13); Tailwind binary at bin/tailwindcss verified and approved. The fallback gate is a 60-minute time box from this story's start (~00:35, so ~01:35), not the clock time 01:30. Port 3000 is free.
