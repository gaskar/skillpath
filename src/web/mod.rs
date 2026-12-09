//! The web adapter: Leptos pages and server functions (decision D1).
//!
//! Every state change is a server function behind an `ActionForm`. With JavaScript off the
//! form posts as a plain form and the server function answers with a redirect to a page
//! that shows the change; with JavaScript on the same form posts through the hydrated client.
//! Flash alerts travel as codes in the query string and are rendered from fixed maps.

pub mod chat;
pub mod check;
pub mod gaps;
pub mod home;
pub mod path;
pub mod profile;
pub mod versions;

use serde::{Deserialize, Serialize};

use crate::transfer::GapKind;

/// The cookie that holds the selected profile id.
pub const PROFILE_COOKIE: &str = "profile";

/// A flash alert, always chosen from a fixed message map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flash {
    pub variant: &'static str,
    pub message: String,
}

impl Flash {
    pub fn success(message: impl Into<String>) -> Flash {
        Flash {
            variant: "success",
            message: message.into(),
        }
    }

    pub fn error(message: &'static str) -> Flash {
        Flash {
            variant: "destructive",
            message: message.to_string(),
        }
    }
}

/// Parses a `created=N` flash value into "Path vN created.".
pub fn created_alert(value: Option<&str>) -> Option<Flash> {
    value
        .and_then(|v| v.parse::<u32>().ok())
        .map(|n| Flash::success(format!("Path v{n} created.")))
}

/// Where a note or grade came from. Every generated block carries a `source:` badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// The skill graph and the transfer table (the offline tutor).
    Graph,
    /// The LLM agent.
    Agent,
    /// A cached agent answer.
    Cache,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Graph => "graph",
            Source::Agent => "agent",
            Source::Cache => "cache",
        }
    }

    pub fn parse(text: &str) -> Option<Source> {
        match text {
            "graph" => Some(Source::Graph),
            "agent" => Some(Source::Agent),
            "cache" => Some(Source::Cache),
            _ => None,
        }
    }
}

/// Why an agent answer is not shown. The copy is fixed here; agent text never reaches an
/// alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "NoticeWire")]
pub enum Notice {
    /// The agent did not answer within the active backend's turn budget of `secs` seconds.
    Timeout { secs: u64 },
    /// Rate limited or an upstream failure, with no cached answer.
    Offline,
    /// The reply was malformed, even after one repair call.
    CouldNotRead,
    /// The request was out of scope and the agent declined it (decision D8).
    OutOfScope,
}

/// The fixed notice for an out-of-scope request (decision D8). Agent text never replaces it.
pub const SCOPE_NOTICE: &str = "I can only help with your Rust learning path.";

/// The turn budget a timeout notice stored before the budget was recorded stands for: the
/// Messages API backend's 20 s.
const LEGACY_TIMEOUT_SECS: u64 = 20;

/// How a [`Notice`] is read back: the current shape, or the bare `"Timeout"` that chat rows
/// stored before the notice carried its budget.
#[derive(Deserialize)]
#[serde(untagged)]
enum NoticeWire {
    Current(NoticeCurrent),
    Legacy(NoticeLegacy),
}

#[derive(Deserialize)]
enum NoticeCurrent {
    Timeout { secs: u64 },
    Offline,
    CouldNotRead,
    OutOfScope,
}

#[derive(Deserialize)]
enum NoticeLegacy {
    Timeout,
}

impl From<NoticeWire> for Notice {
    fn from(wire: NoticeWire) -> Notice {
        match wire {
            NoticeWire::Current(NoticeCurrent::Timeout { secs }) => Notice::Timeout { secs },
            NoticeWire::Current(NoticeCurrent::Offline) => Notice::Offline,
            NoticeWire::Current(NoticeCurrent::CouldNotRead) => Notice::CouldNotRead,
            NoticeWire::Current(NoticeCurrent::OutOfScope) => Notice::OutOfScope,
            NoticeWire::Legacy(NoticeLegacy::Timeout) => Notice::Timeout {
                secs: LEGACY_TIMEOUT_SECS,
            },
        }
    }
}

impl Notice {
    /// The timeout notice for a turn budget, shown in whole seconds rounded up.
    pub fn timeout(budget: std::time::Duration) -> Notice {
        Notice::Timeout {
            secs: budget.as_secs() + u64::from(budget.subsec_nanos() > 0),
        }
    }

    pub fn message(self) -> String {
        match self {
            Notice::Timeout { secs } => {
                format!("The agent did not answer in {secs} s. Showing the graph answer instead.")
            }
            Notice::Offline => "Agent offline, showing the graph path.".to_string(),
            Notice::CouldNotRead => {
                "The agent reply could not be read, even after one retry.".to_string()
            }
            Notice::OutOfScope => SCOPE_NOTICE.to_string(),
        }
    }

    /// Timeouts and offline show a warning alert; a bad reply is one plain line (no alert).
    pub fn is_alert(self) -> bool {
        !matches!(self, Notice::CouldNotRead)
    }
}

/// The kind badge label and variant for a step: a transfer concept's kind, or "Skill" for a
/// graph-skill step.
pub fn kind_badge(kind: Option<GapKind>) -> (&'static str, &'static str) {
    match kind {
        Some(GapKind::Transfers) => ("Transfers", "success"),
        Some(GapKind::FalseFriend) => ("False friend", "warning"),
        Some(GapKind::New) => ("New", "info"),
        None => ("Skill", "outline"),
    }
}

/// One entry in the sidebar's profile switcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitcherEntry {
    pub id: i64,
    pub name: String,
    pub selected: bool,
}

/// What the page shell (sidebar and top bar) shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellData {
    pub profiles: Vec<SwitcherEntry>,
    pub name: String,
    pub initial: String,
    pub goal: String,
    pub version: u32,
    pub gap_count: usize,
    pub agent_on: bool,
    /// The agent is on but not answering (its last call failed, or a fault is injected).
    pub agent_offline: bool,
    /// The model backend the agent runs on, such as "Claude Code CLI".
    pub agent_backend: Option<String>,
}

/// The mode text while the agent answers: "Agent online, <backend>".
pub fn agent_online(backend: Option<&str>) -> String {
    match backend {
        Some(name) if !name.is_empty() => format!("Agent online, {name}"),
        _ => "Agent online".to_string(),
    }
}

/// The shell data for the selected profile.
#[leptos::server(prefix = "/api", endpoint = "shell")]
pub async fn get_shell() -> Result<ShellData, leptos::prelude::ServerFnError> {
    async {
        let state = server::state()?;
        let sel = server::selected(&state).await?;
        Ok(server::shell_data(&state, &sel))
    }
    .await
    .map_err(server::internal)
}

#[cfg(feature = "ssr")]
pub use server::{AppError, AppState, Commit, Stash, commit_version, goal_label, router};

#[cfg(feature = "ssr")]
pub mod server {
    //! Server-only parts: state, the selected-profile cookie, errors and the router.

    use std::collections::VecDeque;
    use std::collections::hash_map::RandomState;
    use std::future::Future;
    use std::hash::{BuildHasher, Hasher};
    use std::pin::Pin;
    use std::sync::{Arc, Mutex, OnceLock};

    use axum::Router;
    use axum::extract::FromRef;
    use axum::http::{HeaderValue, header};
    use axum_extra::extract::CookieJar;
    use axum_extra::extract::cookie::{Cookie, SameSite};
    use leptos::config::LeptosOptions;
    use leptos::prelude::*;
    use leptos_axum::{AxumRouteListing, LeptosRoutes, ResponseOptions, generate_route_list};
    use thiserror::Error;

    use super::{PROFILE_COOKIE, ShellData, SwitcherEntry};
    use crate::agent::{AgentStatus, Tutor, TutorContext};
    use crate::app::{App, shell};
    use crate::db::{Db, DbError, ProfileId, ProfileSummary};
    use crate::gap::PlanError;
    use crate::graph::SkillGraph;
    use crate::path::{PathEdit, PathHistory, PathVersion};
    use crate::profile::{Goal, Profile};

    /// How many rejected forms the stash keeps before dropping the oldest.
    const STASH_SIZE: usize = 64;

    /// Rejected profile forms, kept briefly so a plain-form redirect can show the entered
    /// values and field errors. Keyed by an opaque id carried in the query string.
    #[derive(Clone, Default)]
    pub struct Stash {
        entries: Arc<Mutex<VecDeque<(u64, StashedForm)>>>,
        keys: RandomState,
    }

    /// A rejected form: which page it came from, the profile an edit form was posted for
    /// (`None` for a new-profile form), and the raw posted pairs.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StashedForm {
        pub is_new: bool,
        pub profile: Option<ProfileId>,
        pub pairs: Vec<(String, String)>,
    }

    impl Stash {
        /// Stores a rejected form and returns its opaque id.
        pub fn put(&self, form: StashedForm) -> u64 {
            let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            let mut hasher = self.keys.build_hasher();
            hasher.write_usize(entries.len());
            hasher.write_u64(entries.back().map_or(0, |(id, _)| *id));
            let id = hasher.finish();
            if entries.len() >= STASH_SIZE {
                entries.pop_front();
            }
            entries.push_back((id, form));
            id
        }

        /// The rejected form with this id, if it is still kept.
        pub fn get(&self, id: u64) -> Option<StashedForm> {
            let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            entries
                .iter()
                .find(|(key, _)| *key == id)
                .map(|(_, form)| form.clone())
        }
    }

    /// Shared state for every server function and page.
    #[derive(Clone)]
    pub struct AppState {
        pub db: Db,
        pub graph: Arc<SkillGraph>,
        /// Whether an agent tutor runs (a key, `AGENT_BACKEND=claude-cli` or an `AGENT_FAULT` at
        /// startup). The key itself lives only in the tutor's HTTP client.
        pub agent_on: bool,
        /// The tutor's backend name for the mode text; `None` with no agent.
        pub agent_backend: Option<String>,
        pub leptos_options: LeptosOptions,
        pub stash: Stash,
        /// Every note and grade comes through this trait (decision D4).
        pub tutor: Arc<dyn Tutor>,
        /// Chat messages being answered and proposals being accepted (negated ids), so one
        /// is never worked on twice at once.
        pub running: Arc<std::sync::Mutex<std::collections::HashSet<i64>>>,
    }

    impl AppState {
        /// The state with [`crate::agent::OfflineTutor`]; `agent_on` only sets the mode chip.
        pub fn new(
            db: Db,
            graph: Arc<SkillGraph>,
            agent_on: bool,
            leptos_options: LeptosOptions,
        ) -> AppState {
            AppState {
                db,
                graph,
                agent_on,
                agent_backend: None,
                leptos_options,
                stash: Stash::default(),
                tutor: Arc::new(crate::agent::OfflineTutor),
                running: Arc::default(),
            }
        }

        /// The state with any tutor; the agent counts as on unless the tutor is off.
        pub fn with_tutor(
            db: Db,
            graph: Arc<SkillGraph>,
            tutor: Arc<dyn Tutor>,
            leptos_options: LeptosOptions,
        ) -> AppState {
            AppState {
                db,
                graph,
                agent_on: tutor.status() != AgentStatus::Off,
                agent_backend: tutor.backend().map(str::to_string),
                leptos_options,
                stash: Stash::default(),
                tutor,
                running: Arc::default(),
            }
        }
    }

    impl FromRef<AppState> for LeptosOptions {
        fn from_ref(state: &AppState) -> LeptosOptions {
            state.leptos_options.clone()
        }
    }

    /// The Leptos pages, their server functions and the static files under the site root.
    pub fn router(state: AppState) -> Router {
        // The route list is generated once per process: generating it renders the app in a
        // special mode, which must not overlap with page renders on the same thread.
        static ROUTES: OnceLock<Vec<AxumRouteListing>> = OnceLock::new();
        let routes = ROUTES.get_or_init(|| generate_route_list(App)).clone();
        let options = state.leptos_options.clone();
        Router::new()
            .route(
                "/chat/stream/{msg}",
                axum::routing::get(super::chat::server::stream_reply),
            )
            .leptos_routes(&state, routes, move || shell(options.clone()))
            .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
            .with_state(state)
    }

    /// An internal failure. Logged on the server; the client only sees a generic message.
    #[derive(Debug, Error)]
    pub enum AppError {
        #[error(transparent)]
        Db(#[from] DbError),
        #[error("planner error: {0}")]
        Plan(#[from] PlanError),
        #[error("request error: {0}")]
        Request(String),
        #[error("there are no profiles")]
        NoProfile,
    }

    /// Logs an internal failure and hands the client a message with no detail.
    pub fn internal(err: AppError) -> ServerFnError {
        eprintln!("skillpath: internal error: {err}");
        ServerFnError::new("Something went wrong on the server.")
    }

    /// Ends a form action: redirects to the page it chose or, on an internal failure,
    /// logs it and redirects to `page` with the `server` error code, so the failure
    /// shows as an alert with JavaScript off and on.
    pub fn finish_action(
        result: Result<String, AppError>,
        page: &str,
    ) -> Result<(), ServerFnError> {
        let to = result.unwrap_or_else(|err| {
            eprintln!("skillpath: internal error: {err}");
            format!("{page}?error=server")
        });
        leptos_axum::redirect(&to);
        Ok(())
    }

    /// The app state from the server function or render context.
    pub fn state() -> Result<AppState, AppError> {
        use_context::<AppState>().ok_or_else(|| AppError::Request("no app state".into()))
    }

    /// The selected profile, its path history and the switcher list.
    pub struct Selected {
        pub id: ProfileId,
        pub profile: Profile,
        pub history: PathHistory,
        pub profiles: Vec<ProfileSummary>,
    }

    /// The profile named by the cookie, or the lowest id when the cookie is missing or unknown.
    pub async fn selected(state: &AppState) -> Result<Selected, AppError> {
        let jar: CookieJar = leptos_axum::extract()
            .await
            .map_err(|e| AppError::Request(e.to_string()))?;
        selected_from(state, &jar).await
    }

    /// The profile named by the `profile` cookie in `jar`, as [`selected`] picks it.
    pub async fn selected_from(state: &AppState, jar: &CookieJar) -> Result<Selected, AppError> {
        let profiles = state.db.list_profiles().await?;
        let wanted = jar
            .get(PROFILE_COOKIE)
            .and_then(|c| c.value().parse::<ProfileId>().ok());
        let id = wanted
            .filter(|id| profiles.iter().any(|p| p.id == *id))
            .or_else(|| profiles.first().map(|p| p.id))
            .ok_or(AppError::NoProfile)?;
        let (profile, history) = state
            .db
            .load_profile(&state.graph, id)
            .await?
            .ok_or(AppError::NoProfile)?;
        Ok(Selected {
            id,
            profile,
            history,
            profiles,
        })
    }

    /// The stored path history of a profile, read again after a version conflict.
    pub async fn reload_history(state: &AppState, id: ProfileId) -> Result<PathHistory, AppError> {
        state
            .db
            .load_profile(&state.graph, id)
            .await?
            .map(|(_, history)| history)
            .ok_or(AppError::NoProfile)
    }

    /// Sets the `profile` cookie on the response.
    pub fn set_profile_cookie(id: ProfileId) {
        let cookie = Cookie::build((PROFILE_COOKIE, id.to_string()))
            .path("/")
            .http_only(true)
            .same_site(SameSite::Lax)
            .build();
        if let (Some(res), Ok(value)) = (
            use_context::<ResponseOptions>(),
            HeaderValue::from_str(&cookie.to_string()),
        ) {
            res.append_header(header::SET_COOKIE, value);
        }
    }

    /// "Stack: Rust", "Role: Backend developer", "Project: axum API".
    pub fn goal_label(graph: &SkillGraph, goal: &Goal) -> String {
        match goal {
            Goal::Role(text) => format!("Role: {text}"),
            Goal::Project(text) => format!("Project: {text}"),
            Goal::Stack(id) => format!("Stack: {}", graph.name(*id)),
        }
    }

    pub fn shell_data(state: &AppState, sel: &Selected) -> ShellData {
        let current = sel.history.current();
        ShellData {
            profiles: sel
                .profiles
                .iter()
                .map(|p| SwitcherEntry {
                    id: p.id,
                    name: p.name.clone(),
                    selected: p.id == sel.id,
                })
                .collect(),
            name: sel.profile.name.clone(),
            initial: sel
                .profile
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect())
                .unwrap_or_default(),
            goal: goal_label(&state.graph, &sel.profile.goal),
            version: current.number,
            gap_count: current.gaps.len(),
            agent_on: state.agent_on,
            agent_offline: state.tutor.status() == AgentStatus::Offline,
            agent_backend: state.agent_backend.clone(),
        }
    }

    /// What the tutor may read about the selected profile, built once per request.
    pub fn tutor_context(
        state: &AppState,
        sel: &Selected,
        answers: Vec<crate::db::Answer>,
    ) -> TutorContext {
        TutorContext {
            profile_id: sel.id,
            profile: sel.profile.clone(),
            history: sel.history.clone(),
            answers,
            graph: state.graph.clone(),
        }
    }

    /// The outcome of appending a path version.
    #[derive(Debug)]
    pub enum Commit {
        /// The version with this number was stored.
        Created(u32),
        /// The edit does not apply to the current path.
        Rejected(PlanError),
        /// Another save took the version number twice in a row.
        Conflict,
    }

    pub fn is_unique_violation(err: &DbError) -> bool {
        matches!(err, DbError::Sqlx(sqlx::Error::Database(e)) if e.is_unique_violation())
    }

    /// A boxed future returned by the `reload` and `store` steps of [`commit_version`].
    pub type Step<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

    /// Applies `edit` to `history` and stores the new version with `store`. When another
    /// save took that version number, reloads the history and tries once more with the next
    /// number; a second conflict is reported as [`Commit::Conflict`], never as an error page.
    pub async fn commit_version<'a>(
        graph: &SkillGraph,
        profile: &Profile,
        history: PathHistory,
        edit: &PathEdit,
        reload: impl FnOnce() -> Step<'a, PathHistory, AppError>,
        store: impl Fn(PathVersion) -> Step<'a, (), DbError>,
    ) -> Result<Commit, AppError> {
        let mut history = history;
        let first = match history.apply(graph, profile, edit) {
            Ok(version) => version.clone(),
            Err(err) => return Ok(Commit::Rejected(err)),
        };
        let number = first.number;
        match store(first).await {
            Ok(()) => return Ok(Commit::Created(number)),
            Err(err) if is_unique_violation(&err) => {}
            Err(err) => return Err(err.into()),
        }
        let mut history = reload().await?;
        let second = match history.apply(graph, profile, edit) {
            Ok(version) => version.clone(),
            Err(err) => return Ok(Commit::Rejected(err)),
        };
        let number = second.number;
        match store(second).await {
            Ok(()) => Ok(Commit::Created(number)),
            Err(err) if is_unique_violation(&err) => Ok(Commit::Conflict),
            Err(err) => Err(err.into()),
        }
    }
}
