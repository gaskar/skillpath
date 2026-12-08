//! The skillpath server: loads the skill graph, opens the SQLite database and serves the
//! Leptos app on port 3000. Built by `cargo leptos` with the `ssr` feature.

#[cfg(feature = "ssr")]
const DATABASE_URL: &str = "sqlite://skillpath.db?mode=rwc";

#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("skillpath: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "ssr")]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::Arc;

    use skillpath::db::Db;
    use skillpath::graph::SkillGraph;
    use skillpath::web::{AppState, router};

    let conf = leptos::config::get_configuration(Some("Cargo.toml"))?;
    let options = conf.leptos_options;
    let address = options.site_addr;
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
    let state = AppState::new(db, Arc::new(graph), agent_on, options);
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Listening on http://localhost:{}", address.port());
    axum::serve(listener, router(state)).await?;
    Ok(())
}

#[cfg(not(feature = "ssr"))]
fn main() {
    // The WASM bundle has no binary entry point; see `hydrate` in the library.
}
