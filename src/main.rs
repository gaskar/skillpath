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

/// The agent tutor, when `ANTHROPIC_API_KEY` or a known `AGENT_FAULT` is set; `None` for
/// offline mode. INV-3: the key is read once, here, and handed to the HTTP client; it is never
/// printed, stored or rendered.
#[cfg(feature = "ssr")]
fn agent() -> Result<Option<std::sync::Arc<dyn skillpath::agent::Tutor>>, Box<dyn std::error::Error>>
{
    use std::sync::Arc;

    use skillpath::agent::claude::{ClaudeTutor, Fault, TURN_BUDGET};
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
    let model: Arc<dyn Model> = match key {
        Some(key) => Arc::new(HttpModel::new(key, TURN_BUDGET)?),
        None if fault.is_some() => Arc::new(NoModel),
        None => return Ok(None),
    };
    match fault {
        Some(Fault::Timeout) => {
            println!("skillpath: agent fault injected: timeout (no API calls are made)")
        }
        Some(Fault::BadJson) => {
            println!("skillpath: agent fault injected: badjson (no API calls are made)")
        }
        None => println!("skillpath: agent on ({MODEL_ID})"),
    }
    Ok(Some(Arc::new(ClaudeTutor::new(model, fault))))
}

#[cfg(not(feature = "ssr"))]
fn main() {
    // The WASM bundle has no binary entry point; see `hydrate` in the library.
}
