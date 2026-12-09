---
title: 'Sam plans with the Tutor in the chat panel'
type: feature
ticket: '5'
created: '2026-12-09'
status: built
baseline_revision: 'a4f4bc48c8575b2ea241233f82f1fa0789849e67'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context:
  - _bmad-output/epic-skillpath/tickets/story-sam-plans-with-the-tutor-in-the-chat-panel.md
  - _bmad-output/epic-skillpath/tickets/story-the-tutor-personalises-and-grades-through-claude-and-degrade-plan.md
  - _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
  - _bmad-output/ux-mockups-v2/DESIGN.md
  - _bmad-output/ux-mockups-v2/mockups/07-chat-states.html
  - _bmad-output/ux-mockups-v2/mockups/08-command-palette.html
  - _bmad-output/ux-mockups-v2/mockups/01-dashboard.html
  - _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - .worklog/README.md
  - README.md
warnings: [oversized]
deferred: []
---

<intent-contract>

## Intent

**Traces:** REQ-30, REQ-31, REQ-32, REQ-33, REQ-34, REQ-35, REQ-36, REQ-37, REQ-38, REQ-39, REQ-40, REQ-41, REQ-48; INV-1, INV-4, INV-5, INV-7, INV-8, INV-9, INV-10

**Problem:** The Tutor only writes step notes, grades and goal suggestions. There is no chat: Sam cannot ask about a step, see the agent's tool use, receive a path proposal and accept or reject it, run slash commands offline, or open a command menu. The README still marks the chat panel, `/palette` and `/chat/stream` as planned.

**Approach:** Add a persisted Tutor thread per profile (insert-only tables), a server-side slash-command parser and graph answers that need no agent, and a `Tutor::chat` turn that reuses story 4's bounded loop with tool-row events and the last 6 thread items. Proposals are one `PathEdit` each, validated and dry-run before they are shown; Accept, Reject, Re-check, quiz answers, Retry and the composer are `ActionForm` server functions that also work as plain forms. A hydrated Tutor panel in story 7's shell streams a turn from the axum SSE route `GET /chat/stream/{msg}`. `/palette` is a server page; Cmd+K opens the same list in a hand-ported dialog.

## Boundaries & Constraints

**Always:**
- INV-1: no reply changes state. Only the Accept post creates a version; quiz answers append evidence rows only (as check answers do). Agent tools stay read-only.
- INV-4: every chat failure (timeout, bad JSON, rate limit, upstream, fault) stores and renders a graph answer labelled `source: graph` with the fixed `Notice` copy, keeps the user message, and offers Retry. SSE answers 200 and ends with `error` then `done`; no 500.
- INV-5: with no key and JavaScript off, the composer, slash commands, quizzes, Accept/Reject/Re-check and `/palette` all work as plain form posts or server pages that redirect (302/303) back.
- INV-7: Accept appends a version through the existing `commit_version`. Thread, proposal and decision rows are insert-only (a status is the latest decision row).
- INV-8: README rows for the chat panel, `/palette` and `/chat/stream` match the app; no *(planned)* marker remains on them, on slash commands or on chat memory.
- INV-9: the code commit ends with `Decision: D4` and `Decision: D6` trailers and updates the D4 entry (chat turn, SSE, pseudo-stream) and the D6 entry (proposals reuse `PathEdit`/`dry_run`, insert-only decisions) in `.worklog/README.md`.
- INV-10: both clippy commands clean with `-D warnings`; no `unwrap`/`expect` outside tests.
- D1 server only: `agent`, `db`, the command parser and SSE handler compile only under `ssr`; `web-sys` (EventSource) only under `hydrate`.
- With no key and no `AGENT_FAULT`, every existing page and test behaves as in story 4 apart from the added Tutor panel, the ask buttons and the change note.

**Never:**
- Profile proposals from `/evidence` (package.json or CV), per-item checkboxes, accepting unknown skill ids, Stop, send queue, "Not sent" bubble, "Restore v{n-1}" (all parked in the epic); Leptos streaming server functions; story 6's demo script, AGENTS.md or log scrub (story 6).
- Changing the form-based profile, gap and path flows (stories 2, 3, 7), `ClaudeTutor`'s failure handling for notes, grades and goal suggestions (story 4), or planner logic in `graph`, `transfer`, `gap`, `path`, `progress`, `profile`; `skills.json`; migrations 0001-0003.
- Forking story 7's shell or `ui` module (extend in place); JS files, CDNs, `inner_html` with agent text, emojis.
- leptos-shadcn-ui: skip the spike (time budget, story note); hand-port the dialog.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-30 | Context chip | Plain post `send_message` text "why is `a` unusable", `context=step:<key>`, no key | Thread shows the user bubble with chip "Step n Title" and a graph answer `source: graph` with tool rows | Unknown context -> no chip, message kept |
| REQ-30 | Entry points | GET `/path?step=4&tutor=ask` / `tutor=skip` / `tutor=explain` | Composer pre-filled: chip for step 4; text empty / `/skip 4` / `/explain 4`; Sheet rendered open | Bad step -> no pre-fill |
| REQ-31 | SSE stream | `GET /chat/stream/{msg}` for a pending message, scripted model with one tool round | 200 `text/event-stream`; `tool` event(s), `token` events whose data joins to the reply text, then `done`; reply stored | Message not pending or not this profile's -> `done` only |
| REQ-31, INV-4 | SSE failure | Same with `AGENT_FAULT=timeout` | `tool` rows (graph prefetch), `token` (graph answer), `error` (notice copy), `done`; status 200; failure item stored with Retry | |
| REQ-31 | No-JS reply | Plain post `send_message` with `stream=0` (agent scripted) | 303 to `next`; the page shows the complete reply, tool rows and badge `agent` | |
| REQ-32 | Whole proposals only | Agent reply `proposal` with an id absent from the graph, or more than one edit | No proposal card; the reply text shown as an answer | |
| REQ-32, REQ-33 | Accept | Proposal card from `/add-gap` or `/goal`, plain post `accept_proposal` | One new path version; decision `accepted`; version event item "Path v{n} created · k kept, i inserted, d dropped · c done carried over" linking `/path/versions?from={n-1}&to={n}`; redirect with `created={n}` | Already decided / other profile / out of date -> no version, `?chat=invalid` or `?chat=stale` alert |
| REQ-34 | Reject | Plain post `reject_proposal` | Card status "Rejected"; version count unchanged | |
| REQ-34 | Not re-proposed | Scripted agent proposes an edit equal to a rejected one in the thread | No new card; text answer only; prompt lists the rejected edits | |
| REQ-35 | Out of date | Proposal on v1, then `add_gap` -> v2, render thread | Card "Out of date" with a Re-check button; Accept refused; `recheck_proposal` adds a fresh card on v2 | Re-check whose edit no longer applies -> graph answer saying why |
| REQ-36 | Offline `/goal` | No key, `/goal project "Rust web API with axum"` | Proposal card `ChangeGoal(Project)`, dry-run footer, badge `source: graph` | Bad kind/value -> graph answer with usage |
| REQ-36 | Commands | `/explain 4`, `/quiz 4`, `/add-gap skill:<id>`, `/remove-gap concept:<key>`, `/evidence text`, `/retry`, `/unknown` | Explain item with TS and Rust snippets; quiz item; proposal cards; evidence: graph matches + "profile proposals are not built"; retry re-runs the last failed turn; unknown -> list of commands | No agent call for any of them |
| REQ-40 | Quiz before skip | `/skip 4`, answer right; `/skip 5`, answer wrong | Right: evidence row, removal proposal `RemoveGap`; wrong: evidence row, step kept, graph help with `/explain 5` chip, no proposal | Answer twice -> `?chat=invalid` |
| REQ-38 | Memory | Scripted model, 9 prior thread items | The chat request carries the last 6 items (oldest first) plus the context; items 1-3 absent | |
| REQ-39 | Persistence | Write a thread, reopen `Db` on the same file | Thread items, proposals with status and version events load in order | |
| REQ-41 | Change note | Accept an agent proposal; accept an offline one | `/path/versions?from=..&to=..` shows "Why the path changed" with the proposal text, badge `agent`; offline: graph summary, `source: graph` | Version not from a proposal -> no note |
| REQ-37 | Palette | GET `/palette?q=own`, no key | Server page: Ask row first, disabled, "Agent off. Graph answer below instead."; matching commands; go-to row for "Ownership and moves" -> `/path?step=n` | Empty q -> all commands |
| INV-1 | Proposal not accepted | Card shown, no Accept | Version count unchanged | |
| INV-4 | Chat failure (plain post) | `AGENT_FAULT=timeout`, plain post | Graph answer + "The agent did not answer in 20 s. ..." + Retry form; user message kept; 303 | |

</intent-contract>

## Code Map

- `src/agent/claude.rs` -- `turn()`/`single_call()`/`finish()` (lines ~306-425) are the loop; add an optional event sink (`Option<&UnboundedSender<ChatEvent>>`, tokio `sync`) so each executed tool reports `name`, short args, ok/failed and ms. Add `Intent::Chat { text, context, memory, rejected }` with its system prompt (answer or proposal; a proposal is exactly one of `add`, `remove` (gap id `skill:<id>`/`concept:<key>`) or `goal` (`stack:<id>|role:<text>|project:<text>`), same grammar as the `dry_run` tool) and prefetch (`read_step` for a step context, `graph_search(text)`). `TutorReply::Proposal` gains `#[serde(default)] goal: Option<String>` and string gap ids in chat (keep story 4's `add: Vec<u32>` goal-suggestion path working: parse leniently, e.g. a `Vec<Value>` or a separate chat reply type -- implementer's choice, keep story 4 tests green).
- `src/agent/mod.rs` -- add to `Tutor`: `fn chat<'a>(&'a self, ctx, turn: &'a ChatTurn, events: Option<&'a ChatSink>) -> TutorFuture<'a, ChatReply>`. `OfflineTutor` and every failure use one shared `graph_chat(ctx, turn, events)` (runs the prefetch tools locally, emits their rows, writes the graph answer: the context step's `note_now` text plus top `graph_search` hits as cites; no context -> search hits only). `ChatReply { text, cites, source, notice, tools: Vec<ToolRow>, proposal: Option<(PathEdit, String /*note*/)>, ms }`.
- `src/agent/tools.rs` -- reuse `parse_goal` and the gap-id parsing for proposals (make them `pub(crate)`); no tool changes.
- `src/chat.rs` (new, `ssr`) -- pure slash-command parser `Command::parse(&str) -> Option<Result<Command, Usage>>` for `/explain [n]`, `/quiz [n]`, `/skip [n|gap]`, `/goal <stack|role|project> <value>` (quotes optional; stack value = graph name or id), `/add-gap <gap|name>`, `/remove-gap <gap|n>`, `/evidence <text>`, `/retry`; missing step defaults to the context step, then the next step. Plus the deterministic handlers producing thread items, the proposal builder (validate, dry run, graph summary note), and palette search. Unit tests here.
- `migrations/0004_chat.sql` (new) -- insert-only `chat_items (id, profile_id, kind, body JSON, created_at)`, `proposals (id, profile_id, item_id, edit JSON, base_version, note, source, created_at)`, `proposal_decisions (id, proposal_id, decision, version NULL, created_at)`; indexes by profile.
- `src/db.rs` -- `append_chat_item`, `load_thread(profile)` (items in id order with proposal status = latest decision), `append_proposal`, `append_decision`, `proposal(id)`, `change_note(profile, version)`. Reuse `append_evidence` for quiz answers.
- `src/web/chat.rs` (new) -- shared serde view types (`ThreadView`, `ItemView` enum: User, Agent, ToolRows, Proposal, Quiz, Explain, VersionEvent, Failure), server fns `chat_thread`, `send_message(text, context, next, stream)`, `accept_proposal(id, next)`, `reject_proposal`, `recheck_proposal`, `answer_quiz(item, choice, next)`, `retry_message(msg, next)`, `palette_results(q)`; components `TutorPanel`, `Thread`, item views, `Composer`, `PalettePage`, `CommandDialog`. `next` is validated (must start with `/`, not `//`, path only) else `/`. Chat flash codes `?chat=invalid|stale` through a fixed map.
- `src/web/mod.rs` -- `router()`: add `.route("/chat/stream/{msg}", get(stream))` before the leptos fallback; the handler takes `State<AppState>` + `CookieJar` (split `selected()` so the cookie-to-profile logic is shared). `AppState` gains an in-memory `running: Arc<Mutex<HashSet<i64>>>` guard so one message runs once.
- `src/app.rs` -- `Shell` grid gains the docked Tutor column at `xl` (`xl:grid-cols-[240px_minmax(0,1fr)_380px]`), and a "Tutor" `Sheet`-style toggle in the top bar below `xl` (`<details>`, open when `tutor` is in the query); a top-bar "Search ⌘K" link to `/palette`; `Actions` gains the chat actions (include them in `version()`); route `/palette`.
- `src/ui.rs` -- extend `Sheet` with a side/trigger variant rather than a copy, or add one `TutorSheet` beside it.
- `src/web/path.rs` -- step view gains "Ask about this step", "I already know this", "Explain in my terms" links (`?step=n&tutor=ask|skip|explain`) on `/path` and `/`.
- `src/web/versions.rs` -- "Why the path changed" card from `change_note` when `to` was created by an accepted proposal, with `SourceBadge`.
- `Cargo.toml` -- `web-sys` optional with `EventSource`, `MessageEvent` features in `hydrate`; tokio `sync`; `futures`/`tokio-stream` only if the SSE body needs them (both are in `Cargo.lock`).
- `tests/web.rs` -- helpers `open_at`, `app`, `get`, `post_form`, `follow`, `with_tutor` exist; extend.
- `README.md` (rows at lines ~86, 94, 108, 118), `.worklog/README.md` (D4 ~line 84, D6 ~line 108).

## Tasks & Acceptance

**Execution:**
- [x] `migrations/0004_chat.sql`, `src/db.rs` -- tables and methods above; unit-or-integration test REQ-39 (reopen on the same file).
- [x] `src/chat.rs` -- parser, handlers, proposal builder with graph summary note ("Goal changes from {a} to {b}: k kept, i inserted, d dropped, c done carried over."), palette search; unit tests for each command, defaults, usage errors.
- [x] `src/agent/{mod,claude,tools}.rs` -- `chat` on the trait, `graph_chat`, `Intent::Chat`, event sink, memory (last 6 items rendered as `role: text` lines, oldest first), rejected-edit list in the prompt and a server-side duplicate filter, proposal validation (all ids in the graph, `dry_run` Ok, exactly one edit). Unit tests with `ScriptedModel`: REQ-38 (9-item thread -> request holds items 4-9 and the context, not 1-3), tool events emitted per tool, invalid proposal -> no proposal, rejected duplicate -> no proposal, timeout fault -> graph reply with notice.
- [x] `src/web/chat.rs`, `src/web/mod.rs` -- server fns, SSE handler (events `tool` JSON row, `token` text chunks of ~3-6 words, `error` notice message, `done` JSON `{item}`), the JS-off path (`stream=0`: run the turn inside `send_message`, store items, redirect), JS-on path (`stream=1` set by the hydrated composer: store the user item only, return its id; the panel opens `EventSource`).
- [x] `src/app.rs`, `src/ui.rs`, `src/web/path.rs`, `src/web/home.rs`, `src/web/versions.rs` -- panel, Sheet, entry links, palette route and dialog, change note. Copy markup from `07-chat-states.html` and `08-command-palette.html`.
- [x] Hydrate side: `TutorPanel` reads the stream with `web_sys::EventSource` under `#[cfg(feature = "hydrate")]`; Cmd/Ctrl+K opens `CommandDialog` (`role="dialog"`, `listbox`/`option`, `aria-selected`, Esc closes, Enter runs the selected row) using `palette_results`.
- [x] `tests/web.rs` -- one integration test per matrix row not covered by unit tests (REQ-30, REQ-31 SSE ok and failure via `oneshot` on `/chat/stream/{id}`, REQ-31 no-JS, REQ-33/34 plain posts with one version only, REQ-34 not re-proposed, REQ-35, REQ-36, REQ-40, REQ-41, REQ-37 palette page, INV-1, INV-4); `every_post_answers_with_a_redirect` includes the new server fns. Existing tests stay green.
- [x] `static/app.css` -- regenerate with `bin/tailwindcss` (story 7 command in README).
- [x] Browser checks on port 3100 (never 3000), single default target dir, fresh DB copy: JS on and off, no key and `AGENT_FAULT=timeout`; widths 1440, 1024 and 390 (`scrollWidth == innerWidth`); Tutor is a Sheet below 1280; no hydration warning in the console; Cmd+K opens the dialog and typing "own" lists Ask, commands, the Ownership go-to.
- [x] `README.md`, `.worklog/README.md` -- INV-8, INV-9; record the live-key chat check as "not run: no key overnight, user to try in the morning".
- [x] Commit code, migration, CSS, README and worklog together with trailers `Decision: D4` and `Decision: D6`.

**Acceptance Criteria:**
- REQ-36: WHILE no key is set, the Tutor panel shall show the "Offline mode" info box and the placeholder "Type / for commands, or search your path".
- REQ-36: WHILE the thread is empty, the Tutor panel shall show starter chips for the context and "Changes only apply when you accept them."
- REQ-31: WHILE JavaScript is on and a key is set, the panel shall show tool rows and text arriving before the reply completes, then the stored reply after `done`.
- REQ-37: WHEN Sam presses Cmd+K (Ctrl+K) on any page with JavaScript on, the command dialog shall open with focus in its input.
- REQ-48: WHEN the viewport is below 1280 px, the Tutor shall open as a Sheet, and at 390 px no page shall scroll horizontally.
- INV-8: WHEN `grep -n "(planned)" README.md` runs, no match shall name the chat panel, `/palette`, `/chat/stream`, slash commands or chat memory.
- INV-9: WHEN `git log --grep="Decision: D4" --grep="Decision: D6" --all-match --oneline` runs, it shall list this story's code commit.

## Implementation Notes

- **Chat reply type.** A separate `ChatOut` serde enum (answer, or proposal with optional `add`, `remove`, `goal` as JSON values) instead of widening `TutorReply`; `turn`/`single_call`/`finish` became generic over the reply type (`run_as::<R>`), with `run` still returning `TutorReply`, so story 4's goal-suggestion path and tests are unchanged. A proposal is kept only when exactly one field is a string, it parses with `tools::parse_gap`/`parse_goal`, a Stack id is in the graph, `dry_run` is Ok and the edit is not in the thread's rejected list.
- **Tool rows.** `Tap` wraps `tools::run`: it times each call, records a `ToolRow` and sends it to the optional `ChatSink`. Prefetched rows in the single-call fallback and in `graph_chat` are reported the same way, so a failed turn still streams its graph tool rows.
- **Project-goal honesty.** Offline `/goal project "Rust web API with axum"` produces a truthful card: the text is not a graph skill name, so the dry run drops every step (seen in the browser: "0 kept, 0 inserted, 17 dropped"). Planner behaviour is unchanged (story 2); story 6's demo should pick the goal it shows.
- **One Tutor read per page.** Two `Suspense` blocks reading the same thread resource (docked column and Sheet) made about one in three test runs hang during SSR. The shell now has one `TutorSlot` that reads the thread once in a `Transition` and renders the docked aside and the right Sheet from the same data; the Sheet's toggle is fixed over the top bar's right corner, with a spacer in the header. 20 consecutive runs of `tests/web.rs` then passed with no hang.
- **Build size.** The first build produced a 3.4 GB rlib (DWARF strings of nested view types, mostly the Cmd+K dialog and the shell). The new components and the shell now end in `.into_any()`; the lib build dir dropped from 6.4 GB to 1.0 GB.
- **Composer value.** A hydrated `<textarea>` ignores later child text, so the composer sets `prop:value` from the pre-fill as well as rendering it as children for the server render. This also clears the box once a sent message is back in the thread.
- **Time stamps** on thread items are the SQLite `created_at` time (UTC), shown as HH:MM.
- **Out of scope as planned:** Stop, send queue, "Not sent", Restore, profile proposals from `/evidence` (it lists graph matches and says so), per-item checkboxes, Leptos streaming server functions, the leptos-shadcn-ui spike.
- **Cuts:** none of the Cmd+K behaviour was cut. Not done: Tab focus trapping inside the dialog (Esc, arrows, Enter and click-outside work), and the context chip is not editable in the composer (it follows `?step=`, else the next step).
- **Checks run:** `cargo fmt --check`; `cargo test --features ssr` (67 unit, 54 web); both clippy commands with `-D warnings`; `cargo leptos build`; the protected-files `git diff --quiet`; `grep -n "(planned)" README.md` (only the legend line). Browser on port 3100, fresh DB: no key and `AGENT_FAULT=timeout`, JS on (streamed graph answer with tool rows; timeout streams the graph text, the notice and Retry; a `/goal` proposal accepted with the version event and `created=2`; Cmd+K opens with focus in the input, "own" lists Ask (disabled), commands and the Ownership go-to, Enter runs a row); no hydration warning (two reactive-tracking warnings found and fixed). Widths 1440, 1024 and 390 on `/`, `/path`, `/path?step=2&tutor=ask`, `/palette`, `/gaps`, `/path/versions`, `/profile`: docked at 1440, Sheet at 1024 and 390, `scrollWidth == innerWidth` after truncating the long context chip. The JS-off paths are covered by the plain-form integration tests rather than a JS-disabled browser session.
- **Live-key chat check:** not run: no key overnight, user to try in the morning.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 8 findings — high 0, medium 3, low 5, false 0, maybe-false 0
- findings:
  - `[low]` `[patch]` `526accb` has a blank line between the `Decision:` lines and `Co-Authored-By`, so git does not parse D4/D6 as trailers (INV-9) — history not rewritten; fix commits `98dc582` and `ff5f18e` end with `Decision: D4`, `Decision: D6`, `Co-Authored-By` in one trailer block (checked with `%(trailers:key=Decision)`).
  - `[medium]` `[patch]` Accept checked staleness against the request-start history and `commit_version` re-applied the edit on a newer head after a version collision, so a racing form edit or a second Accept could create a version the learner never saw (REQ-35, INV-7) — under the claim, Accept re-reads the proposal and history, checks `base_version`, applies and stores once; a collision is `stale`; test `racing_accepts_create_one_version` (98dc582).
  - `[medium]` `[patch]` a streamed question whose EventSource never ran stayed with no reply and no Retry (INV-4) — such a question now shows "No reply yet." with a Retry form; test `an_unstreamed_question_offers_retry` (98dc582).
  - `[medium]` `[patch]` Retry, `/retry` and the stream ran turns again for answered messages and slash-command messages (duplicate replies; stream on a command message ran the agent) — one `needs_answer` helper checked under the claim; failure cards hide Retry once answered; test `retry_and_stream_only_for_unanswered_questions` (98dc582).
  - `[low]` `[patch]` a failed re-check still recorded `Rechecked`, so the old card pointed at a newer proposal that did not exist (REQ-35) — `Rechecked` is appended only when a fresh card is stored (98dc582).
  - `[low]` `[patch]` the change note was keyed on `to` only, so multi-version ranges showed one version's note (REQ-41) — shown only when `from + 1 == to` (98dc582).
  - `[low]` `[patch]` `back_to` kept other pages' one-shot flash codes, re-showing old alerts after a chat post — it also strips `error`, `result`, `saved`, `new`, `invalid` (98dc582).
  - `[low]` `[patch]` two concurrent answers to one quiz both passed the answered-once check — `answer_quiz` takes a claim on the quiz item and re-checks under it; test `racing_quiz_answers_store_one` (98dc582).

### 2026-12-09 — Review pass (follow-up)
- verdicts: 8 findings — high 0, medium 1, low 7, false 0, maybe-false 0
- findings:
  - `[medium]` `[patch]` With JavaScript on, the entry links ("Ask about this step", "I already know this", "Explain in my terms") did not open the Tutor Sheet below 1280 px: `Shell` read `?tutor=` once with `with_untracked` and `TutorSlot` re-rendered the Sheet with that first-load bool after a client-side navigation, while `ThreadView.open` was dropped (REQ-30, REQ-48) — the Sheet now takes `open` from the refetched `ThreadView` (the thread resource already tracks `tutor`); the fixed prop and `tutor_open` are removed. Checked in the browser on port 3100: on `/path`, clicking an entry link changed the Sheet from closed to open with no reload.
  - `[low]` `[patch]` Reject and Re-check posted without the proposal claim Accept takes, so a double-clicked Re-check stored two fresh cards and a Reject racing an Accept could record `rejected` after a version was created (REQ-33/34, INV-7) — both now take `Claim::take(&state.running, -p.id)` and re-read the proposal under it, as Accept does.
  - `[low]` `[reject]` Accept writes the version, the decision and the version event in separate statements, so a database failure between them leaves the proposal pending beside a new version (REQ-33, REQ-41) — needs a local SQLite write to fail mid-request, not met in everyday use; the fix is a shared transaction across three `Db` methods, new structure.
  - `[low]` `[reject]` The top-bar mode chip is wrapped in `hidden sm:inline-flex`, so "Agent offline" is not in the top bar below 640 px (EXPERIENCE.md "Any page / Agent offline") — the Tutor header shows the same mode text and generated-note pages show the "Agent offline" page alert; showing the chip at 390 px pushes the header past the viewport (REQ-48), so the fix is a header layout change, not a deletion.
  - `[low]` `[patch]` The palette Ask row hint said "Sends the question to the Tutor" while its link only opens the Tutor with the text pre-filled (REQ-37) — hint now "Opens the Tutor with this question". The agent-off hint "Agent off. Graph answer below instead." is EXPERIENCE.md's copy verbatim, with the graph go-to rows below, so it is unchanged.
  - `[low]` `[patch]` In the Cmd+K dialog offline, row 0 is the disabled Ask row, so the first Enter after typing did nothing until an arrow key moved the selection (REQ-37 manual check) — the highlighted and Enter-run row is the selected row or the next enabled one, so Enter runs the first command or go-to row as in the mockup's agent-off state.
  - `[low]` `[patch]` The quiz fieldset's screen-reader legend read `choice-{id}` (accessible name "choice-12") — the legend is now the question text; the unused `name` binding is gone.
  - `[low]` `[patch]` README `src/db.rs` row missed a comma before "the insert-only `reviews` table" (INV-8 row text) — comma added.

## Design Notes

- **Two send paths, one turn.** The composer `ActionForm` carries a hidden `stream` field, `0` in the server render and set to `1` by an `Effect` after hydration. `stream=0`: `send_message` stores the user item, runs the slash command or the bounded turn (at most 20 s), stores the reply items, and redirects to `next` (the page renders the complete reply). `stream=1`: it stores the user item and returns its id; the panel opens `EventSource("/chat/stream/{id}")`; the handler runs the same turn, forwarding tool rows as they finish, then the reply text as `token` chunks, stores the items, and sends `done`; the panel then refetches the thread. Slash commands with `stream=1` are answered inside `send_message` too (no SSE needed); the panel just refetches.
- **Token streaming is chunked, not API streaming.** The Messages API call stays non-streaming (story 4's client; no key overnight to verify the streaming event parser). Tokens are the validated reply text sent in word chunks with a short delay (~25 ms). A proposal card appears only after the final JSON validates (REQ-32). Record this in D4.
- **A proposal is one `PathEdit`** (`AddGap`, `RemoveGap` or `ChangeGoal`), the same enum the forms use (D6). Stored with `base_version`; status = latest decision row (`pending` if none). Out of date = pending and `base_version != current`. Accept refuses non-pending, stale or another profile's proposal. Re-check inserts a new proposal on the current version.
- **Offline `/goal project ...` honesty.** A Project goal whose text is not a graph skill name has no goal node, so its dry run drops the Rust steps (story 2 planner behaviour, unchanged). The card shows that result truthfully; story 6's demo picks the goal it shows. Note this in Implementation Notes.
- **Not re-proposed** is enforced in code: an agent proposal equal to a rejected edit in this thread is dropped (text kept), and the prompt lists rejected edits. A user typing the slash command again still gets the card (explicit request).
- **Quiz items** are graded with `OfflineTutor::grade_now` (INV-2) and logged with `append_evidence` like a check answer; a quiz item answers once.
- **Change note:** agent proposals keep the agent's proposal text as the note (`agent`); slash-command and offline proposals use the graph summary (`graph`).
- **Shell layout:** keep `max-w-3xl` main content; at `xl` the Tutor is a sticky right column (`h-screen`, thread scrolls inside). Below `xl` it is a `<details>` Sheet from the right (`w-[min(100vw,420px)]`), so it never adds width at 390 px.
- **Repetition:** item views reuse `SourceBadge`, `NodeChip`, `CodeBlock`, `Alert`, `Button`; diff rows reuse the versions page's sign column markup -- extract one `DiffRows` component used by both rather than copy it.

## Verification

**Commands:**
- `cargo fmt --check` -- expected: clean.
- `cargo test --features ssr` -- expected: all pass (story 4: 52 unit + 39 web, plus the new tests).
- `cargo clippy --all-targets --features ssr -- -D warnings` -- expected: clean.
- `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings` -- expected: clean.
- `cargo leptos build` -- expected: success.
- `git diff --quiet a4f4bc48c8575b2ea241233f82f1fa0789849e67 -- skills.json migrations/0001_init.sql migrations/0002_evidence.sql migrations/0003_reviews.sql src/graph.rs src/transfer.rs src/gap.rs src/path.rs src/progress.rs src/profile.rs` -- expected: exit 0.
- `grep -n "(planned)" README.md` -- expected: no chat panel, `/palette`, `/chat/stream`, slash-command or memory item.
- `git log --grep="Decision: D4" --grep="Decision: D6" --all-match --oneline` -- expected: lists this story's code commit.

**Manual checks:**
- Port 3100, no key, JS off: send `/goal project "Rust web API with axum"`, Accept, Reject another, `/skip` right and wrong, open `/palette?q=own`.
- Port 3100, `AGENT_FAULT=timeout`, JS on: send a question; tool rows and graph text stream, the failure line and Retry show; no console hydration warning.
- Widths 1440, 1024, 390 on `/` and `/path`: Tutor docked at 1440, Sheet at 1024 and 390, no horizontal scroll.
- Live key (person, morning): ask about a step and see tool rows and a streamed `agent` answer; ask for an axum focus and accept.

## Auto Run Result

Status: built

**Summary:** The Tutor is a docked chat panel (right column from 1280 px, a right-side Sheet below) in story 7's shell, with a thread per profile stored in insert-only tables. Plain questions run a `Tutor::chat` turn through story 4's bounded loop with the last 6 thread items, the step context and the rejected edits; tool rows and the reply stream over `GET /chat/stream/{msg}` (`tool`, `token`, `error`, `done`), read with `EventSource` when JavaScript is on, and the full reply renders after a plain post when it is off. Proposals are one validated, dry-run `PathEdit`; Accept creates a version and a version event, Reject is recorded and not re-proposed, out-of-date cards offer Re-check, and the versions page shows "Why the path changed". Slash commands (`/explain`, `/quiz`, `/skip` with quiz first, `/goal`, `/add-gap`, `/remove-gap`, `/evidence`, `/retry`), `/palette` and the Cmd+K dialog work with no agent. Commits: `526accb` (code), `bfad2a9` (work log hash), `98dc582` (first review fixes), `ff5f18e` (work log hash), plus this follow-up pass's fix commit.

**Files changed:**
- `migrations/0004_chat.sql`, `src/db.rs`: chat items, proposals, proposal decisions (insert-only); thread, proposal and change-note queries.
- `src/chat.rs` (new): slash-command parser and handlers, quiz grading, proposal builder with graph summary note, palette search.
- `src/agent/{mod,claude,tools}.rs`: `Tutor::chat`, shared graph answer, chat intent with memory, tool-row events, proposal validation and the rejected-edit filter.
- `src/web/chat.rs` (new), `src/web/mod.rs`: chat server functions, SSE handler, panel, thread items, composer, `/palette`, Cmd+K dialog, run claims. Follow-up pass: Sheet open state from the thread, claims on Reject and Re-check, Ask-row hint, Cmd+K Enter skips the disabled row, quiz legend.
- `src/app.rs`, `src/ui.rs`, `src/web/{path,home,versions}.rs`: shell column and Sheet, Search link, entry links, shared diff rows, change note. Follow-up pass: the fixed `tutor_open` prop removed.
- `Cargo.toml`/`Cargo.lock`, `static/app.css`, `tests/web.rs` (20 new web tests), `README.md` (follow-up: one comma), `.worklog/README.md` (D4, D6).

**Review findings:**
- First pass: 8 findings, all patched (3 medium, 5 low).
- Follow-up pass: 8 findings (1 medium, 7 low). Patched 6: Sheet not opening on client-side entry links (medium), Reject/Re-check without the proposal claim, Ask-row hint copy, Cmd+K Enter on the disabled Ask row, quiz legend, README comma. Deferred: none. Rejected 2: Accept's three writes are not one transaction (needs a mid-request SQLite failure; fix is a cross-method transaction); mode chip hidden below 640 px (mode shown in the Tutor header and page alerts; showing it overflows the 390 px header, a layout change).

**Follow-up review recommended:** false. This was the follow-up pass and it patched no `high` finding. Patched counts this pass: high 0, medium 1, low 5.

**Verification (after the follow-up patches):**
- `cargo fmt --check` clean; `cargo test --features ssr`: 67 unit and 59 web tests pass.
- Both clippy commands (`ssr` all targets; `hydrate` on wasm32) clean with `-D warnings`.
- `cargo leptos build` succeeds.
- Protected planner files, `skills.json` and migrations 0001-0003 unchanged since the baseline (`git diff --quiet` exit 0).
- `grep -n "(planned)" README.md` matches only the legend line.
- `git log --grep="Decision: D4" --grep="Decision: D6" --all-match` lists `526accb`.
- Browser, port 3100, fresh DB, no key: server render of `/path?step=2&tutor=ask` has the Sheet `open`, `/path` has it closed; on `/path` with JavaScript on, clicking an entry link navigated client-side and the Sheet went from closed to open; no app console warnings or hydration warnings. The Cmd+K Enter change and the Reject/Re-check claims were checked by build, clippy and the existing tests only (no new test, no browser run of Cmd+K this pass).

**Residual risks:**
- Live-key chat (real agent answer and proposal) not run: no key overnight, user to try in the morning. The reply is chunked into `token` events after the non-streaming API call returns.
- Offline `/goal project "Rust web API with axum"` truthfully drops all Rust steps, since that text is not a graph skill (existing planner behaviour); story 6's demo should choose its goal accordingly.
- JavaScript-off browser session not run; the plain-form paths are covered by integration tests.
- Cmd+K does not trap Tab focus; thread times show in UTC; each streamed message leaves a few event listeners until reload.
- Rejected this pass: Accept is not one transaction; the top-bar mode chip is hidden below 640 px.
- Re-rendering the thread (after a send) re-creates the Sheet with the state of `?tutor=`, so a Sheet opened by its toggle on a page without `?tutor=` may close after a refetch; not reported by the review and not checked in the browser this pass.
