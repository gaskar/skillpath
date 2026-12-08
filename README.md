# skillpath

**A differences course for developers moving to an unfamiliar stack.** skillpath starts
from what you already know, not from chapter one. It works out what is missing for your
goal and gives you a short path that marks each step as one of three kinds: a concept
that transfers, a "false friend" that looks the same but behaves differently, or
genuinely new ground.

> Status: in progress for the Proxify hackathon "Go beyond your stack". The sections below
> describe the target design. Items marked *(planned)* are not built yet.

## Stack

**Rust** (far tier from a TypeScript home stack).

- [axum](https://github.com/tokio-rs/axum) on tokio: web server, rendered on the server
- [askama](https://github.com/askama-rs/askama): HTML templates checked at compile time
- [sqlx](https://github.com/launchbadge/sqlx) with SQLite: storage, with queries checked at compile time
- serde and reqwest: the skill graph and LLM calls, including our own bounded tool loop for the Tutor chat
- thiserror: typed errors
- The [shadcn/ui](https://ui.shadcn.com) look, without React: shadcn's design tokens and component markup in askama templates, styled with the [Tailwind CSS standalone CLI](https://tailwindcss.com/blog/standalone-cli) (one binary, no Node)
- [htmx](https://htmx.org), a copy kept in the repo: form swaps and server-sent events for streaming chat replies

There is no JavaScript or TypeScript build step and no frontend framework. The app is written in Rust
and HTML. The browser runs only the copy of htmx kept in the repo.

## Run it locally

You need a Rust toolchain (stable, edition 2024).

```sh
cargo run
```

Then open http://localhost:3000 *(planned)*. The layout is desktop-first and still works on a phone.

With no settings at all, the app runs in **offline mode**. Gap analysis, the learning path
and progress all work from the skill graph alone. The LLM is optional.

| Environment variable | Effect |
|---|---|
| `ANTHROPIC_API_KEY` | Optional. Turns the agent feature on. It is only read at startup, and never stored or logged. |
| `AGENT_FAULT` | Optional. Set it to `timeout` or `badjson` to force an LLM failure, for demos and tests. |

Never commit a key or a `.env` file.

## The five core capabilities

| Capability | What skillpath does | Route | Module |
|---|---|---|---|
| Skill profile | Stores your skills (level 1-5, years, optional "how I know" note) and a goal: a role, a project or a new stack. | `/profile` | `profile` |
| Gap analysis | Starts from `skills.json`: the goal node and its ancestors, minus what you know. Rust is added to the graph when it loads. You can add or remove gaps. Shows your head start first. | `/gaps` | `graph`, `gap` |
| Learning path | Orders the gaps so prerequisites come first. Each step has the concept you already know, what differs, its kind (transfers, false friend or new) and one check question. | `/path` | `path` |
| Progress check | Progress is recomputed from your evidence log every time. The home screen shows the next step. Changing the goal or the gaps creates a new path version, shown as a diff of kept, dropped and inserted steps. | `/`, `/path/versions` | `progress`, `path` |
| Agent feature | **The Tutor**, a chat panel that plans with you. Whatever you have selected goes along with your message. The agent reads your profile and the graph through read-only tools. Every reply is a cited answer, a quick quiz, or a proposed path change previewed as a diff, which only applies when you accept it and creates a new path version. It also writes "why this differs for you" notes and grades open answers. There is a Cmd+K palette and slash commands (`/goal`, `/skip`, `/explain`, `/quiz`). Every piece of content is labelled with its source: graph, agent or cache. | chat panel, `/palette`, `/chat/stream` | `agent`, `web` |

The routes are the target layout *(planned)*. The pure planner modules (`graph`, `transfer`,
`profile`, `gap`, `path`, `progress`) are built; `agent` and `web` are *(planned)*.

## Agent feature and what happens when the LLM fails

The app makes every LLM call through a `Tutor` trait with two versions:

- `OfflineTutor`: works from the skill graph and a TypeScript-to-Rust transfer table. It answers
  slash commands and quizzes, and never fails.
- `ClaudeTutor`: a bounded tool loop. It makes at most 4 rounds of read-only tool calls, then one
  structured `TutorReply`: an answer, a quiz or a proposal. Each round has its own timeout, and it
  remembers the last 6 messages. Tools can only read. A proposal changes nothing until you accept it.

We chose our own trait over a LangChain port or rig-core. The reasons are in the
[tech evaluation](_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md) (decision D4).

| Failure | Behaviour |
|---|---|
| No API key | Offline mode. The labels show `graph`. |
| Timeout or upstream error | The path from the graph alone appears straight away, with a visible "agent offline" notice. The last good annotation from the cache is shown when there is one, labelled stale. |
| Malformed JSON | One retry with a repair prompt, then the app falls back to the offline annotation. |
| Unknown skill id | The app checks every id against the graph. Unknown ones become suggested additions that you accept or reject. |
| Grading fails | Your answer is saved as "pending review" and a retry button grades it later. Answers are never lost. |
| Chat fails mid-loop | The reply falls back to a single call, then to a graph-only answer, labelled with its source. The message stays in the thread with a Retry button. |

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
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

`OfflineTutor` and `AGENT_FAULT` will drive the tests for failures *(planned)*.

## Repository layout

| Path | Contents |
|---|---|
| `src/lib.rs` | The planner library: a pure core with no web, database or LLM code |
| `src/graph.rs` | `SkillGraph`: loads `skills.json` read-only and grafts the Rust node (id 5000, related to C++ and Golang) |
| `src/transfer.rs` | The static TypeScript-to-Rust transfer table: 16 concepts with kind, anchor, snippets, check question and link |
| `src/profile.rs` | `Profile`, `ClaimedSkill`, `Level` (1 to 5) and `Goal` |
| `src/gap.rs` | Gap computation, the head-start count and `PlanError` |
| `src/path.rs` | Ordered steps, append-only `PathHistory`, `PathEdit`, dry runs and the version diff |
| `src/progress.rs` | `Evidence`, derived `StepState` and the next step |
| `src/main.rs` | A thin binary that loads the graph and prints a summary (the web server comes later) |
| `skills.json` | The skill graph supplied with the challenge |
| `STACK_TIERS.md` | The stack tiers table from the challenge |
| `docs/CHALLENGE.md` | The original challenge brief and rules |
| `.worklog/README.md` | The decision log (D1, D2, ...), linked to commits with `Decision: Dn` trailers |
| `.claude/`, `_bmad/` | Agent configuration and skills |
| `_bmad-output/` | BMad planning output: the brainstorm and intent doc, the tech evaluation, the UX mockups (`ux-mockups-v2/` is current) and the build plan (`epic-skillpath/`: one epic, six stories) |

## Links

- Challenge brief: [docs/CHALLENGE.md](docs/CHALLENGE.md)
- Decision log: [.worklog/README.md](.worklog/README.md)
- UX mockups (shadcn look, desktop-first, Tutor chat): [_bmad-output/ux-mockups-v2/index.html](_bmad-output/ux-mockups-v2/index.html)
- Build plan, one epic with six stories in build order: [_bmad-output/epic-skillpath/epic-skillpath.md](_bmad-output/epic-skillpath/epic-skillpath.md)
- Agent library evaluation (decision D4): [_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md](_bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md)
- Demo video: *(to be added)*
