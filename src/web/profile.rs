//! `/profile` and `/profile/new`, with the `save_profile`, `create_profile` and
//! `select_profile` server functions.

use std::collections::HashMap;

use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use serde::{Deserialize, Serialize};

use super::{Flash, created_alert};
use crate::app::{Actions, Nav, Shell};
use crate::ui::{
    Alert, Button, ButtonSize, ButtonVariant, Card, CardHeader, Field, FieldMessage, Icon,
    LinkButton, select_classes,
};

#[cfg(feature = "ssr")]
const NAME_MAX: usize = 60;
#[cfg(feature = "ssr")]
const NOTE_MAX: usize = 200;
#[cfg(feature = "ssr")]
const GOAL_TEXT_MAX: usize = 100;
#[cfg(feature = "ssr")]
const YEARS_MAX: u8 = 50;

/// The level buttons, 1 to 5.
pub const LEVELS: [&str; 5] = ["1", "2", "3", "4", "5"];

/// A validation failure on one field. Each maps to one fixed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRow {
    /// Field name prefix: `s0`, `s1`, ... or `new` for the add row.
    pub prefix: String,
    pub skill: String,
    pub name: String,
    pub level: String,
    pub years: String,
    pub note: String,
    pub remove: bool,
    pub skill_error: Option<FieldError>,
    pub level_error: Option<FieldError>,
    pub years_error: Option<FieldError>,
    pub note_error: Option<FieldError>,
}

impl SkillRow {
    /// The field id, `s0_years`; the posted name is `form[s0_years]`.
    pub fn field(&self, suffix: &str) -> String {
        format!("{}_{suffix}", self.prefix)
    }

    pub fn has_error(&self) -> bool {
        self.skill_error.is_some()
            || self.level_error.is_some()
            || self.years_error.is_some()
            || self.note_error.is_some()
    }
}

/// The profile form as entered: kept verbatim so a rejected save loses nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileForm {
    pub name: String,
    pub name_error: Option<FieldError>,
    pub goal_kind: String,
    pub goal_text: String,
    pub goal_skill: String,
    pub goal_error: Option<FieldError>,
    pub rows: Vec<SkillRow>,
    pub new_row: SkillRow,
}

impl ProfileForm {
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

/// The form's posted name for a field id: `form[name]`.
pub fn posted(field: &str) -> String {
    format!("form[{field}]")
}

#[cfg(feature = "ssr")]
mod validate {
    //! Parsing and validation of the posted profile form (story 2 rules and messages).

    use std::collections::{BTreeMap, HashMap, HashSet};

    use super::{FieldError, GOAL_TEXT_MAX, NAME_MAX, NOTE_MAX, ProfileForm, SkillRow, YEARS_MAX};
    use crate::graph::{SkillGraph, SkillId};
    use crate::profile::{ClaimedSkill, Goal, Level, Profile};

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

    impl SkillRow {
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
                None => self.skill_error = Some(FieldError::UnknownSkill),
                Some(id) if !seen.insert(id) => {
                    self.skill_error = Some(FieldError::DuplicateSkill);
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
                self.level_error = Some(FieldError::Level);
            }
            let years_text = self.years.trim();
            let years = if years_text.is_empty() {
                Some(0)
            } else {
                years_text.parse::<u8>().ok().filter(|y| *y <= YEARS_MAX)
            };
            if years.is_none() {
                self.years_error = Some(FieldError::Years);
            }
            let note = self.note.trim();
            if note.chars().count() > NOTE_MAX {
                self.note_error = Some(FieldError::NoteTooLong);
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
                self.name_error = Some(FieldError::NameEmpty);
            } else if name.chars().count() > NAME_MAX {
                self.name_error = Some(FieldError::NameTooLong);
            }

            let goal = match self.parse_goal(graph) {
                Ok(goal) => Some(goal),
                Err(err) => {
                    self.goal_error = Some(err);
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
    }
}

/// One `<option>` of a skill select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillOption {
    pub id: String,
    pub name: String,
}

/// Everything the profile page renders below the shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePageData {
    pub form: ProfileForm,
    pub skills: Vec<SkillOption>,
}

/// The profile form: the stored profile, a blank form for `/profile/new`, or a rejected
/// form (with its field errors) when `invalid` names a stashed one.
#[leptos::server(prefix = "/api", endpoint = "profile_page")]
pub async fn profile_page(
    is_new: bool,
    invalid: Option<u64>,
) -> Result<ProfilePageData, ServerFnError> {
    use super::server::{AppError, internal, selected, state};
    async {
        let state = state()?;
        let sel = if is_new {
            None
        } else {
            Some(selected(&state).await?)
        };
        // An edit form only comes back for the profile it was posted for.
        let rejected = invalid
            .and_then(|id| state.stash.get(id))
            .filter(|stashed| {
                stashed.is_new == is_new && stashed.profile == sel.as_ref().map(|s| s.id)
            });
        let form = match (rejected, sel) {
            (Some(stashed), _) => {
                let mut form = ProfileForm::parse(&state.graph, stashed.pairs);
                // Re-running validation restores the field errors on the kept values.
                let _profile = form.validate(&state.graph);
                form
            }
            (None, Some(sel)) => ProfileForm::from_profile(&state.graph, &sel.profile),
            (None, None) => ProfileForm::blank(),
        };
        let mut skills: Vec<SkillOption> = state
            .graph
            .skills()
            .map(|s| SkillOption {
                id: s.id.to_string(),
                name: s.name.clone(),
            })
            .collect();
        skills.sort_by_key(|s| s.name.to_lowercase());
        Ok::<_, AppError>(ProfilePageData { form, skills })
    }
    .await
    .map_err(internal)
}

/// Saves the selected profile. A changed goal appends a path version.
#[leptos::server(prefix = "/api", endpoint = "save_profile")]
pub async fn save_profile(
    #[server(default)] form: HashMap<String, String>,
) -> Result<(), ServerFnError> {
    use super::server::{
        AppError, Commit, StashedForm, commit_version, finish_action, reload_history, selected,
        state,
    };
    use crate::path::PathEdit;
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        let pairs: Vec<(String, String)> = form.into_iter().collect();
        let mut parsed = ProfileForm::parse(&state.graph, pairs.clone());
        let Some(profile) = parsed.validate(&state.graph) else {
            let id = state.stash.put(StashedForm {
                is_new: false,
                profile: Some(sel.id),
                pairs,
            });
            return Ok(format!("/profile?invalid={id}"));
        };
        if profile.goal == sel.profile.goal {
            state.db.save_profile(sel.id, &profile, None).await?;
            return Ok("/profile?saved=1".to_string());
        }
        let edit = PathEdit::ChangeGoal(profile.goal.clone());
        let (db, id) = (&state.db, sel.id);
        let outcome = commit_version(
            &state.graph,
            &profile,
            sel.history,
            &edit,
            || Box::pin(reload_history(&state, id)),
            |version| {
                let profile = &profile;
                Box::pin(async move { db.save_profile(id, profile, Some(&version)).await })
            },
        )
        .await?;
        match outcome {
            Commit::Created(n) => Ok(format!("/profile?saved=1&created={n}")),
            Commit::Conflict => Ok("/profile?error=conflict".to_string()),
            Commit::Rejected(err) => Err(AppError::from(err)),
        }
    }
    .await;
    finish_action(result, "/profile")
}

/// Stores a new profile with path v1 and selects it.
#[leptos::server(prefix = "/api", endpoint = "create_profile")]
pub async fn create_profile(
    #[server(default)] form: HashMap<String, String>,
) -> Result<(), ServerFnError> {
    use super::server::{AppError, StashedForm, finish_action, set_profile_cookie, state};
    let result = async {
        let state = state()?;
        let pairs: Vec<(String, String)> = form.into_iter().collect();
        let mut parsed = ProfileForm::parse(&state.graph, pairs.clone());
        let Some(profile) = parsed.validate(&state.graph) else {
            let id = state.stash.put(StashedForm {
                is_new: true,
                profile: None,
                pairs,
            });
            return Ok(format!("/profile/new?invalid={id}"));
        };
        let id = state.db.create_profile(&state.graph, &profile).await?;
        set_profile_cookie(id);
        Ok::<_, AppError>("/profile?new=1".to_string())
    }
    .await;
    finish_action(result, "/profile/new")
}

/// Selects a profile by setting the cookie, when the id exists.
#[leptos::server(prefix = "/api", endpoint = "select_profile")]
pub async fn select_profile(
    #[server(default)] profile: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{AppError, finish_action, set_profile_cookie, state};
    let to = match next.as_str() {
        "/gaps" => "/gaps",
        "/" => "/",
        "/path" => "/path",
        "/path/versions" => "/path/versions",
        _ => "/profile",
    };
    let result = async {
        let state = state()?;
        let wanted = profile.trim().parse::<crate::db::ProfileId>().ok();
        let profiles = state.db.list_profiles().await?;
        if let Some(id) = wanted.filter(|id| profiles.iter().any(|p| p.id == *id)) {
            set_profile_cookie(id);
        }
        Ok::<_, AppError>(to.to_string())
    }
    .await;
    finish_action(result, to)
}

/// The flash alert for the profile page's query string, from a fixed message map.
pub fn profile_flash(query: &HashMap<String, String>) -> Option<Flash> {
    if query.contains_key("new") {
        Some(Flash::success("Profile created with path v1."))
    } else if query.get("error").map(String::as_str) == Some("conflict") {
        Some(Flash::error(
            "Another save created the same path version. Nothing was saved. Try again.",
        ))
    } else if query.get("error").map(String::as_str) == Some("server") {
        Some(Flash::error(
            "Something went wrong on the server. Nothing was saved. Try again.",
        ))
    } else if let Some(created) = created_alert(query.get("created").map(String::as_str)) {
        Some(Flash::success(format!(
            "Profile saved. {}",
            created.message
        )))
    } else if query.contains_key("saved") {
        Some(Flash::success("Profile saved."))
    } else {
        None
    }
}

/// `/profile`.
#[component]
pub fn ProfilePage() -> impl IntoView {
    view! { <ProfileView is_new=false/> }
}

/// `/profile/new`.
#[component]
pub fn NewProfilePage() -> impl IntoView {
    view! { <ProfileView is_new=true/> }
}

#[component]
fn ProfileView(is_new: bool) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let query = use_query_map();
    let invalid = move || query.with(|q| q.get("invalid").and_then(|v| v.parse::<u64>().ok()));
    let data = Resource::new(
        move || (invalid(), actions.version()),
        move |(invalid, _)| profile_page(is_new, invalid),
    );
    let flash = move || {
        let map: HashMap<String, String> = query.with(|q| {
            ["new", "error", "created", "saved"]
                .into_iter()
                .filter_map(|k| q.get(k).map(|v| (k.to_string(), v)))
                .collect()
        });
        profile_flash(&map)
    };
    let (nav, title) = if is_new {
        (Nav::NewProfile, "New profile")
    } else {
        (Nav::Profile, "Profile")
    };
    view! {
        <Shell nav=nav title=title>
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(page) => {
                            view! { <ProfileBody page=page is_new=is_new flash=flash()/> }.into_any()
                        }
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

/// The message shown when a page's data could not be loaded.
#[component]
pub fn ServerError() -> impl IntoView {
    view! {
        <Alert variant="destructive">
            "Something went wrong on the server. Your saved profiles and path versions are kept."
        </Alert>
    }
}

#[component]
fn ProfileBody(page: ProfilePageData, is_new: bool, flash: Option<Flash>) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let ProfilePageData { form, skills } = page;
    let has_errors = form.has_errors();
    let subtitle = if is_new {
        "Start from what you already know. Saving creates path v1.".to_string()
    } else {
        format!("{} · stored in SQLite, no account needed", form.name)
    };
    let fields = view! { <ProfileFields form=form skills=skills is_new=is_new/> };
    let form_view = if is_new {
        view! {
            <ActionForm action=actions.create attr:class="space-y-6" attr:novalidate=true>
                {fields}
            </ActionForm>
        }
        .into_any()
    } else {
        view! {
            <ActionForm action=actions.save attr:class="space-y-6" attr:novalidate=true>
                {fields}
            </ActionForm>
        }
        .into_any()
    };
    view! {
        <div class="mb-6 flex flex-wrap items-end gap-3">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight">
                    {if is_new { "New profile" } else { "Profile" }}
                </h1>
                <p class="mt-1 text-sm text-muted-foreground">{subtitle}</p>
            </div>
            {(!is_new)
                .then(|| {
                    view! {
                        <LinkButton href="/profile/new" variant=ButtonVariant::Outline size=ButtonSize::Sm>
                            <Icon name="plus" class="size-3.5"/>
                            "New profile"
                        </LinkButton>
                    }
                })}
        </div>
        {flash
            .map(|f| {
                view! {
                    <div class="mb-6">
                        <Alert variant=f.variant>{f.message}</Alert>
                    </div>
                }
            })}
        {has_errors
            .then(|| {
                view! {
                    <div class="mb-6">
                        <Alert variant="destructive">
                            "Some fields need a fix. Your entries are kept below."
                        </Alert>
                    </div>
                }
            })}
        {form_view}
    }
}

#[component]
fn ProfileFields(form: ProfileForm, skills: Vec<SkillOption>, is_new: bool) -> impl IntoView {
    let kinds = [("role", "Role"), ("project", "Project"), ("stack", "Stack")];
    let stack_error = form.goal_error.filter(|_| form.kind_is("stack"));
    let text_error = form.goal_error.filter(|_| !form.kind_is("stack"));
    let goal_skill = form.goal_skill.clone();
    let stack_options = skills
        .iter()
        .map(|s| {
            let selected = s.id == goal_skill;
            view! { <option value=s.id.clone() selected=selected>{s.name.clone()}</option> }
        })
        .collect_view();
    let kind_radios = kinds
        .into_iter()
        .map(|(value, label)| {
            let checked = form.kind_is(value);
            view! {
                <label class="inline-flex cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-md px-3 py-1 max-lg:min-h-11 text-sm font-medium hover:text-foreground has-[:checked]:bg-background has-[:checked]:text-foreground has-[:checked]:shadow">
                    <input
                        type="radio"
                        class="size-3.5 accent-[hsl(var(--primary))]"
                        id=format!("goal-kind-{value}")
                        name=posted("goal_kind")
                        value=value
                        checked=checked
                    />
                    {label}
                </label>
            }
        })
        .collect_view();
    let rows_empty = form.rows.is_empty();
    let rows = form
        .rows
        .into_iter()
        .map(|row| view! { <SkillRowView row=row/> })
        .collect_view();
    let new_row = form.new_row;
    let new_skill = new_row.skill.clone();
    let new_options = skills
        .iter()
        .map(|s| {
            let selected = s.id == new_skill;
            view! { <option value=s.id.clone() selected=selected>{s.name.clone()}</option> }
        })
        .collect_view();
    view! {
        <Card>
            <div class="space-y-4 p-5">
                <div>
                    <label for="name" class="text-base font-semibold">"Name"</label>
                    <p class="text-sm text-muted-foreground">"Shown in the profile switcher."</p>
                </div>
                <div class="max-w-sm">
                    <Field
                        id="name".to_string()
                        value=form.name
                        error=form.name_error.map(FieldError::message)
                    />
                </div>
            </div>
        </Card>

        <Card>
            <fieldset class="space-y-4 p-5">
                <legend class="contents">
                    <span class="text-base font-semibold">"Goal"</span>
                </legend>
                <p class="text-sm text-muted-foreground">
                    "Changing the goal creates a new path version. Saving with the same goal does not."
                </p>
                <div
                    role="radiogroup"
                    aria-label="Goal kind"
                    class="inline-flex flex-wrap items-center gap-1 rounded-lg bg-muted p-1 text-muted-foreground"
                >
                    {kind_radios}
                </div>
                <div class="grid gap-3 sm:grid-cols-2">
                    <div class="min-w-0">
                        <label for="goal_text" class="mb-1 block text-xs font-medium text-muted-foreground">
                            "Role or project (for Role and Project)"
                        </label>
                        <Field
                            id="goal_text".to_string()
                            value=form.goal_text
                            error=text_error.map(FieldError::message)
                            placeholder="Backend developer, or an axum API"
                        />
                    </div>
                    <div class="min-w-0">
                        <label for="goal_skill" class="mb-1 block text-xs font-medium text-muted-foreground">
                            "Target stack (for Stack)"
                        </label>
                        <select
                            id="goal_skill"
                            name=posted("goal_skill")
                            class=select_classes(stack_error.is_some())
                            aria-invalid=stack_error.map(|_| "true")
                            aria-describedby=stack_error.map(|_| "goal_skill-error")
                        >
                            {stack_options}
                        </select>
                        <FieldMessage id="goal_skill".to_string() error=stack_error.map(FieldError::message)/>
                    </div>
                </div>
                <p class="text-xs text-muted-foreground">
                    "A role or project resolves to a graph skill by name when one matches. Otherwise you add gaps by hand on the Gaps page."
                </p>
            </fieldset>
        </Card>

        <Card>
            <div class="flex flex-wrap items-center justify-between gap-2 p-5 pb-3">
                <CardHeader title="Skills" description="Level 3 or higher counts as known."/>
                <span class="text-xs text-muted-foreground">"1 = heard of it · 5 = could teach it"</span>
            </div>
            <div class="relative overflow-x-auto">
                <table class="w-full min-w-[640px] text-left">
                    <thead>
                        <tr class="border-b text-xs text-muted-foreground">
                            <th scope="col" class="px-4 py-2 font-medium">"Skill"</th>
                            <th scope="col" class="px-2 py-2 font-medium">"Level"</th>
                            <th scope="col" class="px-2 py-2 font-medium">"Years"</th>
                            <th scope="col" class="px-2 py-2 font-medium">"How I know it"</th>
                            <th scope="col" class="px-4 py-2 font-medium">
                                <span class="sr-only">"Remove"</span>
                            </th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows}
                        {rows_empty
                            .then(|| {
                                view! {
                                    <tr class="border-b">
                                        <td colspan="5" class="px-4 py-3 text-sm text-muted-foreground">
                                            "No skills yet. Add the ones you know below."
                                        </td>
                                    </tr>
                                }
                            })}
                        <tr>
                            <td class="px-4 py-3 align-top">
                                <select
                                    id="new_skill"
                                    name=posted("new_skill")
                                    aria-label="Add a skill from the graph"
                                    class=format!("{} min-w-40", select_classes(new_row.skill_error.is_some()))
                                    aria-invalid=new_row.skill_error.map(|_| "true")
                                    aria-describedby=new_row.skill_error.map(|_| "new_skill-error")
                                >
                                    <option value="">"Add a skill..."</option>
                                    {new_options}
                                </select>
                                <FieldMessage id="new_skill".to_string() error=new_row.skill_error.map(FieldError::message)/>
                            </td>
                            <td class="px-2 py-3 align-top">
                                <LevelGroup row=new_row.clone()/>
                            </td>
                            <td class="w-24 px-2 py-3 align-top">
                                <Field
                                    id="new_years".to_string()
                                    value=new_row.years.clone()
                                    label=Some("Years with the new skill".to_string())
                                    error=new_row.years_error.map(FieldError::message)
                                    placeholder="0"
                                    inputmode="numeric"
                                />
                            </td>
                            <td class="px-2 py-3 align-top">
                                <Field
                                    id="new_note".to_string()
                                    value=new_row.note.clone()
                                    label=Some("How I know the new skill".to_string())
                                    error=new_row.note_error.map(FieldError::message)
                                    placeholder="How I know it (optional)"
                                />
                            </td>
                            <td class="px-4 py-3"></td>
                        </tr>
                    </tbody>
                </table>
            </div>
            <div class="flex flex-wrap items-center gap-2 p-5 pt-4">
                <p class="text-xs text-muted-foreground">
                    "Pick a skill in the last row to add it. Tick Remove to drop a row."
                </p>
                <span class="ml-auto"></span>
                <Button>{if is_new { "Create profile" } else { "Save profile" }}</Button>
            </div>
        </Card>
    }
}

#[component]
fn SkillRowView(row: SkillRow) -> impl IntoView {
    let skill_id = row.field("skill");
    let years_id = row.field("years");
    let note_id = row.field("note");
    let remove_name = posted(&row.field("remove"));
    view! {
        <tr class="border-b">
            <td class="px-4 py-3 align-top">
                <input type="hidden" name=posted(&skill_id) value=row.skill.clone()/>
                <span class="text-sm font-medium">{row.name.clone()}</span>
                <FieldMessage id=skill_id error=row.skill_error.map(FieldError::message)/>
            </td>
            <td class="px-2 py-3 align-top">
                <LevelGroup row=row.clone()/>
            </td>
            <td class="w-24 px-2 py-3 align-top">
                <Field
                    id=years_id
                    value=row.years.clone()
                    label=Some(format!("Years with {}", row.name))
                    error=row.years_error.map(FieldError::message)
                    inputmode="numeric"
                />
            </td>
            <td class="px-2 py-3 align-top">
                <Field
                    id=note_id
                    value=row.note.clone()
                    label=Some(format!("How I know {}", row.name))
                    error=row.note_error.map(FieldError::message)
                    placeholder="How I know it (optional)"
                />
            </td>
            <td class="px-4 py-3 text-right align-top">
                <label class="inline-flex h-9 max-lg:h-11 cursor-pointer items-center gap-2 rounded-md px-2 text-xs font-medium hover:bg-accent has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring has-[:checked]:text-destructive">
                    <input
                        type="checkbox"
                        class="size-4 accent-[hsl(var(--destructive))]"
                        name=remove_name
                        value="1"
                        checked=row.remove
                    />
                    "Remove"
                </label>
            </td>
        </tr>
    }
}

/// Toggle group for a skill level, 1 to 5, as radio inputs.
#[component]
fn LevelGroup(row: SkillRow) -> impl IntoView {
    let level_id = row.field("level");
    let error_id = format!("{level_id}-error");
    let name = posted(&level_id);
    let invalid = row.level_error.is_some();
    let class = if invalid {
        "inline-flex divide-x overflow-hidden rounded-md border shadow-sm border-destructive"
    } else {
        "inline-flex divide-x overflow-hidden rounded-md border shadow-sm"
    };
    let buttons = LEVELS
        .into_iter()
        .map(|n| {
            let checked = row.level == n;
            view! {
                <label class="flex size-8 max-lg:size-11 cursor-pointer items-center justify-center text-sm hover:bg-accent has-[:checked]:bg-primary has-[:checked]:font-semibold has-[:checked]:text-primary-foreground has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-inset has-[:focus-visible]:ring-ring">
                    <input type="radio" class="sr-only" name=name.clone() value=n checked=checked/>
                    {n}
                </label>
            }
        })
        .collect_view();
    view! {
        <div
            role="radiogroup"
            aria-label=Some(format!("Level for {}", row.name))
            aria-invalid=invalid.then_some("true")
            aria-describedby=invalid.then(|| error_id.clone())
            class=class
        >
            {buttons}
        </div>
        <FieldMessage id=level_id error=row.level_error.map(FieldError::message)/>
    }
}
