//! Thin binary: loads the skill graph and prints a one-line summary.
//! Story 2 replaces this with the axum server.

use std::process::ExitCode;

use skillpath::graph::{SkillGraph, SkillId};
use skillpath::transfer;

fn main() -> ExitCode {
    match SkillGraph::load("skills.json") {
        Ok(graph) => {
            println!(
                "skillpath: {} skills loaded (Rust grafted as id {}), {} transfer concepts",
                graph.len(),
                SkillId::RUST,
                transfer::TABLE.len()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("skillpath: {err}");
            ExitCode::FAILURE
        }
    }
}
