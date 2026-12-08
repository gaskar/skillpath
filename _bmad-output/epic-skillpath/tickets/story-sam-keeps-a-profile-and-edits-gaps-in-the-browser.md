---
id: 2
type: story
title: "Sam keeps a profile and edits gaps in the browser"
parent: epic-skillpath
covers: [REQ-01, REQ-02, REQ-03, REQ-04, REQ-07, REQ-08, REQ-19, REQ-48]
okrs: []
invariants: [INV-3, INV-5, INV-8, INV-9, INV-10]
context: [_bmad-output/ux-mockups-v2/DESIGN.md, _bmad-output/ux-mockups-v2/EXPERIENCE.md, _bmad-output/ux-mockups-v2/mockups/02-profile.html, _bmad-output/ux-mockups-v2/mockups/03-gaps.html, _bmad-output/ux-mockups-v2/mockups/09-phone.html, .worklog/README.md, README.md]
after: [1]
refined: true
hitl: false
risk: medium
---

# Sam keeps a profile and edits gaps in the browser

## Description

`cargo run` with no settings serves the app in the shadcn look, stores data in SQLite, and shows the first two capabilities: Sam sees the seeded profile, creates one more, sees his head start, then removes one gap and adds one, each edit creating a path version. Carries worklog decisions D1 (Rust + axum server-rendered UI with the shadcn look via askama and the Tailwind standalone CLI) and D5 (SQLite via sqlx).

## Requirements

- **REQ-19 — Offline start:** IF `ANTHROPIC_API_KEY` is absent at startup, THEN skillpath shall serve every page in offline mode without an error.
- **REQ-01 — Seeded persona:** WHEN skillpath starts on an empty database, skillpath shall seed one TypeScript-developer profile with goal Stack: Rust.
- **REQ-02 — Profile storage:** WHEN Sam saves a profile, skillpath shall store each skill's level 1-5, years, optional note and the goal in SQLite.
- **REQ-02 — Create profile:** WHEN Sam submits the new-profile form, skillpath shall create a second profile.
- **REQ-02 — Profile switcher:** The profile switcher shall list every stored profile.
- **REQ-02 — Restart survives:** WHEN skillpath restarts, skillpath shall show the same profiles, gaps and path versions as before.
- **REQ-03 — Goal kinds:** The profile form shall accept a goal of kind Role, Project or Stack.
- **REQ-04 — Profile validation:** IF a profile field is invalid, THEN skillpath shall show the message under that field and keep the entered values.
- **REQ-07 — Head start:** WHEN the gaps page renders, skillpath shall show the count of path concepts already covered before the gap list.
- **REQ-08 — Remove gap:** WHEN Sam removes a gap, skillpath shall create a new path version without that gap.
- **REQ-08 — Add gap:** WHEN Sam adds a skill as a gap, skillpath shall create a new path version including that gap.
- **REQ-48 — Responsive layout:** The profile and gaps pages shall show no horizontal overflow at 1440 px and 390 px viewport widths.
- **INV-5 — Forms without JavaScript:** WHILE JavaScript is off, every profile and gap action shall complete through a plain form post and redirect.
- **INV-9 — Worklog entries:** The first commit carrying this code shall add D1 and D5 to `.worklog/README.md` with `Decision: D1` and `Decision: D5` trailers.
- **INV-8 — README run section:** The story's commit shall make `README.md` Run it locally true, with the real port and database location.
- **INV-8 — README markers:** The story's commit shall remove the *(planned)* markers for the run instructions, `/profile` and `/gaps`.

## Invariants & Boundaries

- Binding invariants: `INV-3` (no secrets), `INV-5` (offline baseline), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: planner results from story 1; `skills.json`.
- Out: path map, step checks, version diff page, the Tutor panel.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-19, REQ-01 | Fresh checkout, no env vars, `cargo run` | App serves; Sam (demo) exists with goal Stack: Rust | Manual / integration test |
| REQ-02 | Create a second profile, restart | Both profiles listed after restart | Manual |
| REQ-03 | Save a Role, a Project and a Stack goal in turn | Each goal kind is stored and shown after reload | Integration test |
| REQ-04 | Years = 99 | "Years must be 0 to 50." under the field; other values kept | Integration test |
| REQ-07 | Open `/gaps` for Sam | Head start count shown above the gap list | Manual |
| REQ-08 | Remove one gap, add one skill | Two new path versions recorded | Integration test |
| REQ-48 | 390 px and 1440 px widths | No horizontal scrollbar on `/profile` and `/gaps` | Browser check |
| INV-8 | `grep -n "(planned)" README.md` | No marker left on the port, `/profile` or `/gaps` | CLI |
| INV-3 | `grep` the database file and logs for the key value | No match | CLI |
| INV-9 | `git log --grep="Decision: D5" --oneline` | Lists this story's commit | CLI |

Verify: on a fresh clone with no env vars, `cargo run`, open the printed URL, create a profile, remove a gap and add a skill on `/gaps`, restart, and see all changes kept.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- design — _bmad-output/ux-mockups-v2/DESIGN.md, sections Components and Tailwind build
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#foundation, _bmad-output/ux-mockups-v2/EXPERIENCE.md#state-patterns
- design — _bmad-output/ux-mockups-v2/mockups/02-profile.html, _bmad-output/ux-mockups-v2/mockups/03-gaps.html, _bmad-output/ux-mockups-v2/mockups/09-phone.html
- template — .worklog/README.md, section Decisions

## Notes

- Setup folded in (user brief): axum, tokio, askama and sqlx with SQLite migrations; the Tailwind standalone CLI generating the stylesheet from templates; the vendored htmx file served as a static asset. The SQLite database file stays out of git.
- Open question: only the Stack goal picker is mocked; how Role and Project goals map to graph nodes is unsettled (owner: user). Store all three kinds; gaps for Role and Project follow the user's answer.
- From story 1 review: PathHistory::propose appends an identical version on ChangeGoal to the current goal; the goal form should treat an unchanged goal as a no-op (see deferred-work.md).
