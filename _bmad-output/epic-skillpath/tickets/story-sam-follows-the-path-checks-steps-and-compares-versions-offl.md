---
id: 3
type: story
title: "Sam follows the path, checks steps and compares versions offline"
parent: epic-skillpath
covers: [REQ-10, REQ-13, REQ-14, REQ-16, REQ-17, REQ-20, REQ-48]
okrs: []
invariants: [INV-2, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10]
context: [_bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, _bmad-output/ux-mockups-v2/DESIGN.md, _bmad-output/ux-mockups-v2/EXPERIENCE.md, _bmad-output/ux-mockups-v2/mockups/01-dashboard.html, _bmad-output/ux-mockups-v2/mockups/04-path.html, _bmad-output/ux-mockups-v2/mockups/05-path-versions.html, _bmad-output/ux-mockups-v2/mockups/06-step-check.html, _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, .worklog/README.md, README.md]
after: [7]
refined: true
hitl: false
risk: medium
---

# Sam follows the path, checks steps and compares versions offline

## Description

With no key, all five capabilities now work: Sam opens the path map and a step, answers its check, sees the step done and the next step on the home screen, and compares two path versions. The pages are Leptos routes inside story 7's app shell, and every state change is a server function behind an `ActionForm`. The `Tutor` trait lands here with `OfflineTutor`, which writes the transfer-table notes labelled `source: graph`. Carries worklog decision D4 (own `Tutor` trait with bounded tool loop and offline fallback, per the tech evaluation) and D6 (trailer only; logged in story 1).

## Requirements

- **D1 — Leptos pages:** skillpath shall render `/`, `/path`, the step page and `/path/versions` as Leptos SSR routes inside the app shell.
- **REQ-14 — Check form:** The step check shall post through a `submit_check` server function behind an `ActionForm`.
- **REQ-10 — Path map:** WHEN Sam opens `/path`, skillpath shall show every step of the current version in prerequisite order with its state.
- **REQ-10 — Step content:** WHEN Sam opens a step, skillpath shall show its title, known anchor, difference, GapKind badge, check question, cited nodes and reference link.
- **REQ-13 — Check grading:** WHEN Sam submits a multiple-choice check, skillpath shall show correct or wrong graded from the transfer table.
- **REQ-14 — Evidence log:** WHEN Sam submits a check, skillpath shall append the answer to the evidence log for that profile.
- **REQ-14 — Explanation field:** The step check shall offer a free-text explanation field beside the multiple-choice answer.
- **REQ-14 — Attach evidence:** WHEN Sam attaches a free-text evidence note to a step, skillpath shall store it with the answer.
- **REQ-16 — Next step:** WHEN the home screen renders, skillpath shall show the first step that is neither done nor skipped.
- **REQ-16 — Head start on home:** WHEN the home screen renders, skillpath shall show the head start count.
- **REQ-16 — Progress count:** WHEN the home screen renders, skillpath shall show the count of done steps out of the path total.
- **REQ-17 — Version diff:** WHEN Sam opens `/path/versions` for two versions, skillpath shall list kept, dropped and inserted steps.
- **REQ-17 — Carried progress shown:** WHEN Sam opens a version diff, skillpath shall show how many done steps carried over.
- **REQ-20 — Source badge:** skillpath shall label every `OfflineTutor` note `source: graph`.
- **Tutor seam (D4):** The web layer shall obtain every note and grade through the `Tutor` trait, never from `OfflineTutor` directly.
- **REQ-48 — Responsive layout:** The dashboard, path, step check and version diff pages shall show no horizontal overflow at 1440 px and 390 px.
- **INV-5 — Offline capabilities:** WHILE no key is set and JavaScript is off, skillpath shall run all five capabilities end to end.
- **INV-5 — Check without JS:** WHILE JavaScript is off, the check `ActionForm` shall complete as a plain form post and redirect.
- **Tutor seam (server only):** The `Tutor` trait and `OfflineTutor` shall compile under the `ssr` feature, never into the WASM bundle.
- **INV-10 — Clippy both targets:** `cargo clippy` shall report no warnings with `--features ssr` and with `--features hydrate --target wasm32-unknown-unknown`.
- **INV-9 — Worklog entry:** The first commit carrying the `Tutor` trait shall add D4 to `.worklog/README.md` with a `Decision: D4` trailer.
- **INV-9 — D6 trailer:** The commits carrying version and progress pages shall end with a `Decision: D6` trailer.
- **INV-8 — README table:** The story's commit shall update the five-capabilities table routes and modules to match the app.
- **INV-8 — README markers:** The story's commit shall remove the *(planned)* markers for the shipped routes and modules.

## Invariants & Boundaries

- Binding invariants: `INV-2` (planner owns the path), `INV-4` (no error page on agent failure), `INV-5` (offline baseline), `INV-7` (versions append-only), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: profile and gap behaviour from stories 2 and 7; story 7's app shell and `ui` module (extend, do not fork).
- Out: `ClaudeTutor`, the Tutor chat panel, slash commands.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-10 | Open `/path` for Sam | Steps in prerequisite order; known steps show "you know this from TypeScript" | Manual |
| REQ-13, REQ-14 | Answer the next step's check correctly | "Correct" shown; evidence row added; step state Done | Integration test |
| REQ-13 | Wrong answer | "Wrong" shown; step stays Todo; evidence row added | Integration test |
| REQ-16 | After the correct answer, open `/` | Next step is the following Todo step; done count went up by one | Manual |
| REQ-17 | Remove a gap, open `/path/versions?from=1&to=2` | Kept, dropped and inserted rows; done steps carried over | Integration test |
| REQ-20 | Any note on a step | `source: graph` badge | Manual |
| INV-5 | JavaScript off, no key | Profile, gaps, path, check and version diff all work | Browser check |
| INV-5 | JavaScript on | The check saves with no hydration warning in the console | Browser check |
| INV-10 | Both clippy commands | No warnings | CLI |
| REQ-48 | 390 px and 1440 px widths | No horizontal scrollbar on `/`, `/path`, a step check and `/path/versions` | Browser check |
| INV-8 | `grep -n "(planned)" README.md` | No marker left on the capability rows for profile, gaps, path or progress | CLI |
| INV-9 | `git log --grep="Decision: D4" --oneline` | Lists this story's commit | CLI |

Handoff: story 4 grades the explanation field added here; story 5 docks the Tutor panel on these pages.

Verify: with no key, `cargo leptos serve`, and JavaScript off, answer a check on the next step; the dashboard shows the following step, and the version diff after a gap edit shows kept, dropped and inserted steps with done steps carried over.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- decision — _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, section Decision
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#information-architecture, _bmad-output/ux-mockups-v2/DESIGN.md, section Components
- design — _bmad-output/ux-mockups-v2/mockups/01-dashboard.html, _bmad-output/ux-mockups-v2/mockups/04-path.html, _bmad-output/ux-mockups-v2/mockups/05-path-versions.html, _bmad-output/ux-mockups-v2/mockups/06-step-check.html
- architecture — _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, sections Recommendation and Revision 2: agentic chat (D4)
- template — .worklog/README.md, section Decisions

## Notes

- Decision: 2026-12-09: re-sliced for the Leptos frontend (decision record): pages are Leptos routes and `ActionForm` server functions instead of askama templates and form routes; now after story 7 (replan).
- Decision: 2026-12-09: if story 7's 01:30 CET gate fails, this story reverts to its 2026-12-08 askama wording in git history (replan).
- Orchestrator 2026-12-09 01:30: port 3000 is held by the user's preview (cargo leptos serve). For browser checks run a second server on another port, e.g. LEPTOS_SITE_ADDR=127.0.0.1:3100 with a separate target dir if needed; never stop the 3000 server.
