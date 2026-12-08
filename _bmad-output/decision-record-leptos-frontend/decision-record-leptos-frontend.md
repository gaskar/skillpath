---
title: "D1 (revised): Leptos full-stack SSR with hydration on axum for the skillpath UI"
template: decision-record
version: 1.4.0
category: decisions
status: final
created: "2026-12-09"
updated: "2026-12-09"
supersedes: "D1 as first planned: axum server-rendered UI with askama, Tailwind standalone CLI and vendored htmx"
sources:
  - README.md
  - docs/CHALLENGE.md
  - .worklog/README.md
  - _bmad-output/epic-skillpath/epic-skillpath.md
  - _bmad-output/epic-skillpath/tickets/story-sam-keeps-a-profile-and-edits-gaps-in-the-browser-plan.md
  - _bmad-output/tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - _bmad-output/ux-mockups-v2/DESIGN.md
  - _bmad-output/ux-mockups-v2/EXPERIENCE.md
---

# D1 (revised): Leptos full-stack SSR with hydration on axum for the skillpath UI

## Status

Accepted. The user decided on 2026-12-09 at about 00:05 CET. This record revises worklog decision D1 (first planned in the [epic](../epic-skillpath/epic-skillpath.md) decision log on 2026-12-08). D1 is not yet in `.worklog/README.md`; log this revised form as D1.

## Context

- The [challenge brief](../../docs/CHALLENGE.md) says: "Build in one of the stacks that was assigned ... Solutions built in a different stack are discarded." The assigned stack is Rust.
- D1 as first planned: axum renders askama templates in the shadcn look, styled by the Tailwind standalone CLI, with vendored htmx for swaps and SSE. Story 2 is being built on that plan now (uncommitted `src/web/`, `src/db.rs`, `templates/`, `static/`, `migrations/`, `tests/web.rs`).
- The user wants the frontend written as Rust components, so the whole codebase reads as Rust. React and Angular were rejected because a TypeScript frontend risks the "different stack" rule.
- Governing invariants in the [epic](../epic-skillpath/epic-skillpath.md):
  - **No error page on agent failure (INV-4):** a failed agent call renders a labelled degraded state.
  - **Offline baseline (INV-5):** "skillpath shall run all five core capabilities with no API key and with JavaScript off."
  - **Agent never writes state (INV-1):** the Tutor changes state only through a form post the user accepts.
  - **Idiomatic Rust (INV-10):** clippy clean with `-D warnings`, no `unwrap` outside tests.
- Tutor streaming: D4 in the [tech evaluation](../tech-evaluation-agent-library/tech-evaluation-agent-library.md) fixes our own `Tutor` trait, a bounded tool loop, and SSE events (`tool`, `token`, `done`, `error`) per [EXPERIENCE.md](../ux-mockups-v2/EXPERIENCE.md).
- Deadline: Wed 9 Dec 09:00 CET. About 8.5 hours remain for stories 2 to 6, including the demo video.

Toolchain and versions, checked on 2026-12-09 with `cargo search`, `cargo info`, the crates.io versions API, `rustup` and `which`:

| Item | Verified state |
|---|---|
| cargo / rustc | 1.100.1, stable-aarch64-apple-darwin; crate has `edition = "2024"`, `rust-version = "1.100"` |
| `wasm32-unknown-unknown` target | Not installed (only `aarch64-apple-darwin`) |
| cargo-leptos | Not installed; latest 0.3.13 (2026-11-30) |
| trunk, wasm-bindgen CLI | Not installed |
| Tailwind standalone CLI | Present at `bin/tailwindcss` (git-ignored; story 2 plan pins v3.4.17) |
| leptos | Latest stable 0.8.23 (2026-10-31); newest overall 0.9.0-rc2 (pre-release, 2026-12-04) |
| leptos_axum | Latest stable 0.8.10; needs `leptos ^0.8.20`, `axum ^0.8`, `tower-http ^0.6` |
| leptos_router / leptos_meta / server_fn | 0.8.17 / 0.8.7 / 0.8.13 stable |
| leptos-shadcn-ui | 0.9.0, last published 2025-09-20; needs `leptos ^0.8`, `leptos_router ^0.8`, `tailwind_fuse ^0.3`; about 6.9k downloads total |
| axum / sqlx | 0.8.9 / 0.9.1 (story 2 already uses axum 0.8, sqlx 0.9) |

## Decision drivers

1. Stack rule: every authored line is Rust; no TypeScript or JavaScript build to explain to judges.
2. INV-5: all five capabilities with no API key and JavaScript off.
3. Overnight risk: proven tooling path, one build command, a fallback that keeps the submission alive.
4. Reuse of story 1's pure core and story 2's SQLite layer.
5. Tutor streaming (REQ-31) and the shadcn look from DESIGN.md.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Keep D1 as planned (askama + htmx) | Story 2 is half built; plain `cargo run`; INV-5 holds by design | Templates are HTML, not Rust components; the user ruled it out as the target |
| B. Leptos SSR + hydration on axum via cargo-leptos | Server renders full HTML, so pages and `ActionForm` posts work with JS off; server functions replace hand-written routes; the mainstream `start-axum` path; Rust components on both sides | Two builds (server + WASM); needs cargo-leptos and the WASM target; hydration-mismatch bugs; `cargo run` alone no longer builds the client |
| C. Leptos CSR via Trunk + axum JSON API | Simplest Leptos mental model | A blank page with JS off breaks INV-5; a JSON API layer to write; a second tool (Trunk) |
| D. Leptos islands (SSR, hydrate only `#[island]` parts) | Smallest WASM; most of the page is static HTML, a good INV-5 fit | Less trodden in docs and examples; context and router rules differ; more unknowns overnight |
| E. React or Angular with shadcn | Real shadcn/ui | Breaks driver 1; rejected by the user |

## Decision

We will build the UI with Leptos 0.8 in full-stack SSR plus hydration mode on axum, built by cargo-leptos, with server functions and `ActionForm` for every state change. Option B won because it is the only Leptos shape that keeps INV-5 intact and follows the documented `start-axum` path.

- **Pin:** `leptos = "0.8"` (0.8.23), `leptos_axum = "0.8"` (0.8.10), `leptos_router = "0.8"`, `leptos_meta = "0.8"`, cargo-leptos 0.3.13. Do not use 0.9.0-rc2: it is a pre-release, and leptos-shadcn-ui requires `^0.8`.
- **Crate layout:** one crate with `crate-type = ["cdylib", "rlib"]` and features `ssr` (axum, tokio, sqlx, `leptos/ssr`, leptos_axum) and `hydrate` (`leptos/hydrate`). sqlx and the `Db` live behind `ssr`. Story 1's pure modules compile for both targets; only the server calls `SkillGraph` file loading.
- **INV-5 stays as written.** With JS off, the server renders every page, and an `ActionForm` posts to its server function as a plain form, then redirects. The WASM bundle is progressive enhancement only. Story tests keep asserting that each POST works without JS.
- **Styling:** we will hand-port the shadcn tokens and component anatomy into a small Rust `ui` module (Button, Badge, Card, Field, Alert, Sheet) and keep story 2's `tailwind.config.js`, `static/input.css` and `bin/tailwindcss`. Tailwind's `content` scans `src/**/*.rs`. cargo-leptos serves the committed `static/app.css` through `style-file`, so it downloads no Tailwind. leptos-shadcn-ui is allowed for one complex component (Dialog for Cmd+K) only after a 20-minute spike compiles it on 0.8.23.
- **Tutor streaming:** keep D4's plain axum SSE route `GET /chat/stream/:msg` on the same router as `leptos_routes`. A hydrated Tutor component reads it with `EventSource` (web-sys). Without JS, the composer `ActionForm` posts, and the page renders when the reply completes. Streaming server functions in Leptos 0.8 were considered and not chosen: SSE already fits D4's event names and needs no new encoding.

Install commands (need network; not run in this record):

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-leptos --locked --version 0.3.13
```

On first build, cargo-leptos downloads a matching wasm-bindgen CLI (and wasm-opt for `--release`); this also needs network.

## Consequences

Carries over from story 2:

- `migrations/0001_init.sql`, `src/db.rs` (`Db`, runtime `sqlx::query`, append-only `path_versions`, seed), and `DbError`, all behind `ssr`.
- The data model, validation rules and messages, cookie-selected profile, and the I/O matrix of the [story 2 plan](../epic-skillpath/tickets/story-sam-keeps-a-profile-and-edits-gaps-in-the-browser-plan.md).
- axum `AppState`, startup in `main.rs` (graph load, migrations, `agent_on` flag, port 3000), now wrapped by `leptos_axum::generate_route_list` and `leptos_routes`.
- Tailwind config, token CSS, and the standalone binary.
- Routes become server functions: `save_profile`, `create_profile`, `select_profile`, `add_gap`, `remove_gap`. Page GETs become Leptos routes `/profile`, `/profile/new`, `/gaps`. The flash code-to-message map stays.
- `tests/web.rs` cases that check database and redirect behaviour carry over; their request paths change to server-function URLs.

Thrown away:

- askama templates (`templates/*.html`, `templates/ui/`) and the askama dependency; their markup is the porting reference for `view!` components.
- Vendored htmx and its SSE extension, and `tower-http` `ServeDir` (leptos_axum serves the site).
- HTML-string assertions in `tests/web.rs` that depend on askama output.

Becomes harder or costs more:

- `cargo run` alone no longer builds the client. The README run command becomes `cargo leptos serve` (or `cargo leptos watch`), plus the two install commands. The story 2 constraint "a fresh clone runs with `cargo run` and no extra tools" is dropped.
- Two compilations per change (server and WASM) slow the edit loop. (see Assumptions)
- leptos_axum pulls `tower-http 0.6` next to story 2's 0.7; drop 0.7 if it stays unused.
- Worklog About: Interface becomes "Web UI, server-rendered with Leptos and hydrated in WASM".

Top risks for the overnight build:

| Risk | Mitigation |
|---|---|
| Tooling install or first build fails (network, wasm-bindgen version mismatch) | Spike first; time-box below |
| Hydration mismatches and panics in the browser | Keep pages server-first; hydrate only the Tutor panel and Cmd+K behaviour that needs it |
| leptos-shadcn-ui stale (no release since 2025-09) or class drift | Hand-port by default; library only for one spiked component |
| Rewriting story 2 eats the time for stories 3 to 6 | Port story 2 screen by screen; reuse `db.rs` unchanged |
| Unfamiliar API under time pressure (signals, `Resource`, `ActionForm` redirects) | Follow the `start-axum` template; no islands, no 0.9 |

Fallback: the gate is 01:30 CET. By then the cargo-leptos scaffold shall serve `/profile` from the shared `Db`. One `ActionForm` shall work with JS off and with JS on. IF the gate fails, THEN we keep story 2's askama + htmx pages and finish stories 3 to 6 on the original D1. The fallback is still all Rust (htmx is a vendored file, not authored code). We then record this record as rejected in the worklog's Looking back.

## Confirmation

- At 01:30 CET: the spike gate above passes, or the fallback starts.
- Before submission: `cargo leptos serve` with no environment variables shows all five capabilities with JavaScript disabled in the browser (INV-5).
- `cargo clippy --all-targets --features ssr -- -D warnings` and the same with `--features hydrate --target wasm32-unknown-unknown` are clean (INV-10).
- `git log --grep="Decision: D1"` lists the first Leptos commit (INV-9).

## Links

- [Epic: invariants and decision log](../epic-skillpath/epic-skillpath.md)
- [Story 2 plan](../epic-skillpath/tickets/story-sam-keeps-a-profile-and-edits-gaps-in-the-browser-plan.md)
- [Tech evaluation, D4](../tech-evaluation-agent-library/tech-evaluation-agent-library.md)
- [DESIGN.md](../ux-mockups-v2/DESIGN.md) and [EXPERIENCE.md](../ux-mockups-v2/EXPERIENCE.md)
- [Challenge brief](../../docs/CHALLENGE.md)
- [Work log](../../.worklog/README.md)

## Assumptions

- Decision, Styling: leptos-shadcn-ui class names match our Tailwind v3 token config. Unverified.
- Decision, Tutor streaming: Leptos 0.8 server functions support streamed output. From memory; the choice of SSE does not depend on it.
- Consequences: incremental build time of 30 to 90 s. Unmeasured.
