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
//! - [`db`]: SQLite storage for profiles and append-only path versions.
//! - [`web`]: the axum routes and askama pages.

pub mod db;
pub mod gap;
pub mod graph;
pub mod path;
pub mod profile;
pub mod progress;
pub mod transfer;
pub mod web;

pub use gap::PlanError;
pub use graph::GraphError;
