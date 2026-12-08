//! `/profile`, `/profile/new`, `/profiles` and `/profile/select`.

use std::collections::{BTreeMap, HashMap, HashSet};

use askama::Template;
use axum::Form;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::CookieJar;

use super::{Alert, AppError, AppState, Shell, created_alert, profile_cookie, render, selected};
use crate::db::ProfileId;
use crate::graph::{SkillGraph, SkillId};
use crate::path::PathEdit;
use crate::profile::{ClaimedSkill, Goal, Level, Profile};

const NAME_MAX: usize = 60;
const NOTE_MAX: usize = 200;
const GOAL_TEXT_MAX: usize = 100;
const YEARS_MAX: u8 = 50;

/// The level buttons, 1 to 5.
pub const LEVELS: [&str; 5] = ["1", "2", "3", "4", "5"];

/// A validation failure on one field. Each maps to one fixed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    NameEmpty,
    NameTooLong,
    Level,
    Years,
    NoteTooLong,
    UnknownSkill,
    DuplicateSkill,
    GoalKind,
    GoalEmpty,
    GoalTooLong,
    UnknownStack,
}

impl FieldError {
    pub fn message(self) -> &'static str {
        match self {
            FieldError::NameEmpty => "Enter a name.",
            FieldError::NameTooLong => "Name must be 60 characters or fewer.",
            FieldError::Level => "Choose a level from 1 to 5.",
            FieldError::Years => "Years must be 0 to 50.",
            FieldError::NoteTooLong => "Keep the note to 200 characters or fewer.",
            FieldError::UnknownSkill => "Choose a skill from the skill graph.",
            FieldError::DuplicateSkill => "This skill is already on your profile.",
            FieldError::GoalKind => "Choose Role, Project or Stack.",
            FieldError::GoalEmpty => "Enter a goal.",
            FieldError::GoalTooLong => "Keep the goal to 100 characters or fewer.",
            FieldError::UnknownStack => "Choose a stack from the skill graph.",
        }
    }
}

/// One skill row as entered, with its field errors.
#[derive(Debug, Clone, Default)]
pub struct SkillRow {
    /// Field name prefix: `s0`, `s1`, ... or `new` for the add row.
    pub prefix: String,
    pub skill: String,
    pub name: String,
    pub level: String,
    pub years: String,
    pub note: String,
    pub remove: bool,
    pub skill_error: Option<&'static str>,
    pub level_error: Option<&'static str>,
    pub years_error: Option<&'static str>,
    pub note_error: Option<&'static str>,
}

impl SkillRow {
    pub fn level_is(&self, n: &str) -> bool {
        self.level == n
    }

    pub fn field(&self, suffix: &str) -> String {
        format!("{}_{suffix}", self.prefix)
    }

    pub fn has_error(&self) -> bool {
        self.skill_error.is_some()
            || self.level_error.is_some()
            || self.years_error.is_some()
            || self.note_error.is_some()
    }

    /// Validates the row into a claimed skill, recording field errors on the row.
    fn validate(
        &mut self,
        graph: &SkillGraph,
        seen: &mut HashSet<SkillId>,
    ) -> Option<ClaimedSkill> {
        let skill = self
            .skill
            .trim()
            .parse::<u32>()
            .ok()
            .map(SkillId)
            .filter(|id| graph.contains(*id));
        match skill {
            None => self.skill_error = Some(FieldError::UnknownSkill.message()),
            Some(id) if !seen.insert(id) => {
                self.skill_error = Some(FieldError::DuplicateSkill.message());
            }
            Some(_) => {}
        }
        let level = self
            .level
            .trim()
            .parse::<u8>()
            .ok()
            .and_then(|l| Level::new(l).ok());
        if level.is_none() {
            self.level_error = Some(FieldError::Level.message());
        }
        let years_text = self.years.trim();
        let years = if years_text.is_empty() {
            Some(0)
        } else {
            years_text.parse::<u8>().ok().filter(|y| *y <= YEARS_MAX)
        };
        if years.is_none() {
            self.years_error = Some(FieldError::Years.message());
        }
        let note = self.note.trim();
        if note.chars().count() > NOTE_MAX {
            self.note_error = Some(FieldError::NoteTooLong.message());
        }
        if self.has_error() {
            return None;
        }
        Some(ClaimedSkill {
            skill: skill?,
            level: level?,
            years: years?,
            note: (!note.is_empty()).then(|| note.to_string()),
        })
    }
}

/// The profile form as entered: kept verbatim so a 422 re-render loses nothing.
#[derive(Debug, Clone, Default)]
pub struct ProfileForm {
    pub name: String,
    pub name_error: Option<&'static str>,
    pub goal_kind: String,
    pub goal_text: String,
    pub goal_skill: String,
    pub goal_error: Option<&'static str>,
    pub rows: Vec<SkillRow>,
    pub new_row: SkillRow,
}

/// Accessible name of the add row's fields.
const NEW_ROW_NAME: &str = "the new skill";

fn new_row() -> SkillRow {
    SkillRow {
        prefix: "new".to_string(),
        name: NEW_ROW_NAME.to_string(),
        level: "3".to_string(),
        ..SkillRow::default()
    }
}

impl ProfileForm {
    /// A form showing the stored profile.
    pub fn from_profile(graph: &SkillGraph, profile: &Profile) -> ProfileForm {
        let (goal_kind, goal_text, goal_skill) = match &profile.goal {
            Goal::Role(text) => ("role", text.clone(), SkillId::RUST),
            Goal::Project(text) => ("project", text.clone(), SkillId::RUST),
            Goal::Stack(id) => ("stack", String::new(), *id),
        };
        ProfileForm {
            name: profile.name.clone(),
            goal_kind: goal_kind.to_string(),
            goal_text,
            goal_skill: goal_skill.to_string(),
            rows: profile
                .skills
                .iter()
                .enumerate()
                .map(|(i, c)| SkillRow {
                    prefix: format!("s{i}"),
                    skill: c.skill.to_string(),
                    name: graph.name(c.skill),
                    level: c.level.get().to_string(),
                    years: c.years.to_string(),
                    note: c.note.clone().unwrap_or_default(),
                    ..SkillRow::default()
                })
                .collect(),
            new_row: new_row(),
            ..ProfileForm::default()
        }
    }

    /// A blank form for a new profile.
    pub fn blank() -> ProfileForm {
        ProfileForm {
            goal_kind: "stack".to_string(),
            goal_skill: SkillId::RUST.to_string(),
            new_row: new_row(),
            ..ProfileForm::default()
        }
    }

    /// Reads the posted fields. Rows are `s{i}_skill`, `s{i}_level`, `s{i}_years`,
    /// `s{i}_note` and `s{i}_remove`; the add row uses the `new_` prefix.
    pub fn parse(graph: &SkillGraph, pairs: Vec<(String, String)>) -> ProfileForm {
        let fields: HashMap<String, String> = pairs.into_iter().collect();
        let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
        let indexes: BTreeMap<usize, ()> = fields
            .keys()
            .filter_map(|k| k.strip_prefix('s')?.strip_suffix("_skill")?.parse().ok())
            .map(|i| (i, ()))
            .collect();
        let row = |prefix: String| {
            let skill = fields
                .get(&format!("{prefix}_skill"))
                .cloned()
                .unwrap_or_default();
            let name = skill
                .trim()
                .parse::<u32>()
                .ok()
                .map(SkillId)
                .filter(|id| graph.contains(*id))
                .map_or_else(|| "Unknown skill".to_string(), |id| graph.name(id));
            SkillRow {
                level: get(&format!("{prefix}_level")),
                years: get(&format!("{prefix}_years")),
                note: get(&format!("{prefix}_note")),
                remove: fields.contains_key(&format!("{prefix}_remove")),
                skill,
                name,
                prefix,
                ..SkillRow::default()
            }
        };
        ProfileForm {
            name: get("name"),
            goal_kind: get("goal_kind"),
            goal_text: get("goal_text"),
            goal_skill: get("goal_skill"),
            rows: indexes.keys().map(|i| row(format!("s{i}"))).collect(),
            new_row: SkillRow {
                name: NEW_ROW_NAME.to_string(),
                ..row("new".to_string())
            },
            ..ProfileForm::default()
        }
    }

    /// Validates every field, recording errors on the form. Returns the profile when valid.
    pub fn validate(&mut self, graph: &SkillGraph) -> Option<Profile> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            self.name_error = Some(FieldError::NameEmpty.message());
        } else if name.chars().count() > NAME_MAX {
            self.name_error = Some(FieldError::NameTooLong.message());
        }

        let goal = match self.parse_goal(graph) {
            Ok(goal) => Some(goal),
            Err(err) => {
                self.goal_error = Some(err.message());
                None
            }
        };

        let mut seen = HashSet::new();
        let mut skills = Vec::new();
        let mut rows_ok = true;
        for row in self.rows.iter_mut().filter(|r| !r.remove) {
            match row.validate(graph, &mut seen) {
                Some(claim) => skills.push(claim),
                None => rows_ok = false,
            }
        }
        if !self.new_row.skill.trim().is_empty() {
            match self.new_row.validate(graph, &mut seen) {
                Some(claim) => skills.push(claim),
                None => rows_ok = false,
            }
        }

        if self.name_error.is_some() || !rows_ok {
            return None;
        }
        Some(Profile {
            name,
            skills,
            goal: goal?,
        })
    }

    fn parse_goal(&self, graph: &SkillGraph) -> Result<Goal, FieldError> {
        let text = self.goal_text.trim();
        let text_goal = || {
            if text.is_empty() {
                Err(FieldError::GoalEmpty)
            } else if text.chars().count() > GOAL_TEXT_MAX {
                Err(FieldError::GoalTooLong)
            } else {
                Ok(text.to_string())
            }
        };
        match self.goal_kind.as_str() {
            "role" => text_goal().map(Goal::Role),
            "project" => text_goal().map(Goal::Project),
            "stack" => self
                .goal_skill
                .trim()
                .parse::<u32>()
                .ok()
                .map(SkillId)
                .filter(|id| graph.contains(*id))
                .map(Goal::Stack)
                .ok_or(FieldError::UnknownStack),
            _ => Err(FieldError::GoalKind),
        }
    }

    pub fn kind_is(&self, kind: &str) -> bool {
        self.goal_kind == kind
    }

    pub fn has_errors(&self) -> bool {
        self.name_error.is_some()
            || self.goal_error.is_some()
            || self.new_row.has_error()
            || self.rows.iter().any(SkillRow::has_error)
    }
}

/// One `<option>` of a skill select.
pub struct SkillOption {
    pub id: String,
    pub name: String,
}

/// Graph skills sorted by name, for the add-skill and stack selects.
fn skill_options(graph: &SkillGraph) -> Vec<SkillOption> {
    let mut skills: Vec<SkillOption> = graph
        .skills()
        .map(|s| SkillOption {
            id: s.id.to_string(),
            name: s.name.clone(),
        })
        .collect();
    skills.sort_by_key(|s| s.name.to_lowercase());
    skills
}

#[derive(Template)]
#[template(path = "profile.html")]
pub struct ProfilePage {
    pub shell: Shell,
    pub form: ProfileForm,
    pub is_new: bool,
    pub action: &'static str,
    pub skills: Vec<SkillOption>,
    pub levels: [&'static str; 5],
    pub alert: Option<Alert>,
}

fn page(
    state: &AppState,
    shell: Shell,
    form: ProfileForm,
    is_new: bool,
    alert: Option<Alert>,
) -> ProfilePage {
    ProfilePage {
        shell,
        form,
        is_new,
        action: if is_new { "/profiles" } else { "/profile" },
        skills: skill_options(&state.graph),
        levels: LEVELS,
        alert,
    }
}

/// `GET /profile`.
pub async fn show(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(flash): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let sel = selected(&state, &jar).await?;
    let alert = if flash.contains_key("new") {
        Some(Alert::success("Profile created with path v1."))
    } else if let Some(created) = created_alert(flash.get("created")) {
        Some(Alert::success(format!(
            "Profile saved. {}",
            created.message
        )))
    } else if flash.contains_key("saved") {
        Some(Alert::success("Profile saved."))
    } else {
        None
    };
    let form = ProfileForm::from_profile(&state.graph, &sel.profile);
    let shell = Shell::new(&state, &sel, "profile", "Profile");
    render(StatusCode::OK, &page(&state, shell, form, false, alert))
}

/// `POST /profile`: saves the selected profile. A changed goal appends a path version.
pub async fn save(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    let sel = selected(&state, &jar).await?;
    let mut form = ProfileForm::parse(&state.graph, pairs);
    let Some(profile) = form.validate(&state.graph) else {
        let shell = Shell::new(&state, &sel, "profile", "Profile");
        return render(
            StatusCode::UNPROCESSABLE_ENTITY,
            &page(&state, shell, form, false, None),
        );
    };
    let mut history = sel.history;
    let version = if profile.goal == sel.profile.goal {
        None
    } else {
        let edit = PathEdit::ChangeGoal(profile.goal.clone());
        Some(history.apply(&state.graph, &profile, &edit)?.clone())
    };
    state
        .db
        .save_profile(sel.id, &profile, version.as_ref())
        .await?;
    let to = match version {
        Some(v) => format!("/profile?saved=1&created={}", v.number),
        None => "/profile?saved=1".to_string(),
    };
    Ok(Redirect::to(&to).into_response())
}

/// `GET /profile/new`.
pub async fn new_form(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let sel = selected(&state, &jar).await?;
    let shell = Shell::new(&state, &sel, "new", "New profile");
    render(
        StatusCode::OK,
        &page(&state, shell, ProfileForm::blank(), true, None),
    )
}

/// `POST /profiles`: stores a new profile with path v1 and selects it.
pub async fn create(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    let mut form = ProfileForm::parse(&state.graph, pairs);
    let Some(profile) = form.validate(&state.graph) else {
        let sel = selected(&state, &jar).await?;
        let shell = Shell::new(&state, &sel, "new", "New profile");
        return render(
            StatusCode::UNPROCESSABLE_ENTITY,
            &page(&state, shell, form, true, None),
        );
    };
    let id = state.db.create_profile(&state.graph, &profile).await?;
    Ok((jar.add(profile_cookie(id)), Redirect::to("/profile?new=1")).into_response())
}

/// `POST /profile/select`: sets the profile cookie when the id exists.
pub async fn select(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(fields): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let next = match fields.get("next").map(String::as_str) {
        Some("/gaps") => "/gaps",
        _ => "/profile",
    };
    let wanted = fields
        .get("profile")
        .and_then(|v| v.trim().parse::<ProfileId>().ok());
    let profiles = state.db.list_profiles().await?;
    let jar = match wanted.filter(|id| profiles.iter().any(|p| p.id == *id)) {
        Some(id) => jar.add(profile_cookie(id)),
        None => jar,
    };
    Ok((jar, Redirect::to(next)).into_response())
}
