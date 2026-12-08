//! The web adapter: axum routes rendering askama templates (decision D1).
//!
//! Every action is a plain form post answered with `303 See Other` to a `GET`, so the app
//! works with JavaScript off. A validation failure re-renders the form with status 422.

mod gaps;
mod profile;

use std::sync::Arc;

use askama::Template;
use axum::Router;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use thiserror::Error;
use tower_http::services::ServeDir;

use crate::db::{Db, DbError, ProfileId, ProfileSummary};
use crate::gap::PlanError;
use crate::graph::SkillGraph;
use crate::path::PathHistory;
use crate::profile::{Goal, Profile};

/// The cookie that holds the selected profile id.
pub const PROFILE_COOKIE: &str = "profile";

/// Shared state for every handler.
#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub graph: Arc<SkillGraph>,
    /// Whether `ANTHROPIC_API_KEY` was present at startup. The key itself is never kept.
    pub agent_on: bool,
}

/// All routes, plus `/static` served from the `static/` directory.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { Redirect::to("/profile") }))
        .route("/profile", get(profile::show).post(profile::save))
        .route("/profile/new", get(profile::new_form))
        .route("/profiles", post(profile::create))
        .route("/profile/select", post(profile::select))
        .route("/gaps", get(gaps::show))
        .route("/gaps/add", post(gaps::add))
        .route("/gaps/remove", post(gaps::remove))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state)
}

/// An internal failure. Rendered as a plain 500 page that names no detail.
#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("planner error: {0}")]
    Plan(#[from] PlanError),
    #[error("template error: {0}")]
    Render(#[from] askama::Error),
    #[error("there are no profiles")]
    NoProfile,
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        eprintln!("skillpath: internal error: {self}");
        let body = ErrorPage.render().unwrap_or_else(|_| {
            "<!DOCTYPE html><title>Server error</title><p>Something went wrong on the server.</p>"
                .to_string()
        });
        (StatusCode::INTERNAL_SERVER_ERROR, Html(body)).into_response()
    }
}

/// Renders a template with a status code.
fn render(status: StatusCode, template: &impl Template) -> Result<Response, AppError> {
    Ok((status, Html(template.render()?)).into_response())
}

/// The selected profile, its path history and the switcher list.
struct Selected {
    id: ProfileId,
    profile: Profile,
    history: PathHistory,
    profiles: Vec<ProfileSummary>,
}

/// The profile named by the cookie, or the lowest id when the cookie is missing or unknown.
async fn selected(state: &AppState, jar: &CookieJar) -> Result<Selected, AppError> {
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

fn profile_cookie(id: ProfileId) -> Cookie<'static> {
    Cookie::build((PROFILE_COOKIE, id.to_string()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .build()
}

/// "Stack: Rust", "Role: Backend developer", "Project: axum API".
pub fn goal_label(graph: &SkillGraph, goal: &Goal) -> String {
    match goal {
        Goal::Role(text) => format!("Role: {text}"),
        Goal::Project(text) => format!("Project: {text}"),
        Goal::Stack(id) => format!("Stack: {}", graph.name(*id)),
    }
}

/// One entry in the sidebar's profile switcher.
pub struct SwitcherEntry {
    pub id: ProfileId,
    pub name: String,
    pub selected: bool,
}

/// What the page shell (sidebar and top bar) shows.
pub struct Shell {
    pub nav: &'static str,
    pub title: &'static str,
    pub profiles: Vec<SwitcherEntry>,
    pub name: String,
    pub initial: String,
    pub goal: String,
    pub version: u32,
    pub gap_count: usize,
    pub agent_on: bool,
}

impl Shell {
    fn new(state: &AppState, sel: &Selected, nav: &'static str, title: &'static str) -> Shell {
        let current = sel.history.current();
        Shell {
            nav,
            title,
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
        }
    }

    /// The path the switcher returns to.
    pub fn next(&self) -> &'static str {
        if self.nav == "gaps" {
            "/gaps"
        } else {
            "/profile"
        }
    }
}

/// A flash alert, always chosen from a fixed message map.
pub struct Alert {
    pub variant: &'static str,
    pub message: String,
}

impl Alert {
    fn success(message: impl Into<String>) -> Alert {
        Alert {
            variant: "success",
            message: message.into(),
        }
    }

    fn error(message: &'static str) -> Alert {
        Alert {
            variant: "destructive",
            message: message.to_string(),
        }
    }
}

/// Parses a `created=N` flash value into "Path vN created.".
fn created_alert(value: Option<&String>) -> Option<Alert> {
    value
        .and_then(|v| v.parse::<u32>().ok())
        .map(|n| Alert::success(format!("Path v{n} created.")))
}
