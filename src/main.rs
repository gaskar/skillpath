//! The skillpath server: loads the skill graph, opens the SQLite database and serves the
//! web UI on port 3000.

use std::process::ExitCode;
use std::sync::Arc;

use skillpath::db::Db;
use skillpath::graph::SkillGraph;
use skillpath::web::{AppState, router};

const DATABASE_URL: &str = "sqlite://skillpath.db?mode=rwc";
const ADDRESS: &str = "0.0.0.0:3000";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("skillpath: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let graph = SkillGraph::load("skills.json")?;
    let db = Db::open(DATABASE_URL, &graph).await?;
    // INV-3: the key is only checked for presence. Its value is never kept.
    let agent_on = std::env::var_os("ANTHROPIC_API_KEY").is_some_and(|v| !v.is_empty());
    println!(
        "{}",
        if agent_on {
            "skillpath: agent key found"
        } else {
            "skillpath: offline mode"
        }
    );
    let state = AppState {
        db,
        graph: Arc::new(graph),
        agent_on,
    };
    let listener = tokio::net::TcpListener::bind(ADDRESS).await?;
    println!("Listening on http://localhost:3000");
    axum::serve(listener, router(state)).await?;
    Ok(())
}
