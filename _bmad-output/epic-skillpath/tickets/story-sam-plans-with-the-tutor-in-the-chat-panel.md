---
id: 5
type: story
title: "Sam plans with the Tutor in the chat panel"
parent: epic-skillpath
covers: [REQ-30, REQ-31, REQ-32, REQ-33, REQ-34, REQ-35, REQ-36, REQ-37, REQ-38, REQ-39, REQ-40, REQ-41, REQ-48]
okrs: []
invariants: [INV-1, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10]
context: [_bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, _bmad-output/ux-mockups-v2/EXPERIENCE.md, _bmad-output/ux-mockups-v2/DESIGN.md, _bmad-output/ux-mockups-v2/mockups/07-chat-states.html, _bmad-output/ux-mockups-v2/mockups/08-command-palette.html, _bmad-output/ux-mockups-v2/mockups/01-dashboard.html, _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, .worklog/README.md, README.md]
after: [4]
refined: true
hitl: false
risk: medium
---

# Sam plans with the Tutor in the chat panel

## Description

The Tutor becomes a pair-planner docked beside every page as a hydrated Leptos component in story 7's app shell: Sam asks about the selected step, watches tool rows and a streamed, cited answer arrive, and accepts or rejects proposals shown as dry-run diff cards; an accepted proposal creates a path version. Slash commands and the Cmd+K menu work with the agent off, so the chat has no powers the forms lack. Carries worklog decisions D4 and D6 (trailers only; entries logged earlier).

## Requirements

- **REQ-30 — Context chip:** WHEN Sam sends a Tutor message, skillpath shall attach the selected step, gap or version as a context chip.
- **REQ-30 — Entry points:** WHEN Sam clicks "Ask about this step", "I already know this" or "Explain in my terms", skillpath shall pre-fill the Tutor composer with that context.
- **REQ-31 — Streaming text:** WHILE the agent replies, skillpath shall stream reply text into the thread over server-sent events.
- **REQ-31 — SSE route:** skillpath shall serve the stream from a plain axum route `GET /chat/stream/{msg}` (axum 0.8 path syntax) beside the Leptos routes.
- **REQ-31 — SSE events:** The stream shall send the D4 event names `tool`, `token`, `done` and `error`.
- **REQ-31 — Hydrated reader:** WHILE JavaScript is on, the Tutor component shall read the stream with `EventSource`.
- **REQ-30 — Composer form:** The Tutor composer shall post through a server function behind an `ActionForm`.
- **REQ-33 — Accept form:** The Accept button shall post through a server function behind an `ActionForm` that works with JavaScript off.
- **REQ-34 — Reject form:** The Reject button shall post through a server function behind an `ActionForm` that works with JavaScript off.
- **REQ-31 — Tool rows:** WHILE the agent replies, skillpath shall add each finished tool call to the thread as a tool row with its timing.
- **REQ-31 — No-JS reply:** WHILE JavaScript is off, skillpath shall render the complete reply on the page after the message post.
- **REQ-32 — Proposal preview:** WHEN the Tutor proposes a path edit, skillpath shall show a diff card with the dry-run result before anything changes.
- **REQ-32 — Whole proposals only:** skillpath shall render a proposal card only after its reply validates against the graph.
- **REQ-33 — Accept:** WHEN Sam accepts a proposal, skillpath shall create a new path version.
- **REQ-33 — Version event:** WHEN a proposal creates a path version, skillpath shall add a version event to the thread linking to the diff.
- **REQ-34 — Reject:** WHEN Sam rejects a proposal, skillpath shall record the rejection.
- **REQ-34 — Path kept:** WHEN Sam rejects a proposal, skillpath shall leave the path version unchanged.
- **REQ-34 — Not re-proposed:** The Tutor shall not repeat a rejected proposal in the same thread.
- **REQ-35 — Out-of-date proposal:** IF the path changed after a proposal was made, THEN skillpath shall mark the card out of date.
- **REQ-35 — Re-check:** IF a proposal card is out of date, THEN skillpath shall offer a re-check button.
- **REQ-36 — Slash commands:** WHEN Sam sends `/explain`, `/quiz`, `/skip`, `/goal`, `/add-gap`, `/remove-gap`, `/evidence` or `/retry`, skillpath shall run it without the agent.
- **REQ-36 — Explain pair:** WHEN Sam sends `/explain` for a step, skillpath shall show the step's TypeScript and Rust snippet pair.
- **REQ-37 — Command menu:** WHEN Sam presses Cmd+K or opens `/palette`, skillpath shall list the Ask row, matching commands and go-to results.
- **REQ-37 — Palette without JS:** WHILE JavaScript is off, the `/palette` Leptos route shall render the command menu as a server page.
- **REQ-37 — Agent-off menu:** WHILE the agent is off, the command menu shall disable the Ask row with "Agent off. Graph answer below instead."
- **REQ-36 — Offline Tutor:** WHILE no key is set, the Tutor panel shall show the "Offline mode" info box and the slash-command placeholder.
- **REQ-36 — Empty thread:** WHILE the thread is empty, the Tutor panel shall show starter chips and "Changes only apply when you accept them."
- **REQ-38 — Memory:** The Tutor shall send the last 6 thread items with each agent turn.
- **REQ-39 — Thread persistence:** skillpath shall keep one Tutor thread per profile across restarts.
- **REQ-40 — Quiz before skip:** WHEN Sam asks to skip a step, the Tutor shall ask one quiz question before proposing its removal.
- **REQ-40 — Wrong quiz answer:** IF Sam answers the skip quiz wrongly, THEN skillpath shall keep the step and offer help.
- **REQ-41 — Change note:** WHEN a proposal creates a path version, skillpath shall show a "why the path changed" note on the version diff.
- **REQ-48 — Responsive Tutor:** Below 1280 px the Tutor panel shall open as a Sheet with no horizontal overflow at 390 px.
- **REQ-41 — Offline change note:** WHILE the agent is off, skillpath shall write the change note as a graph summary labelled `source: graph`.
- **INV-1 — Accept is a form:** The Tutor shall change state only through the Accept form post, never from a model reply.
- **INV-4 — Chat failure answer:** IF an agent turn fails, THEN skillpath shall show a graph answer in the thread.
- **INV-4 — Chat failure retry:** IF an agent turn fails, THEN skillpath shall keep the user message with a Retry button.
- **INV-9 — Trailers:** The story's commits carrying Tutor and version code shall end with `Decision: D4` and `Decision: D6` trailers.
- **INV-8 — README chat rows:** The story's commit shall make the README chat panel, `/palette` and `/chat/stream` rows match the app.
- **INV-8 — README markers:** The story's commit shall remove the *(planned)* markers for the chat panel, `/palette` and `/chat/stream`.

## Invariants & Boundaries

- Binding invariants: `INV-1` (agent never writes state), `INV-4` (no error page on agent failure), `INV-5` (offline baseline), `INV-7` (versions append-only), `INV-8` (README current), `INV-9` (decision trail), `INV-10` (idiomatic Rust)
- Must not change: form-based profile, gap and path flows from stories 2-3; `ClaudeTutor` failure handling from story 4.
- Must not change: story 7's app shell and `ui` module (extend, do not fork).
- Out: profile proposals from a pasted package.json or CV (parked in the epic); Leptos streaming server functions (not chosen in the decision record).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-30, REQ-31 | Key set; "Ask about this step" on step 4, ask why `a` is unusable | Context chip; tool rows; streamed answer citing nodes, badge `agent` | Manual |
| REQ-32, REQ-33 | "Can the path focus on an axum API?" then Accept | Diff card with dry-run footer; new version; version event in thread | Manual |
| REQ-34 | Reject a proposal | "Rejected" status; version count unchanged | Integration test |
| REQ-35 | Proposal made, then a gap edit, then open the card | Card shows out of date with re-check | Integration test |
| REQ-36 | No key; `/goal project "Rust web API with axum"` | Same proposal card labelled `source: graph` | Integration test |
| REQ-40 | `/skip` on a step, answer correctly, then wrongly on another | Removal proposal after correct; step kept and help offered after wrong | Integration test |
| REQ-37 | Cmd+K, type "own" | Ask row first, matching commands, go-to step results | Manual |
| REQ-39 | Restart the app | Thread still shows earlier messages, proposals and version events | Manual |
| REQ-31 | JavaScript off; send a message | Full reply rendered after the post | Browser check |
| REQ-31 | `curl -N /chat/stream/<id>` with `AGENT_FAULT=timeout` | `tool`/`token` events then `error` and `done`; no 500 | Integration test |
| REQ-33, REQ-34 | JavaScript off; Accept one proposal, Reject another | Each posts and redirects; one new version only | Integration test |
| REQ-37 | JavaScript off; open `/palette` | Command menu rendered by the server | Browser check |
| INV-10 | Both clippy commands (`ssr`; `hydrate` on wasm32) | No warnings | CLI |
| REQ-38 | Scripted fake model, 9-item thread | Request holds the last 6 items plus context | Unit test |
| REQ-41 | Accept a proposal, open its version diff, agent on then off | Change note shown; badge `agent`, then `source: graph` | Integration test |
| REQ-48 | 1024 px and 390 px widths | Tutor opens as a Sheet; no horizontal scrollbar | Browser check |
| INV-1 | Proposal shown, not accepted | Version count unchanged | Integration test |
| INV-8 | `grep -n "(planned)" README.md` | No marker left on the chat panel, `/palette` or `/chat/stream` rows | CLI |
| INV-4 | `AGENT_FAULT=timeout`, send a message | Graph answer with "Agent offline"; message kept with Retry | Integration test |

Verify: with a key, ask about a step and watch the streamed answer; change the goal by talking and accept, creating a new version; then with no key, `/goal` and `/skip` produce the same proposal cards labelled `source: graph`.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, section Requirements
- decision — _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, section Decision (Tutor streaming, Styling)
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#chat-concept-the-tutor-as-a-pair-planner, _bmad-output/ux-mockups-v2/EXPERIENCE.md#thread-item-kinds
- design — _bmad-output/ux-mockups-v2/EXPERIENCE.md#slash-commands-and-the-command-menu, _bmad-output/ux-mockups-v2/EXPERIENCE.md#key-flows
- design — _bmad-output/ux-mockups-v2/DESIGN.md, section Components (Tutor panel, message kinds)
- design — _bmad-output/ux-mockups-v2/mockups/07-chat-states.html, _bmad-output/ux-mockups-v2/mockups/08-command-palette.html, _bmad-output/ux-mockups-v2/mockups/01-dashboard.html
- architecture — _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md, section Revision 2: agentic chat

## Notes

- New pieces named by UX v2 (user brief): `chat_messages` and `proposals` tables, the axum SSE endpoint, the slash-command parser and the `/palette` Leptos route; the shared path edit and dry run already exist from story 1.
- Decision: 2026-12-09: re-sliced for the Leptos frontend: the Tutor panel and Cmd+K are hydrated Leptos components, forms are `ActionForm` server functions, and streaming keeps the axum SSE route per the decision record (replan).
- Decision: 2026-12-09: leptos-shadcn-ui may supply only the Cmd+K Dialog, and only after a 20-minute spike compiles it on leptos 0.8.23; otherwise hand-port it (decision record).
- Decision: 2026-12-09: if story 7's 01:30 CET gate fails, this story reverts to its 2026-12-08 askama wording in git history (replan).
- Decision: 2026-12-09: the SSE path is written `{msg}` because axum 0.8 rejects `:msg`; the decision record's `:msg` is the same route (replan).
- Orchestrator 2026-12-09 overnight: user away, no API key. Decide everything yourself; use bmad-party-mode for real disagreements. The chat must work fully offline (slash commands, quizzes, graph answers, proposals from slash commands) and show agent behaviour via AGENT_FAULT and the scripted fake model; live Claude chat is for the user to try in the morning. Disk budget ~7 GB: single default target dir only, browser checks on port 3100. Time budget: story 6 (demo video + narration + docs) must start by about 05:30, so cut lower-value UX (e.g. Cmd+K polish) before risking that; record cuts as Decision lines and README notes.
