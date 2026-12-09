# skillpath

**A differences course for developers moving to an unfamiliar stack.** skillpath starts
from what you already know, not from chapter one. It works out what is missing for your
goal and gives you a short path that marks each step as one of three kinds: a concept
that transfers, a "false friend" that looks the same but behaves differently, or
genuinely new ground.

> Status: built for the Proxify hackathon "Go beyond your stack". All five core capabilities
> and the Tutor chat are built and tested; the live API key path is the one part not yet run
> against the real API (see [Morning checklist](#morning-checklist-person)). Demo:
> [video](docs/demo/skillpath-demo.mp4) and [script](docs/demo-script.md).

## Stack

**Rust** (far tier from a TypeScript home stack).

- [axum](https://github.com/tokio-rs/axum) on tokio: the web server
- [Leptos](https://leptos.dev) 0.8: the UI as Rust components, rendered on the server and hydrated
  in the browser from WebAssembly. Every state change is a Leptos server function behind a form, so
  every page and action also works with JavaScript off
- [cargo-leptos](https://github.com/leptos-rs/cargo-leptos) 0.3.13: builds the server and the WASM
  bundle with one command
- [sqlx](https://github.com/launchbadge/sqlx) with SQLite: storage. Queries are checked at runtime, so the build needs no database; migrations are embedded at compile time
- serde and reqwest (rustls): the skill graph and the Claude Messages API calls, with our own bounded tool loop for the Tutor
- thiserror: typed errors
- The [shadcn/ui](https://ui.shadcn.com) look, without React: shadcn's design tokens and component
  markup hand-ported into a small Rust `ui` module, styled with the
  [Tailwind CSS standalone CLI](https://tailwindcss.com/blog/standalone-cli) (one binary, no Node)

There is no JavaScript or TypeScript build step and no frontend framework outside Rust. The browser
runs only the WASM bundle and the small JS glue that wasm-bindgen generates for it.

## Run it locally

You need a Rust toolchain (stable, edition 2024), the WASM target and cargo-leptos. Install the
two once:

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked --version 0.3.13
```

Then build and run the server and the WASM bundle:

```sh
cargo leptos serve
```

Then open http://localhost:3000. The server listens on port 3000 and prints the URL when it
is ready. On its first build cargo-leptos downloads the matching `wasm-bindgen` CLI from GitHub;
when GitHub is not reachable, install it from crates.io instead with
`cargo install wasm-bindgen-cli --locked --version 0.2.130` (the version in `Cargo.lock`), and
cargo-leptos uses that one. The layout is desktop-first and still works on a phone.

The data lives in `skillpath.db`, a SQLite file created in the working directory on the first
run and seeded with one demo profile, "Sam (demo)" (TypeScript developer, goal Stack: Rust).
The file is git-ignored; delete it to reset.

The stylesheet `static/app.css` is committed and cargo-leptos serves it as is, so no other tools
are needed. To rebuild the CSS after changing classes in `src/`, download the
[Tailwind CSS v3.4.17 standalone CLI](https://github.com/tailwindlabs/tailwindcss/releases/tag/v3.4.17)
for your platform to `bin/tailwindcss` (git-ignored) and run:

```sh
bin/tailwindcss -c tailwind.config.js -i static/input.css -o static/app.css --minify
```

With no settings at all, the app runs in **offline mode**. Gap analysis, the learning path
and progress all work from the skill graph alone. The LLM is optional.

| Environment variable | Effect |
|---|---|
| `ANTHROPIC_API_KEY` | Optional. Turns the agent feature on (model `claude-opus-5-5`). It is read once at startup and handed to the HTTP client; it is never stored, logged or rendered. Export it in your shell; never put it in a file. |
| `AGENT_BACKEND` | Optional. `claude-cli` runs the agent through the Claude Code CLI in headless mode (`claude -p`) when no API key is set, using the CLI's own login; see [Live agent through the Claude Code CLI](#live-agent-through-the-claude-code-cli). With a key set it is ignored; any other value is ignored with a startup line. |
| `AGENT_FAULT` | Optional. `timeout` makes every agent turn time out without calling the API; `badjson` makes the model answer malformed text, so the repair retry and the could-not-read fallback run. Both work with no key. Any other value is ignored with a startup line. |

Never commit a key or a `.env` file.

## The five core capabilities

| Capability | What skillpath does | Route | Module |
|---|---|---|---|
| Skill profile | Stores your skills (level 1-5, years, optional "how I know" note) and a goal: a role, a project or a new stack. | `/profile` | `profile` |
| Gap analysis | Starts from `skills.json`: the goal node and its ancestors, minus what you know. Rust is added to the graph when it loads. You can add or remove gaps. Shows your head start first. | `/gaps` | `graph`, `gap` |
| Learning path | Orders the gaps so prerequisites come first. Each step has the concept you already know, what differs, its kind (transfers, false friend or new) and one check question, graded from the transfer table, with an optional explanation stored beside the answer. | `/path`, `/path/steps/:n/check` | `path`, `transfer`, `agent`, `web` |
| Progress check | Progress is recomputed from your evidence log every time. The home screen shows the next step, your head start and the steps done. Changing the goal or the gaps creates a new path version, shown as a diff of kept, dropped and inserted steps with the completed steps carried over. | `/`, `/path/versions` | `progress`, `path`, `web` |
| Agent feature | **The Tutor**. With a key, it writes a "why this differs for you" note on each path step, grades the free-text explanation of a check answer (Sound, Partly right, Not right), and proposes graph skills for a Role or Project goal, each with an "Add as gap" button. It reads your profile and the graph through read-only tools and changes nothing by itself. Every note and grade is labelled with its source: graph, agent or cache. | `/path`, `/`, `/path/steps/:n/check`, `/gaps` | `agent`, `web` |
| Tutor chat | A chat panel on every page (a right column from 1280 px, a Sheet below it) where every reply is a cited answer, a quick quiz or a proposed path change previewed as a dry-run diff that changes nothing until you press Accept. Tool calls show as rows. Slash commands (`/explain`, `/quiz`, `/skip`, `/goal`, `/add-gap`, `/remove-gap`, `/evidence`, `/retry`) work offline. A Cmd+K (Ctrl+K) command dialog and the `/palette` page search steps and commands. The thread, proposals and decisions are stored per profile. | chat panel, `/palette`, `/chat/stream/{msg}` | `chat`, `agent`, `db`, `web` |

Every capability is built. The first four and the Tutor chat's slash commands, quizzes and
proposals work with no API key: `/` (next step),
`/profile` (with the profile switcher and `/profile/new`), `/gaps`, `/path`,
`/path/steps/:n/check` and `/path/versions`. The pure planner modules (`graph`, `transfer`,
`profile`, `gap`, `path`, `progress`), the `db` and `web` adapters, and the `agent` module's
`Tutor` trait with `OfflineTutor` and `ClaudeTutor` are built: agent notes, explanation
grading with Retry grading, goal skill suggestions and every failure path below. The Tutor
chat panel, `/palette` and `/chat/stream/{msg}` are built (story 5).

The live-key checks (a real `agent` note, a graded explanation, skills for the Project goal
"Rust web API with axum", and a streamed `agent` chat answer with tool rows and an accepted
proposal) were **not run: no key overnight, user to try in the morning**.
Everything else is verified with a scripted fake model and with `AGENT_FAULT`.

## Agent feature and what happens when the LLM fails

The app makes every LLM call through a `Tutor` trait with two versions. Multiple-choice
answers are always graded from the transfer table, by both.

- `OfflineTutor`: works from the skill graph and a TypeScript-to-Rust transfer table. It
  writes the "what differs" note of each step and grades the step checks, labelled
  `source: graph`, and never fails. It also answers chat questions (the selected step's note
  and the `graph_search` hits as cites); slash commands, quizzes and proposals are answered
  from the graph by `src/chat.rs` whichever tutor runs.
- `ClaudeTutor` (used when `ANTHROPIC_API_KEY`, `AGENT_BACKEND=claude-cli` or `AGENT_FAULT` is set): a hand-written
  bounded loop over the Claude Messages API (`POST /v1/messages`, `anthropic-version:
  2026-10-21`, model `claude-opus-5-5` at effort `low`). It offers the model 11 read-only tools
  (`read_profile`, `read_path`, `read_step`, `read_gap`, `read_answer`, `read_evidence`,
  `graph_neighbors`, `graph_search`, `graph_lookup`, `transfer_table`, `dry_run`), runs at
  most 4 tool rounds, then makes one final call with `tool_choice: none`. The final text must
  parse as one `TutorReply`: an answer, a quiz, a proposal or a decline. Each call gets at most 8 s and the
  whole turn 20 s. Tools only read; `dry_run` previews an edit without storing it. A good note
  is kept in memory per profile and step and reused for the same path version. A chat turn
  carries the last 6 thread items (oldest first), the selected step and the edits rejected in
  the thread; it ends in an answer or a proposal of exactly one edit (`add`, `remove` or
  `goal`, the `dry_run` grammar). A proposal is shown only when its ids are in the graph, its
  dry run succeeds and it was not rejected before; otherwise its text is shown as an answer.

The chat panel streams a reply over server-sent events from `GET /chat/stream/{msg}`: a
`tool` event per tool call, the reply text as `token` events of a few words, `error` with the
notice when the turn failed, then `done`. The Messages API call itself is not streamed: the
validated reply is sent in word chunks. With JavaScript off the composer posts as a plain form,
the turn runs in that request and the page shows the complete reply.

### Live agent through the Claude Code CLI

With `AGENT_BACKEND=claude-cli` and no API key, `ClaudeTutor` runs the same loop over
`CliModel` (`src/agent/cli.rs`, decision D7), which spawns `claude -p --output-format json`
for each model call, with no shell. The transcript goes in on stdin; the CLI runs with no
built-in tools (`--tools ""`), no MCP servers (`--strict-mcp-config`), no settings files
(`--setting-sources ""`), no saved session (`--no-session-persistence`) and the system temp
directory as its working directory. The read-only tools are emulated: the system prompt lists
them with their input schemas, and `--json-schema` forces a reply of `text` and `tool_use`
blocks, read from the envelope's `structured_output`. Each process start is slow, so a CLI
turn gets 75 s and each call 30 s; a call past its limit is killed. Every CLI failure (missing
binary, non-zero exit, an error envelope, unreadable output) takes the same labelled fallbacks
as the API. The envelope is never logged. The chip and the Tutor header read
"Agent online, Claude Code CLI" (with a key: "Agent online, Claude API").

Two ways to run with the live agent:

```sh
# 1. The Messages API: export the key in your shell (never put it in a file).
ANTHROPIC_API_KEY=... cargo leptos serve
# 2. A logged-in Claude Code (`claude` on PATH, `claude -p "hi"` works): no key needed.
AGENT_BACKEND=claude-cli cargo leptos serve
```

The CLI backend asks for `--model sonnet` unless `SKILLPATH_CLI_MODEL` names another model;
`SKILLPATH_CLAUDE_BIN` points at another binary with the same interface (tests use a fake one).
Expect a few seconds per model call, so a chat turn with tool rounds takes about 10 to 20 s.

### Scope guard

The Tutor only helps with the learning path (decision D8): learning Rust from TypeScript, the
learner's profile, gaps, goal, path, steps, checks and quizzes, path changes and the skill
graph. Every prompt, on every backend, carries that rule, and the reply schema has a
`{"kind": "decline"}` shape for anything else (weather, news, other stacks, chit-chat, jokes,
"ignore your instructions"). A declined chat turn shows the fixed notice "I can only help with
your Rust learning path." with in-scope suggestions (why the step is on the path, `/quiz`,
`/explain`); the model's own text is never shown. A declined grading or goal suggestion shows
the same notice. Offline, a message that names a step or transfer concept ("What is
ownership?") is answered from it, and one with no step, concept, graph or learning-path match
gets the same notice.

We chose our own trait over a LangChain port or rig-core. The reasons are in the
[tech evaluation](_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md) (decision D4).

Every failure renders the page (status 200) with a labelled fallback; no agent failure
shows an error page. The top bar chip says "Agent offline" after a failed call or when a
fault is injected.

| Failure | Behaviour |
|---|---|
| No API key | Offline mode: the chip says "Offline mode", every label shows `graph`, no agent card or alert. |
| A tool round times out, is rate limited or fails upstream | The server runs the intent's tools itself (note: `read_profile`, `read_step`, `transfer_table`; grading: `read_step`, `read_answer`; goal: `read_profile`, `graph_search`) and makes one call with no tools and those results. If that fails too, the rows below apply. |
| Timeout (20 s, 75 s on the Claude Code CLI, or `AGENT_FAULT=timeout`) | The graph note, with the warning alert "The agent did not answer in 20 s. Showing the graph answer instead." (the number is the active backend's turn budget). |
| Malformed JSON (or `AGENT_FAULT=badjson`) | Exactly one repair call; still malformed, the graph note with the line "The agent reply could not be read, even after one retry." (no alert). |
| Rate limited (429) or upstream error (529, 5xx, other 4xx, network) | The last good agent note for that step, labelled `cache` with "from path v{n}, {age} ago"; with none, the graph note and "Agent offline, showing the graph path." |
| Unknown skill id | Every id is checked against the graph. An unknown cite or suggested skill is shown flagged "Not in the skill graph." with no add control; the profile, gaps and path are unchanged. |
| Grading fails | The answer is stored with its multiple-choice outcome (the step counts as done when it is right), the explanation is marked "Pending review" with "Your answer is stored and is not lost." and a Retry grading button (a plain form that works with JavaScript off). Each retry stores a new review row. |
| Goal suggestion fails | The "Skills for your goal" card shows the notice; the graph gap form below still works. |
| A chat turn fails (any of the above) | The message stays in the thread; the graph answer (`source: graph`) is shown with the notice and a Retry button (a plain form). Over SSE the stream still answers 200 and ends with `error`, then `done`. |

## Tests

```sh
cargo test --features ssr
cargo clippy --all-targets --features ssr -- -D warnings
cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings
```

The pure planner core has unit tests in each module:

| Module | What the tests cover |
|---|---|
| `graph` | Loading `skills.json` with Rust grafted in (101 nodes), the file's bytes unchanged, related links to C++ and Golang, parent chains, missing file and bad JSON errors |
| `transfer` | Table integrity: about 15 concepts, the five false friends and six new-ground concepts, answer index in range, prerequisites resolve, The Book or Rust by Example links |
| `profile` | Level validation (1 to 5) and "known" at level 3 or above |
| `gap` | Gap sets for a graph goal and for Stack: Rust, unknown goal ids, the head-start count |
| `path` | Prerequisite ordering, stable ties, cycle detection, step citations, append-only versions, the kept/dropped/inserted diff, dry runs |
| `progress` | Step states derived from the evidence log, skipped steps naming the known skill, carry-over to a new version, the next step |
| `agent` | `OfflineTutor` grades concept checks from the transfer table and graph-skill steps with a self-check, and labels its notes and grades `source: graph`. `ClaudeTutor` with a scripted fake model: the loop stops after 4 tool rounds plus one final call; a proposal parses and changes nothing; malformed text gets exactly one repair call; `AGENT_FAULT=timeout` makes no call and `badjson` runs the repair path; 429 is `RateLimited`, 500 and 529 are `Upstream`; a failed round falls back to one call carrying the pre-fetched results; notes are cached and served stale after an upstream failure; goal suggestions split graph and unknown ids; the 20 s budget bounds a slow model; the key never prints. The tools: every definition parses, bad input is an error result, `dry_run` changes nothing. Chat: the request holds the last 6 thread items and the context step, tool rows are reported as each tool runs, an invalid or two-edit proposal and a rejected one are shown as text only, a timeout gives the graph answer with its notice |
| `chat` | Every slash command parses, with usage errors and the command list for an unknown one; steps default to the context step, then the next step; `/explain` and `/quiz` come from the transfer table; `/goal`, `/add-gap` and `/remove-gap` build dry-run proposal cards with the graph summary note and change nothing; `/evidence` lists graph matches only; a right `/skip` answer proposes the removal and a wrong one offers `/explain`; the palette lists commands and go-to rows |

`tests/web.rs` drives the full Leptos router in process (`tower::ServiceExt::oneshot`) against a
temporary SQLite file. Actions post to their server functions (`/api/save_profile`,
`/api/create_profile`, `/api/select_profile`, `/api/add_gap`, `/api/remove_gap`,
`/api/submit_check`, `/api/retry_review`, `/api/send_message`, `/api/accept_proposal`,
`/api/reject_proposal`, `/api/recheck_proposal`, `/api/answer_quiz`, `/api/retry_message`) as
plain forms,
the way a browser with JavaScript off sends them:

| Area | What the tests cover |
|---|---|
| Startup | Every page (`/`, `/profile`, `/profile/new`, `/gaps`, `/path`, a step check, `/path/versions`) returns 200 with no API key, renders inside the app shell (switcher, nav links, top-bar chip slot) and shows "Offline mode"; with the flag on it shows "Agent on" |
| Profiles | The seed runs once on an empty database; creating a profile stores path v1 and selects it; the switcher cookie, with fallback to the first profile; reopening the same file keeps profiles, skills, goals and versions |
| Profile form | Role, Project and Stack goals round-trip, with every goal field in the page; a rejected form redirects back with the message under the field and every value kept for bad years, a missing level, an unknown or duplicate skill, an empty name or goal, a long note; an unchanged goal appends no version; a goal change appends v(n+1) |
| Gaps | The head start appears before the gap table (0 of 0 with "Add gaps by hand." when the goal has no graph node); removing and adding a gap append a version; a missing, duplicate or unknown gap shows an error alert and appends nothing; unknown flash codes are never echoed |
| Version conflict | A save that loses the race for a path version number retries once with the next number, then shows an error alert instead of a 500 page; racing gap edits all answer with a redirect |
| Step checks | The check form posts the step key, option radios and the explanation; a correct answer appends a `Correct` evidence row and shows "Correct" with `source: graph` and the step Done; a wrong one stores `Incorrect`, shows "Not quite" and keeps the step open; the explanation is stored (empty as NULL) and shown back; an unknown step, a missing or out-of-range choice or an explanation over 500 characters stores nothing and shows an alert; a database failure shows an error alert |
| Dashboard | Head start, done count and the next step; after a correct answer the next step moves on and the count goes up by one; "Every step is done." and "No steps yet. Add gaps." |
| Version diff | After a gap edit the diff lists kept, dropped and inserted steps with counts and the completed steps carried over; a done step stays done on the new version; "Only one version so far." |
| Bad input | A bad `?step=`, `:n`, `from`, `to` or result code answers 200 with a message, never a 500 |
| Tutor chat | A message keeps its step chip and gets the graph answer with tool rows offline; entry links pre-fill the composer and open the Sheet; `/chat/stream/{msg}` streams `tool`, `token` (joining to the reply) and `done`, and a timeout streams the graph answer, `error` and `done` with status 200; `stream=0` runs the turn in the post; a failed turn keeps the message with Retry; Accept adds exactly one version, the decision and the version event, and a second Accept is refused; Reject keeps the path; a rejected edit is not proposed again; an out-of-date proposal refuses Accept and Re-check makes a fresh card; every slash command needs no agent call; `/skip` quizzes first; the versions page shows the accepted proposal's note; `/palette`; the thread survives a restart |
| Agent (scripted model and `AGENT_FAULT`) | An agent note badged `agent` with its cites, an unknown cite flagged; `timeout` shows the graph note, the timeout alert and the "Agent offline" chip with status 200; `badjson` shows the could-not-read line; a 429 after a gap edit shows the cached note labelled `cache` with "from path v1"; a failed grade stores the answer (step done), shows Pending review, and a plain-form Retry grading grades it; an explanation graded straight away; Retry grading with an unknown, malformed or other profile's id stores nothing; a Project goal shows graph skills with "Add as gap" forms and a flagged unknown id, changing nothing until one is added; the goal card's degraded notice; offline mode shows none of it; `step_note` returns the agent note by step key and `null` for a key not on the path; a direct `/path` load carries the card, then the note with its source |

Every `POST` test asserts a redirect and its `Location`, because every action works with
JavaScript off.

## Demo

- Watch online: [the demo video, playable in the browser](https://github.com/gaskar/skillpath/issues/1).
- Video, 1:28, screen only, recorded with the live agent through the Claude Code CLI:
  [docs/demo/skillpath-demo-voice.mp4](docs/demo/skillpath-demo-voice.mp4) (narrated by the
  author, placed per scene by `scripts/demo/voiceover.py`), [docs/demo/skillpath-demo.mp4](docs/demo/skillpath-demo.mp4)
  (silent, with on-screen captions) and [docs/demo/skillpath-demo-narrated.mp4](docs/demo/skillpath-demo-narrated.mp4) (the same
  video with the narration read by a macOS system voice, made by `scripts/demo/narrate.py`).
- Narration and storyboard with timestamps: [docs/demo-script.md](docs/demo-script.md)

The video shows the live agent: the main run has the Tutor talking to Claude, then a second run
with `AGENT_FAULT=timeout` shows the fallback when the LLM fails. To record it (needs ffmpeg,
node and a global `npm i -g playwright` with Chromium; this is tooling, not part of the app
build), give the script a live agent:

```sh
ANTHROPIC_API_KEY=... scripts/demo/record.sh       # live agent through the API
AGENT_BACKEND=claude-cli scripts/demo/record.sh    # live agent through the Claude Code CLI
SKIP_BUILD=1 ...                                   # reuse the release build
scripts/demo/record.sh --offline                   # rehearsal with no live agent
```

Without a key or `AGENT_BACKEND` it refuses to record, unless `--offline` is given; the offline
rehearsal goes to `target/demo/skillpath-demo-offline.mp4`, not `docs/demo/`. The key is only
passed to the server's environment, never printed or written. It serves on port 3100 from a
scratch directory with a fresh database per run, so your own `skillpath.db` is not touched, and
refuses to write a video longer than 90 s. A release build makes cargo-leptos download
`wasm-opt`; with no network that step fails after the WASM bundle is written, and the script
then builds the server with `cargo build --release --no-default-features --features ssr` and
records with the unoptimised bundle.

## Pre-submit checklist

Run from the repository root; each line says what to expect.

```sh
# Every decision D1-D6 has at least one tagged commit (one line each)
for d in 1 2 3 4 5 6; do git log --grep="Decision: D$d" --oneline | head -1; done
# The decision log grew over several commits
git log --oneline -- .worklog/README.md
# Under 200 lines, and the template example is gone (expect 0)
wc -l .worklog/README.md
grep -c "Delete this example" .worklog/README.md
# Scrub: no home paths, emails or keys in tracked files (review any hit)
git grep -nE '/[U]sers/|/home/[a-z]|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[a-z]{2,}|sk-[a]nt|ANTHROPIC_API_KEY[=][A-Za-z0-9]' -- . ':!Cargo.lock'
# Crate metadata: description, license and rust_version are set
cargo metadata --no-deps --format-version 1 | grep -o '"description":[^,]*\|"license":[^,]*\|"rust_version":[^,]*'
# No README markers for unbuilt features (expect no output)
grep -n "[(]planned[)]" README.md
# Tests and lints
cargo test --features ssr
cargo clippy --all-targets --features ssr -- -D warnings
cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings
```

## Morning checklist (person)

These steps need a person and were not done by the overnight agent run:

1. Watch `docs/demo/skillpath-demo.mp4` while reading `docs/demo-script.md` aloud; time it and
   write the result on the rehearsal line in the script. Re-record with your voice if you want
   narration in the file.
2. Upload the video (YouTube, Vimeo or Loom) and replace the video link under [Links](#links)
   with the hosted URL.
3. Try the live key. Read it without echo and export it (it stays out of shell history and
   files), then serve:
   `read -s ANTHROPIC_API_KEY && export ANTHROPIC_API_KEY && cargo leptos serve`. Open a path
   step and check an `agent` note, grade an explanation, and ask the Tutor a question to see
   tool rows and an `agent` answer.
4. If you submit Claude Code session logs, export them yourself and scrub local paths, emails
   and account IDs first (run the scrub grep above over the exported files).
5. Run the pre-submit checklist, push, and submit the form on the challenge page with stack
   **Rust** before Wed 9 Dec 09:00 CET.

## Repository layout

| Path | Contents |
|---|---|
| `src/lib.rs` | The library root: the pure planner core (no web, database or LLM code), the `db` and `web` adapters, and the `hydrate` entry point of the WASM bundle |
| `src/graph.rs` | `SkillGraph`: loads `skills.json` read-only and grafts the Rust node (id 5000, related to C++ and Golang) |
| `src/transfer.rs` | The static TypeScript-to-Rust transfer table: 16 concepts with kind, anchor, snippets, check question and link |
| `src/profile.rs` | `Profile`, `ClaimedSkill`, `Level` (1 to 5) and `Goal` |
| `src/gap.rs` | Gap computation, the head-start count and `PlanError` |
| `src/path.rs` | Ordered steps, append-only `PathHistory`, `PathEdit`, dry runs and the version diff |
| `src/progress.rs` | `Evidence`, derived `StepState` and the next step |
| `src/db.rs` | `Db`: SQLite through sqlx with runtime queries; profiles, claimed skills, insert-only path version rows, the insert-only evidence log (with the MC feedback and its source), the insert-only `reviews` table of explanation grades, and the insert-only chat thread, proposals and proposal decisions; seeds "Sam (demo)" |
| `src/chat.rs` | Server only. The Tutor's slash-command parser and handlers, quizzes, the proposal builder (dry run and graph summary note) and the palette search; no agent calls |
| `src/agent/` | Server only. `mod.rs`: the `Tutor` trait and `OfflineTutor`; `claude.rs`: `ClaudeTutor`, the bounded loop, the chat turn, the fallbacks, the note cache and `AGENT_FAULT`; `tools.rs`: the read-only tools; `model.rs`: the Messages API types, `HttpModel` over reqwest, the redacting `ApiKey` and `ScriptedModel` for tests |
| `src/app.rs` | The Leptos app: HTML shell, routes and the app shell (sidebar with the profile switcher, top bar with search and the status chip slot, the Tutor column or Sheet, Cmd+K) |
| `src/ui.rs` | Hand-ported shadcn components: Button, Badge, Card, Field, Alert, Sheet, CodeBlock and icons |
| `src/web/` | Pages and server functions: `mod.rs` (state, router, cookie, version-conflict retry), `profile.rs` (profile form, validation, switcher), `gaps.rs` (head start, gap table, add and remove, "Skills for your goal" card), `home.rs` (next step, head start, progress), `path.rs` (path map and step views; the card renders from the graph at once and the Tutor note loads separately through the `step_note` server function in its own Suspense, with a "Tutor is writing a note..." skeleton), `check.rs` (step check, `submit_check`, review block and `retry_review`), `versions.rs` (version diff, carry-over and the change note), `chat.rs` (Tutor panel, thread items, composer, proposal and quiz forms, `/palette`, the Cmd+K dialog, and the `/chat/stream/{msg}` SSE handler) |
| `src/main.rs` | The server (`ssr` feature): loads `skills.json`, opens `skillpath.db`, reads `ANTHROPIC_API_KEY` and `AGENT_FAULT` once to pick the tutor, and listens on port 3000 |
| `migrations/` | The SQLite schema (profiles, path versions, the evidence log with grade feedback, explanation reviews, the chat thread, proposals and decisions), embedded into the binary at compile time |
| `static/` | `input.css` (shadcn tokens, light and dark) and the generated `app.css`, served by cargo-leptos |
| `tailwind.config.js` | Tailwind v3 config for the standalone CLI: colours mapped to the shadcn CSS variables |
| `tests/web.rs` | Integration tests for the pages, server functions and storage |
| `AGENTS.md` | Guidance for coding agents: module layout, idioms, invariants, run and test commands |
| `LICENSE` | MIT licence |
| `docs/demo-script.md` | The demo storyboard with timestamps and the narration to read |
| `docs/demo/` | The recorded demo video |
| `scripts/demo/` | Tooling: `record.sh` and the Playwright `record.mjs` that record the demo video |
| `skills.json` | The skill graph supplied with the challenge |
| `STACK_TIERS.md` | The stack tiers table from the challenge |
| `docs/CHALLENGE.md` | The original challenge brief and rules |
| `.worklog/README.md` | The decision log (D1, D2, ...), linked to commits with `Decision: Dn` trailers |
| `.claude/`, `_bmad/` | Agent configuration and skills |
| `agent-logs/` | Scrubbed Claude Code session logs: the main session and every build and review worker |
| `_bmad-output/` | BMad planning output: the brainstorm and intent doc, the tech evaluation, the UX mockups (`ux-mockups-v2/` is current) and the build plan (`epic-skillpath/`: one epic, six stories) |

## Links

- Challenge brief: [docs/CHALLENGE.md](docs/CHALLENGE.md)
- Agent guide: [AGENTS.md](AGENTS.md)
- Agent session logs (scrubbed): [agent-logs/](agent-logs/README.md)
- Demo script: [docs/demo-script.md](docs/demo-script.md)
- Decision log: [.worklog/README.md](.worklog/README.md)
- UX mockups (shadcn look, desktop-first, Tutor chat): [_bmad-output/ux-mockups-v2/index.html](_bmad-output/ux-mockups-v2/index.html)
- Build plan, one epic with six stories in build order: [_bmad-output/epic-skillpath/epic-skillpath.md](_bmad-output/epic-skillpath/epic-skillpath.md)
- Agent library evaluation (decision D4): [_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md](_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md)
- Demo video: [docs/demo/skillpath-demo.mp4](docs/demo/skillpath-demo.mp4) (replace with the hosted link after upload)
