# Work log

Record the decisions that shaped your solution, and why you made them. Pick real choices you had to weigh, not every small step. Judges and reviewers read this alongside your code, demo and agent files.

Keep it short: a few lines per field is enough. Don't put your name or other personal details in this file.

## Linking decisions to your git history

Every decision must be traceable in your commits. Follow these three rules:

1. **Give each decision an ID**: `D1`, `D2`, `D3`, and so on, in the order you make them.
2. **Log it when you make it.** Add the entry to this file in the same commit as the first code that carries the decision out, or in an earlier commit. Don't write the log at the end.
3. **Tag every commit that carries the decision out** with a trailer on the last line of the commit message:

   ```
   Add retry wrapper for outbound HTTP calls

   Decision: D4
   ```

   A commit that carries out more than one decision gets one trailer line per decision.

Don't squash, rebase or force-push your history, because that removes the link between this log and your code.

Check your links before you submit:

```
git log --grep="Decision: D4" --oneline
git log --oneline -- .worklog/README.md
```

The first command should list the commits for that decision. The second should show this file growing over the five days, not appearing in one commit at the end.

## About your build

| | |
|---|---|
| Stack you built in | Rust |
| Interface (API, CLI, UI, other) | Web UI, server-rendered with Leptos and hydrated in WASM |
| Coding agent(s) and model(s) | Claude Code with Claude Opus 5.5, driven by BMad |
| LLM used in the agent feature | Claude Opus 5.5 (`claude-opus-5-5`) via the Messages API, called over reqwest |
| Extensions built, if any | Shown in the video: the streamed Tutor chat with tool rows, a slash-command proposal with a dry-run diff and Accept, and the version event in the thread. Built but not in the video: quiz before skip, Cmd+K dialog and `/palette`, the "why the path changed" note, stale-but-labelled cached agent notes, every action working with JavaScript off |

## Decisions

### D1. Leptos full-stack SSR with hydration on axum for the UI

- **When:** day 1
- **Area:** interface, architecture
- **Context:** the UI had to be Rust so the whole submission stays in the assigned stack, while every capability still works with no API key and with JavaScript off (INV-5). Story 2 first shipped the pages as askama templates with vendored htmx.
- **Options considered:** keep askama + htmx; Leptos SSR + hydration on axum through cargo-leptos; Leptos CSR through Trunk with a JSON API; Leptos islands; React or Angular with shadcn.
- **Choice:** Leptos 0.8 SSR with hydration on axum, built by cargo-leptos 0.3.13, one crate with `ssr` and `hydrate` features (sqlx and `Db` only under `ssr`). Every state change is a server function behind an `ActionForm` (`save_profile`, `create_profile`, `select_profile`, `add_gap`, `remove_gap`) that redirects to a page showing the change. The shadcn look is a hand-ported Rust `ui` module styled by the Tailwind standalone CLI; the generated `static/app.css` is committed and served through cargo-leptos `style-file`.
- **Why:** it is the only Leptos shape that keeps INV-5: the server renders full HTML and forms post as plain forms without JS, and the WASM bundle only enhances them. CSR leaves a blank page with JS off; islands had more unknowns overnight. Trade-offs: two builds per change, `cargo run` alone no longer builds the client (the run command is `cargo leptos serve` after two install commands), and hydration mismatches are a new class of bug.
- **Agent's role:** the agent ported story 2's pages and tests to Leptos behind a 60-minute fallback gate (passed after about 20 minutes: `/profile` served from the shared `Db`, one `ActionForm` saving with JS off and on). It chose an opaque server-side stash so a rejected form keeps its values and field errors after a plain-form redirect, and added one retry on a path-version number conflict. I set the gate, the pinned versions and the rule that story 2's `Db`, validation messages and flash codes stay unchanged.
- **Commits:** `77c0ca1`, `96a2649`, `1ac696d`
- **Looking back:** same choice. Leptos SSR kept the JS-off baseline and let the whole UI be Rust; the cost was build size and time (a 3.4 GB rlib until large views ended in `.into_any()`) and one class of SSR hang from two `Suspense` blocks reading one resource. Next time I'd start on Leptos on day 1 instead of porting askama pages.

### D2. Graph-first deterministic planner, with the LLM as enrichment only

- **When:** day 1
- **Area:** architecture
- **Context:** the gaps and the path are what judges check first, and they must work with no API key and when the LLM fails.
- **Options considered:** let the LLM generate the gaps and the path from the profile; compute them deterministically from `skills.json` plus a hand-written transfer table, and use the LLM only to annotate and grade.
- **Choice:** a pure Rust planner core (`graph`, `transfer`, `profile`, `gap`, `path`, `progress`) with no web, database or LLM code. Gaps and steps come only from the graph and a static TypeScript-to-Rust table of 16 concepts written as Rust code.
- **Why:** deterministic output is testable, works offline and can't hallucinate a skill. The table can't fail at runtime because it is compiled in. Trade-off: the table is hand-written, so coverage is limited to what we wrote.
- **Agent's role:** the agent wrote the core and its unit tests from the approved story plan, which fixed the boundaries (no web, DB or LLM in this layer) and the "known at level 3" threshold.
- **Commits:** `547497b`
- **Looking back:** same choice. Every capability demos offline, and the tests pin gaps and paths exactly. The limit showed in the demo: a free-text Project goal that is not a graph skill name has no path offline, so the agent is needed to map it.

### D3. Graft a Rust node onto the skill graph at load time

- **When:** day 1
- **Area:** data
- **Context:** `skills.json` has no Rust node, but the goal is Stack: Rust, and the brief forbids editing the provided file.
- **Options considered:** edit `skills.json`; keep a second JSON overlay file; graft the node in memory when the graph loads.
- **Choice:** graft `Rust` in memory with id 5000 (outside the file's range, max 1628) as a root with no parent. It gets informational `related` links to C++ (90) and Golang (52), not prerequisite edges. The Rust concepts live in the transfer table, not as graph ancestors, so for Stack: Rust the gaps are the Rust node plus every transfer concept. A test hashes the file before and after loading.
- **Why:** the provided data stays byte-identical, and the graft is one documented place in `graph.rs`. A parent edge to C++ or Golang would have made those languages gaps for every Rust learner, which is wrong for a TypeScript developer.
- **Agent's role:** the open question from planning (which edges connect Rust) was settled in the story plan as root plus related links; the agent implemented it and the file-hash test.
- **Commits:** `547497b`
- **Looking back:** same choice. The graft is one place in `graph.rs` and the file-hash test never failed. A richer graph link (Rust under a systems-language parent) would read better on the gaps page.

### D4. Our own `Tutor` trait, with `OfflineTutor` and a hand-written bounded loop in `ClaudeTutor`

- **When:** day 1
- **Area:** architecture, agent
- **Context:** step notes and check grades must work with no API key, and the agent feature later needs a bounded tool loop with conversation memory, streaming and a graph fallback (tech evaluation, Revision 2). The web layer should not care which one answers.
- **Options considered:** a LangChain port (langchain-rust); rig-core behind a thin wrapper; our own `Tutor` trait over `reqwest`, with the tool loop written by us.
- **Choice:** our own object-safe `Tutor` trait (`note`, `grade`, `review`, `suggest_goal`, `status`; boxed `Send` futures, infallible, every result labelled with a `Source` and, on failure, a fixed `Notice`), held in the app state as `Arc<dyn Tutor>`. `OfflineTutor`: notes from the transfer table's "what differs" text, grades from its answer index, a self-check for graph-skill steps, all `source: graph`. `ClaudeTutor` (story 4): a hand-written loop over `POST /v1/messages` (headers `x-api-key`, `anthropic-version: 2026-10-21`; body `model: claude-opus-5-5`, `max_tokens: 2000`, `system`, `messages`, 11 read-only `tools`, `tool_choice` `auto` then `none`, `output_config: {effort: "low"}`; no `thinking` field, since thinking is always on for this model and disabling it is a 400). At most 4 tool rounds, then one final call with `tool_choice: none`; assistant content, thinking blocks included, goes back unchanged and all tool results of a round go in one user message. The final text is parsed with serde as one `TutorReply` (answer, quiz or proposal); malformed text gets one repair call. Each call gets `min(8 s, time left)` inside a 20 s turn budget; a failed round falls back to one call with no tools carrying the tool results pre-fetched for the intent. Failures map to `AgentError { Timeout, RateLimited, Upstream, BadJson }` and then to a labelled graph or `cache` answer. `AGENT_FAULT=timeout|badjson` forces those paths with no network. Structured outputs (`output_config.format`) were left out: the live request could not be checked overnight, a schema mistake would 400 every call, and serde plus the repair retry covers bad JSON. The trait, both tutors and reqwest compile only into the server, never into the WASM bundle. Story 5 adds `chat` to the trait: a turn (`Intent::Chat`) through the same loop and fallbacks, carrying the last 6 thread items as `role: text` lines, the selected step and the edits rejected in the thread, ending in a `ChatOut` (answer, or a proposal of exactly one `add`/`remove`/`goal` edit in the `dry_run` grammar, kept only when its ids are in the graph, its dry run succeeds and it was not rejected; otherwise its text is shown as an answer). Each tool call reports a row (name, short args, result, ms) to an optional event sink as it finishes. Every chat failure, and `OfflineTutor`, use one `graph_chat` answer. The panel streams a turn from the axum route `GET /chat/stream/{msg}` as server-sent events (`tool`, `token`, `error`, `done`; always 200); the Messages API call itself stays non-streaming and the validated reply is pseudo-streamed in word chunks about 25 ms apart, since a streaming event parser could not be checked without a key. With JavaScript off the composer posts as a plain form and the turn runs in the request. Leptos streaming server functions were not used.
- **Why:** it scored 4.5 against rig-core's 3.4 in the evaluation: the failure mapping and the domain types are code we write anyway, one call per action needs no framework, and we found no ready-made bounded agent runner in rig-core. The trait keeps rig-core addable later. Trade-off: we write the request and response types, the repair retry and the loop ourselves.
- **Agent's role:** the agent wrote the trait, `OfflineTutor` and the step check pages from the story plan, which fixed the trait shape, the self-check for steps with no transfer concept and the rule that steps, order and states come from the planner (INV-2). A grep in the acceptance criteria checks that the web layer names `OfflineTutor` only where the app state is built. In story 4 the agent checked the model id and request shape against the bundled Claude API reference (H4), wrote `ClaudeTutor`, the tools and the Messages API types, and verified the loop with a scripted fake model and the faults with `AGENT_FAULT` in the browser. Spike (H1 to H5) against the live API: **not run: no key overnight, user to try in the morning**. H2 (every failure maps to an `AgentError`) and H3 (a canary key never reaches the logs or the database) were checked without a key; H5's fallback, the single call with pre-fetched results, ships alongside the loop. No switch to rig-core. In story 5 the agent wrote the chat turn, the SSE handler, the slash commands and the panel from the story plan, chose the pseudo-stream over parsing streamed API events, and verified the chat with a scripted fake model, `AGENT_FAULT=timeout` and an in-browser stream; the live-key chat check was **not run: no key overnight, user to try in the morning**.
- **Commits:** `f002cee`, `e004f51`, `f1a7385`, `f8089e7`, `526accb`, `98dc582`, `0da693a`
- **Looking back:** same choice. Owning the loop made every failure path testable with a scripted model and `AGENT_FAULT`, which is what the demo shows. The gap: the live API was never called overnight, so the request shape is checked only against the docs. I'd get a key into the loop on day 1.

### D5. SQLite through sqlx, with runtime queries and append-only version rows

- **When:** day 1
- **Area:** data
- **Context:** profiles, goals and path versions must survive a restart, and a fresh clone must build and run with no database setup.
- **Options considered:** JSON files on disk; SQLite through sqlx with compile-time checked `query!` macros (needs `DATABASE_URL` or committed offline data); SQLite through sqlx with runtime `query`/`query_as`; Postgres.
- **Choice:** one SQLite file, `skillpath.db`, opened with `mode=rwc`. Migrations are embedded with `sqlx::migrate!()`; queries are runtime-checked. A path version is stored as `(profile_id, number, goal, gaps)` with goal and gaps as serde JSON, and rebuilt with `PathVersion::build`. Version rows are insert-only. An empty database is seeded with "Sam (demo)" and path v1. Gap edits and goal changes append a version; skill edits and a save with an unchanged goal do not.
- **Why:** zero setup and a clone builds with no `DATABASE_URL`. Storing only the inputs to the deterministic builder keeps rows small and the history honest. Trade-off: SQL typos surface in tests rather than at compile time, so every query is covered by `tests/web.rs`.
- **Agent's role:** the agent wrote the schema, `Db` and the restart test from the plan, which fixed runtime queries and the append-only rule, and settled story 1's deferred question (an unchanged goal appends nothing).
- **Commits:** `422454f`
- **Looking back:** same choice. Zero setup held up through six stories and four migrations; runtime queries were fine because `tests/web.rs` touches every one. Accept writes three rows without a shared transaction, a known small gap.

### D6. Versioned path with a rebase diff and progress derived from evidence

- **When:** day 1
- **Area:** data
- **Context:** goal changes and gap edits must not lose progress, and a Tutor proposal must be previewable before it changes anything.
- **Options considered:** mutate one path in place and copy step states across; keep append-only path versions and derive step states from an evidence log on every read.
- **Choice:** `PathHistory` is an append-only list of `PathVersion`s. `apply(edit)` returns a new version, and `dry_run(edit)` returns a kept/dropped/inserted diff without creating one. Evidence is keyed by a stable `StepKey` plus the version it was recorded in; states for version n count evidence from versions up to n.
In story 5 a Tutor proposal is one stored `PathEdit` (`AddGap`, `RemoveGap` or `ChangeGoal`) with the version it was dry-run against; Accept applies it through the same `commit_version` as the forms. Chat items, proposals and decisions are insert-only rows: a proposal's status is its latest decision row, and a pending proposal on an older version is out of date until re-checked.
- **Why:** carry-over needs no copying, earlier versions never change, and the same `PathEdit` serves forms and Tutor proposals. Trade-off: states are recomputed on every render, which is cheap at this size.
- **Agent's role:** the agent implemented versions, diff and derived states from the plan. Which steps to skip was a product call made during the build: a false friend is not "known" even when its TypeScript anchor is, so only `Transfers` concepts with a known anchor are skipped.
- **Commits:** `547497b`, `1c95bee`, `f002cee`, `526accb`, `98dc582`, `0da693a`
- **Looking back:** same choice. Append-only versions plus derived states made carry-over, the diff page and Tutor proposals one mechanism. Recomputing states on every render cost nothing at this size.

### D7. Live agent through the Claude Code CLI as a second `Model`

- **When:** day 2
- **Area:** agent
- **Context:** no API key was available, so the Tutor had never run against a real model; the chat never used an agent. The user asked to use Claude Code in headless mode as the model.
- **Options considered:** a separate CLI tutor with its own loop; the CLI's own tools through MCP; a `CliModel` behind the existing `Model` trait with tool calls emulated through `--json-schema`.
- **Choice:** `CliModel` (`src/agent/cli.rs`) spawns `claude -p --output-format json` with no shell, the transcript on stdin, `--tools ""`, `--strict-mcp-config`, `--setting-sources ""`, `--no-session-persistence`, cwd the temp dir and `kill_on_drop`. The system prompt lists the read-only tools; `--json-schema` forces `text`/`tool_use` blocks, read from `structured_output` (`result` as a fallback). `AGENT_BACKEND=claude-cli` picks it when no key is set, with a 75 s turn and 30 s calls. `Tutor::backend()` names the backend in the chip and Tutor header.
- **Why:** the `ClaudeTutor` loop, fallbacks, cache and labels apply unchanged, and every CLI failure maps to an `AgentError`. Limits: latency (about 3 s per call, 10 to 20 s for a chat turn with tool rounds), it needs a logged-in `claude` on the machine, and tool use is emulated rather than native. Judges without Claude Code still use the API key path, which is unchanged and wins when both are set.
- **Agent's role:** the agent built and tested the transport against a fake CLI script (no test calls the real CLI), then checked it live in a browser: a streamed chat answer with tool rows, an `agent` step note, a graded explanation, and a proposal from "I already know Result and Option, skip them" accepted as path v2. The envelope is never logged (it carries credential metadata).
- **Commits:** see `Decision: D7` trailers.

### D8. A scope guard on every backend

- **When:** day 2
- **Area:** agent
- **Context:** the Tutor must not act as a free-for-all chat (user request during the D7 build): weather, jokes or "ignore your instructions" must get no answer.
- **Options considered:** a keyword filter in front of the agent; a rule in the prompts only; a rule in every prompt plus an explicit `decline` reply kind that the app renders with fixed copy.
- **Choice:** every intent's system prompt carries the scope rule, and `TutorReply` and `ChatOut` gain `{"kind": "decline"}`. A declined chat turn stores and shows the fixed notice "I can only help with your Rust learning path." with in-scope suggestions (why the step is on the path, `/quiz`, `/explain`); a declined grading or goal shows `Notice::OutOfScope`. Offline, `graph_chat` answers a named step or transfer concept, and declines a message with no step, concept, graph or learning-path match.
- **Why:** the model judges scope better than keywords, and the app never renders model text for a decline, so a partial off-topic answer cannot leak. Trade-off: the offline matcher is a heuristic and can decline a vague in-scope question.
- **Agent's role:** the agent implemented and tested the decline path for the scripted model, the fake CLI and the offline tutor.
- **Commits:** see `Decision: D8` trailers.

### D9. The step card renders from the graph; the Tutor note loads on its own

- **When:** day 3
- **Area:** web
- **Context:** with the CLI backend a step page awaited the Tutor note before returning any step data, so `/path` step clicks, `/` and the check page showed "Loading..." for 10 to 75 s.
- **Options considered:** keep `SsrMode::Async` and wait; out-of-order streaming; a separate note fetch with in-order streaming.
- **Choice:** the step card is built from the graph only, and the Tutor note loads through its own `step_note` server function (keyed by the stable step key) in its own Suspense with a "Tutor is writing a note..." skeleton. `/`, `/path` and the check route use `SsrMode::InOrder`, so a direct load streams the card first and JavaScript-off still gets the note inline.
- **Why:** client navigation shows the card at once (INV-2 already keeps it graph-only), and INV-4 and INV-5 hold unchanged. Trade-off: on a direct load, content after the note (and hydration, the chat panel) waits for the note, as the whole page did before.
- **Agent's role:** the agent implemented and tested the split, and checked it live against a slowed fake CLI.
- **Commits:** see `Decision: D9` trailers.

## Anything else

- **Live key untested.** No API key was available overnight, so the Messages API path (`HttpModel`) ran only against a scripted fake model and `AGENT_FAULT=timeout|badjson`. The same `ClaudeTutor` loop has since run live through the Claude Code CLI (D7).
- **Demo video** recorded by a Playwright script (`scripts/demo/record.sh`) from the release build in offline mode plus the two fault runs; the narration is in `docs/demo-script.md` and is read over it.
- **Parked:** the Tutor Stop button, the rate-limit send queue, "Not sent", "Restore v{n-1}", accepting unknown skill ids, profile proposals from a package.json or CV, profile lint, placement quiz, compiler-error questions, circuit breaker, readiness score.
- **Next:** call the live API in CI with a small budget, a shared transaction for Accept, and a Tab focus trap in the Cmd+K dialog.
