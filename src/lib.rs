//! skillpath: a deterministic planner core plus its storage and web adapters.
//!
//! The six core modules are pure, with no web, database or LLM code:
//!
//! - [`graph`]: `skills.json` loaded into a [`graph::SkillGraph`], with Rust grafted in.
//! - [`transfer`]: the static TypeScript-to-Rust transfer table.
//! - [`profile`]: claimed skills, levels and the goal.
//! - [`gap`]: gap computation and the head-start count.
//! - [`path`]: ordered steps, append-only path versions, edits, dry runs and diffs.
//! - [`progress`]: step states derived from the evidence log.
//!
//! The adapters build on the core:
//!
//! - `db` (server only): SQLite storage for profiles, append-only path versions and the
//!   insert-only evidence log.
//! - `agent` (server only): the `Tutor` trait, `OfflineTutor`, and `ClaudeTutor` with its
//!   bounded tool loop over the Claude Messages API (decision D4).
//! - `chat` (server only): the Tutor's slash commands, quizzes, proposal cards and command
//!   palette, all answered without the agent.
//! - [`web`]: Leptos pages and server functions; [`app`] is the router and app shell, and
//!   [`ui`] holds the hand-ported shadcn components.
//!
//! The crate builds twice: with the `ssr` feature as the axum server, and with the `hydrate`
//! feature as the WASM bundle that hydrates the server-rendered pages.

#[cfg(feature = "ssr")]
pub mod agent;
pub mod app;
#[cfg(feature = "ssr")]
pub mod chat;
#[cfg(feature = "ssr")]
pub mod db;
pub mod gap;
pub mod graph;
pub mod path;
pub mod profile;
pub mod progress;
pub mod transfer;
pub mod ui;
pub mod web;

pub use gap::PlanError;
pub use graph::GraphError;

/// The WASM entry point: hydrates the server-rendered page.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(app::App);
}
