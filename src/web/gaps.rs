//! `/gaps`, `/gaps/add` and `/gaps/remove`.

use std::collections::{BTreeSet, HashMap};

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::CookieJar;

use super::{Alert, AppError, AppState, Shell, created_alert, goal_label, render, selected};
use crate::gap::{Gap, HeadStart, PlanError, covered_by, goal_node, head_start};
use crate::graph::{SkillGraph, SkillId};
use crate::path::PathEdit;
use crate::profile::Profile;
use crate::transfer::{self, GapKind};

/// Parses a gap form value, `skill:<id>` or `concept:<key>`, checked against the graph
/// and the transfer table.
pub fn parse_gap(graph: &SkillGraph, value: &str) -> Option<Gap> {
    let value = value.trim();
    if let Some(id) = value.strip_prefix("skill:") {
        let id = SkillId(id.parse().ok()?);
        return graph.contains(id).then_some(Gap::Skill(id));
    }
    let key = value.strip_prefix("concept:")?;
    Gap::concept(key).ok()
}

/// The fixed error-code map for gap edits. Codes, never text, travel in the URL.
fn error_alert(code: &str) -> Option<Alert> {
    let message = match code {
        "unknown" => "That gap is not in the skill graph or the transfer table.",
        "present" => "That gap is already on your path. No version was created.",
        "missing" => "That gap is not on your path. No version was created.",
        _ => return None,
    };
    Some(Alert::error(message))
}

/// One row of the gap table.
pub struct GapRow {
    pub value: String,
    pub title: String,
    pub kind: &'static str,
    pub kind_variant: &'static str,
    /// The known skill that already covers this concept, if any.
    pub covered_by: Option<String>,
}

/// One `<option>` of the add-gap select.
pub struct GapOption {
    pub value: String,
    pub label: String,
}

#[derive(Template)]
#[template(path = "gaps.html")]
pub struct GapsPage {
    pub shell: Shell,
    pub goal: String,
    pub head_start: HeadStart,
    pub covered: Vec<String>,
    pub covered_from: String,
    pub rows: Vec<GapRow>,
    pub concept_options: Vec<GapOption>,
    pub skill_options: Vec<GapOption>,
    pub alert: Option<Alert>,
}

fn kind_badge(kind: Option<GapKind>) -> (&'static str, &'static str) {
    match kind {
        Some(GapKind::Transfers) => ("Transfers", "success"),
        Some(GapKind::FalseFriend) => ("False friend", "warning"),
        Some(GapKind::New) => ("New", "info"),
        None => ("Skill", "outline"),
    }
}

/// Covered concept titles (or known goal-chain skills) and the skills they come from.
fn covered(graph: &SkillGraph, profile: &Profile) -> Result<(Vec<String>, String), PlanError> {
    let Some(node) = goal_node(graph, &profile.goal)? else {
        return Ok((Vec::new(), String::new()));
    };
    let mut from = BTreeSet::new();
    let titles = if node == SkillId::RUST {
        transfer::TABLE
            .iter()
            .filter_map(|c| {
                let anchor = covered_by(c, profile)?;
                from.insert(anchor);
                Some(c.title.to_string())
            })
            .collect()
    } else {
        let mut chain = graph.ancestors(node);
        chain.reverse();
        chain.push(node);
        chain
            .into_iter()
            .filter(|id| profile.knows(*id))
            .map(|id| {
                from.insert(id);
                graph.name(id)
            })
            .collect()
    };
    let names: Vec<String> = from
        .into_iter()
        .map(|id| match profile.level_of(id) {
            Some(level) => format!("{} (level {})", graph.name(id), level.get()),
            None => graph.name(id),
        })
        .collect();
    let covered_from = match names.as_slice() {
        [] => String::new(),
        [one] => format!("From {one}."),
        [rest @ .., last] => format!("From {} and {last}.", rest.join(", ")),
    };
    Ok((titles, covered_from))
}

/// `GET /gaps`.
pub async fn show(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(flash): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let sel = selected(&state, &jar).await?;
    let graph = &state.graph;
    let current = sel.history.current();
    let rows = current
        .steps
        .iter()
        .map(|step| {
            let (kind, kind_variant) = kind_badge(step.kind());
            GapRow {
                value: step.gap.to_string(),
                title: step.title.clone(),
                kind,
                kind_variant,
                covered_by: step
                    .concept
                    .and_then(|c| covered_by(c, &sel.profile))
                    .map(|id| graph.name(id)),
            }
        })
        .collect();
    let concept_options = transfer::TABLE
        .iter()
        .filter(|c| !current.gaps.contains(&Gap::Concept(c.key)))
        .map(|c| GapOption {
            value: Gap::Concept(c.key).to_string(),
            label: c.title.to_string(),
        })
        .collect();
    let mut skill_options: Vec<GapOption> = graph
        .skills()
        .filter(|s| !current.gaps.contains(&Gap::Skill(s.id)))
        .map(|s| GapOption {
            value: Gap::Skill(s.id).to_string(),
            label: s.name.clone(),
        })
        .collect();
    skill_options.sort_by_key(|o| o.label.to_lowercase());

    let alert = created_alert(flash.get("created"))
        .or_else(|| flash.get("error").and_then(|code| error_alert(code)));
    let (covered, covered_from) = covered(graph, &sel.profile)?;
    let page = GapsPage {
        goal: goal_label(graph, &sel.profile.goal),
        head_start: head_start(graph, &sel.profile)?,
        covered,
        covered_from,
        rows,
        concept_options,
        skill_options,
        alert,
        shell: Shell::new(&state, &sel, "gaps", "Gaps"),
    };
    render(StatusCode::OK, &page)
}

/// Applies a gap edit, appends the new version, and redirects with a flash code.
async fn edit_gaps(
    state: &AppState,
    jar: &CookieJar,
    value: Option<&String>,
    edit: fn(Gap) -> PathEdit,
) -> Result<Response, AppError> {
    let sel = selected(state, jar).await?;
    let Some(gap) = value.and_then(|v| parse_gap(&state.graph, v)) else {
        return Ok(Redirect::to("/gaps?error=unknown").into_response());
    };
    let mut history = sel.history;
    let code = match history.apply(&state.graph, &sel.profile, &edit(gap)) {
        Ok(version) => {
            state.db.append_version(sel.id, version).await?;
            return Ok(Redirect::to(&format!("/gaps?created={}", version.number)).into_response());
        }
        Err(PlanError::GapAlreadyPresent(_)) => "present",
        Err(PlanError::GapNotPresent(_)) => "missing",
        Err(PlanError::UnknownSkill(_) | PlanError::UnknownConcept(_)) => "unknown",
        Err(err) => return Err(err.into()),
    };
    Ok(Redirect::to(&format!("/gaps?error={code}")).into_response())
}

/// `POST /gaps/add`.
pub async fn add(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(fields): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    edit_gaps(&state, &jar, fields.get("gap"), PathEdit::AddGap).await
}

/// `POST /gaps/remove`.
pub async fn remove(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(fields): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    edit_gaps(&state, &jar, fields.get("gap"), PathEdit::RemoveGap).await
}
