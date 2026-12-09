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
    let state = match agent()? {
        Some(tutor) => AppState::with_tutor(db, Arc::new(graph), tutor, options),
        None => {
            println!("skillpath: offline mode");
            AppState::new(db, Arc::new(graph), false, options)
        }
    };
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Listening on http://localhost:{}", address.port());
    axum::serve(listener, router(state)).await?;
    Ok(())
}

/// The agent tutor: over the Messages API when `ANTHROPIC_API_KEY` is set, over the Claude
/// Code CLI when `AGENT_BACKEND=claude-cli` is set with no key, or over no model when only a
/// known `AGENT_FAULT` is set; `None` for offline mode. INV-3: the key is read once, here, and
/// handed to the HTTP client; it is never printed, stored or rendered.
#[cfg(feature = "ssr")]
fn agent() -> Result<Option<std::sync::Arc<dyn skillpath::agent::Tutor>>, Box<dyn std::error::Error>>
{
    use std::sync::Arc;

    use skillpath::agent::claude::{ClaudeTutor, Fault, TURN_BUDGET};
    use skillpath::agent::cli::{CLI_BACKEND, CLI_ROUND_TIMEOUT, CLI_TURN_BUDGET, CliModel};
    use skillpath::agent::model::{ApiKey, HttpModel, MODEL_ID, Model, NoModel};

    let key = std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .and_then(ApiKey::new);
    let fault = match std::env::var("AGENT_FAULT") {
        Ok(value) if !value.trim().is_empty() => {
            let fault = Fault::parse(&value);
            if fault.is_none() {
                println!("skillpath: AGENT_FAULT is not timeout or badjson; ignored");
            }
            fault
        }
        _ => None,
    };
    let cli = match std::env::var("AGENT_BACKEND") {
        Ok(value) if !value.trim().is_empty() => {
            let cli = value.trim().eq_ignore_ascii_case("claude-cli");
            if !cli {
                println!("skillpath: AGENT_BACKEND is not claude-cli; ignored");
            } else if key.is_some() {
                println!("skillpath: AGENT_BACKEND ignored, an API key is set");
            }
            cli
        }
        _ => false,
    };
    let cli = cli && key.is_none();
    let tutor = match key {
        Some(key) => {
            let model: Arc<dyn Model> = Arc::new(HttpModel::new(key, TURN_BUDGET)?);
            ClaudeTutor::new(model, fault)
        }
        None if cli => ClaudeTutor::new(Arc::new(CliModel::from_env()), fault)
            .with_budget(CLI_TURN_BUDGET, CLI_ROUND_TIMEOUT)
            .with_backend(CLI_BACKEND),
        None if fault.is_some() => ClaudeTutor::new(Arc::new(NoModel), fault),
        None => return Ok(None),
    };
    match fault {
        Some(Fault::Timeout) => {
            println!("skillpath: agent fault injected: timeout (no model calls are made)")
        }
        Some(Fault::BadJson) => {
            println!("skillpath: agent fault injected: badjson (no model calls are made)")
        }
        None if cli => println!("skillpath: agent on ({CLI_BACKEND})"),
        None => println!("skillpath: agent on ({MODEL_ID})"),
    }
    Ok(Some(Arc::new(tutor)))
}

#[cfg(not(feature = "ssr"))]
fn main() {
    // The WASM bundle has no binary entry point; see `hydrate` in the library.
}
