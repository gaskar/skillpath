# AGENTS.md

Guidance for coding agents working in this repository. The product is described in
[README.md](README.md); the challenge rules are in [docs/CHALLENGE.md](docs/CHALLENGE.md)
(keep that file verbatim). Decisions are logged in [.worklog/README.md](.worklog/README.md).

## What this is

skillpath is one Rust crate: a Leptos 0.8 app rendered on the server (axum, `ssr` feature) and
hydrated in the browser from WebAssembly (`hydrate` feature), built by cargo-leptos. A pure,
deterministic planner core computes gaps and the learning path from `skills.json` and a
hand-written transfer table; the Tutor (an LLM agent with a bounded read-only tool loop) only
annotates, grades and proposes.

## Module layout

| Path | Role |
|---|---|
| `src/graph.rs`, `src/transfer.rs`, `src/profile.rs`, `src/gap.rs`, `src/path.rs`, `src/progress.rs` | Pure planner core. No web, database or LLM code. Compiles for both targets |
| `src/db.rs` | `ssr` only. SQLite through sqlx with runtime queries; version, evidence, review and chat rows are insert-only |
| `src/agent/` | `ssr` only. `Tutor` trait, `OfflineTutor`, `ClaudeTutor` (bounded loop, fallbacks, `AGENT_FAULT`), read-only tools, Messages API types, `CliModel` in `cli.rs` (the Claude Code CLI backend) |
| `src/chat.rs` | `ssr` only. Slash commands, quizzes, proposal cards, palette search; no agent calls |
| `src/web/` | Leptos pages and server functions, one file per page area, plus the `/chat/stream/{msg}` SSE handler |
| `src/app.rs`, `src/ui.rs` | Router and app shell; hand-ported shadcn components |
| `src/main.rs` | Server binary: loads `skills.json`, opens `skillpath.db`, picks the tutor from the environment |
| `migrations/` | SQLite schema, embedded with `sqlx::migrate!()` |
| `tests/web.rs` | In-process integration tests over the full router with plain-form posts |
| `static/` | `input.css` and the committed, generated `app.css` |
| `scripts/demo/` | Tooling only: the Playwright recording of the demo video |

## Idioms

- No `unwrap` or `expect` outside tests. Errors are `thiserror` enums propagated with `?`.
- Server-only code (`db`, `agent`, `chat`, sqlx, reqwest, tokio) stays behind `#[cfg(feature = "ssr")]`
  so it never reaches the WASM bundle.
- Large `view!` trees end in `.into_any()` to keep type sizes and build output small.
- Every state change is a server function behind an `ActionForm` that redirects, so it works with
  JavaScript off. Tests post plain forms and assert the redirect `Location`.
- Pages are status 200 on bad input and on agent failure: show a message or a labelled fallback,
  never an error page.

## Invariants (from the epic)

- INV-1: the Tutor never writes state; changes happen only through a form the user accepts.
- INV-2: gaps and path steps come from the graph and transfer table, never from agent output.
- INV-3: never store, log or render `ANTHROPIC_API_KEY`; no keys, tokens or `.env` in the repo.
- INV-4: an agent failure renders a labelled degraded state, not an error page.
- INV-5: all five capabilities work with no API key and with JavaScript off.
- INV-6: never modify `skills.json`.
- INV-7: path versions are append-only.
- INV-8: keep `README.md` current with what is shipped.
- INV-9: log decisions as `Dn` in `.worklog/README.md` and tag carrying commits `Decision: Dn`.
- INV-10: clippy clean with `-D warnings`, no `unwrap` outside tests.

## Run

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked --version 0.3.13
cargo leptos serve
```

Open http://localhost:3000. With no environment variables the app runs offline. Optional:
`ANTHROPIC_API_KEY` (export it in the shell, never write it to a file) and
`AGENT_FAULT=timeout|badjson` to force the agent failure paths without a key.

`AGENT_BACKEND=claude-cli` runs the Tutor through the Claude Code CLI (`claude -p`, headless, no
tools) when no API key is set; an API key wins. Its turn budget is 75 s with 30 s per call (20 s
per turn on the API), and the timeout notice names the active budget. `SKILLPATH_CLI_MODEL`
picks the `--model` alias (default `sonnet`) and `SKILLPATH_CLAUDE_BIN` the binary (default
`claude` on `PATH`). Every backend, offline included, applies the scope guard (decision D8):
an out-of-scope request gets the fixed notice "I can only help with your Rust learning path."
with in-scope suggestions, and model text is never shown for a decline.

## Test

```sh
cargo test --features ssr
cargo clippy --all-targets --features ssr -- -D warnings
cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings
```

## Commits

- One decision per `Dn` entry in `.worklog/README.md`, logged in the same commit as the first
  code that carries it out.
- Each carrying commit ends with a `Decision: Dn` trailer in the final trailer block (no blank
  line between `Decision:` lines and other trailers, or git will not parse them).
- Never squash, rebase, amend pushed commits or force-push.
