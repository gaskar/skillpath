//! `/path/versions`: the kept, inserted and dropped steps between two path versions, the
//! completed steps carried over, and the list of all versions (decision D6).

use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use serde::{Deserialize, Serialize};

use super::Source;
use super::path::KindBadge;
use super::profile::ServerError;
use crate::app::{Actions, Nav, Shell};
use crate::transfer::GapKind;
use crate::ui::{
    Alert, Badge, ButtonSize, ButtonVariant, Card, LinkButton, SourceBadge, button_classes,
};

/// How a step changed between two versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffChange {
    Kept,
    Inserted,
    Dropped,
}

/// One line of the diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffRow {
    /// Position in the newer version; `None` for a dropped step.
    pub n: Option<usize>,
    pub title: String,
    pub kind: Option<GapKind>,
    pub change: DiffChange,
    pub done: bool,
}

/// The diff between two versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffView {
    pub from: u32,
    pub to: u32,
    pub from_goal: String,
    pub to_goal: String,
    pub rows: Vec<DiffRow>,
    pub kept: usize,
    pub inserted: usize,
    pub dropped: usize,
    /// Steps done in `from` that are kept in `to`.
    pub carried: usize,
}

/// One entry of the version list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRow {
    pub number: u32,
    pub goal: String,
    pub steps: usize,
    pub current: bool,
}

/// The versions page data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionsPageData {
    pub current: u32,
    /// Newest first.
    pub versions: Vec<VersionRow>,
    /// `None` when there is only one version.
    pub diff: Option<DiffView>,
    /// `from` or `to` named no version of the path.
    pub bad_params: bool,
    /// "Why the path changed", when the shown `to` version came from an accepted Tutor
    /// proposal: the agent's proposal text or the graph summary, with its source (REQ-41).
    pub change_note: Option<(String, Source)>,
}

#[cfg(feature = "ssr")]
mod server {
    use super::{DiffChange, DiffRow, DiffView, VersionRow, VersionsPageData};
    use crate::path::{Change, PathHistory, diff};
    use crate::progress::{StepState, derive_states};
    use crate::web::path::server::progress;
    use crate::web::server::{AppError, AppState, Selected, goal_label};

    /// A version number from the query, checked against the history.
    fn number(history: &PathHistory, text: &str) -> Option<u32> {
        let n = text.trim().parse::<u32>().ok()?;
        history.get(n).map(|v| v.number)
    }

    /// The pair to compare: `from` defaults to `to - 1`, `to` to the current version. Any
    /// unknown number, or a `from` that is not older than `to`, gives `None`.
    fn pair(history: &PathHistory, from: Option<&str>, to: Option<&str>) -> Option<(u32, u32)> {
        let to = match to {
            Some(text) => number(history, text)?,
            None => history.current().number,
        };
        let from = match from {
            Some(text) => number(history, text)?,
            None => number(history, &to.checked_sub(1)?.to_string())?,
        };
        (from < to).then_some((from, to))
    }

    pub async fn page_data(
        state: &AppState,
        sel: &Selected,
        from: Option<String>,
        to: Option<String>,
    ) -> Result<VersionsPageData, AppError> {
        let history = &sel.history;
        let current = history.current().number;
        let asked = from.is_some() || to.is_some();
        let chosen = pair(history, from.as_deref(), to.as_deref());
        let bad_params = asked && chosen.is_none();
        let fallback = || pair(history, None, None);
        let log = progress(state, sel).await?.log();
        let diff = match chosen.or_else(fallback) {
            Some((from, to)) => {
                let (Some(a), Some(b)) = (history.get(from), history.get(to)) else {
                    return Err(AppError::Request("version vanished".into()));
                };
                let d = diff(a, b);
                let done_a = derive_states(a, &sel.profile, &log);
                let done_b = derive_states(b, &sel.profile, &log);
                let is_done = |states: &[crate::progress::StepProgress], key| {
                    states
                        .iter()
                        .any(|p| &p.key == key && p.state == StepState::Done)
                };
                let rows = d
                    .entries
                    .iter()
                    .map(|e| {
                        let (change, n, kind, done) = match e.change {
                            Change::Dropped => (
                                DiffChange::Dropped,
                                None,
                                a.step(&e.key).and_then(|s| s.kind()),
                                is_done(&done_a, &e.key),
                            ),
                            change => (
                                if change == Change::Kept {
                                    DiffChange::Kept
                                } else {
                                    DiffChange::Inserted
                                },
                                b.steps.iter().position(|s| s.key == e.key).map(|i| i + 1),
                                b.step(&e.key).and_then(|s| s.kind()),
                                is_done(&done_b, &e.key),
                            ),
                        };
                        DiffRow {
                            n,
                            title: e.title.clone(),
                            kind,
                            change,
                            done,
                        }
                    })
                    .collect();
                let carried = d
                    .entries
                    .iter()
                    .filter(|e| e.change == Change::Kept && is_done(&done_a, &e.key))
                    .count();
                Some(DiffView {
                    from,
                    to,
                    from_goal: goal_label(&state.graph, &a.goal),
                    to_goal: goal_label(&state.graph, &b.goal),
                    rows,
                    kept: d.count(Change::Kept),
                    inserted: d.count(Change::Inserted),
                    dropped: d.count(Change::Dropped),
                    carried,
                })
            }
            None => None,
        };
        let change_note = match &diff {
            // Only for one step: a range spans several changes.
            Some(d) if d.from + 1 == d.to => state.db.change_note(sel.id, d.to).await?,
            Some(_) => None,
            None => None,
        };
        let versions = history
            .versions()
            .iter()
            .rev()
            .map(|v| VersionRow {
                number: v.number,
                goal: goal_label(&state.graph, &v.goal),
                steps: v.steps.len(),
                current: v.number == current,
            })
            .collect();
        Ok(VersionsPageData {
            current,
            versions,
            diff,
            bad_params,
            change_note,
        })
    }
}

/// The versions page data; `from` and `to` are the raw query values.
#[leptos::server(prefix = "/api", endpoint = "versions_page")]
pub async fn versions_page(
    from: Option<String>,
    to: Option<String>,
) -> Result<VersionsPageData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::page_data(&state, &sel, from, to).await
    }
    .await
    .map_err(internal)
}

/// `/path/versions`.
#[component]
pub fn VersionsPage() -> impl IntoView {
    let actions = expect_context::<Actions>();
    let query = use_query_map();
    let params = move || query.with(|q| (q.get("from"), q.get("to")));
    let data = Resource::new(
        move || (actions.version(), params()),
        |(_, (from, to))| versions_page(from, to),
    );
    view! {
        <Shell nav=Nav::Versions title="Versions">
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(page) => view! { <VersionsBody page=page/> }.into_any(),
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

/// Diff rows with a mono sign column: `=` kept, `+` inserted, `-` dropped. Shared by the
/// version diff and the Tutor's proposal cards; `compact` uses the smaller card text.
#[component]
pub fn DiffRows(rows: Vec<DiffRow>, #[prop(optional)] compact: bool) -> impl IntoView {
    let size = if compact { "text-xs" } else { "text-sm" };
    let rows = rows
        .into_iter()
        .map(|row| {
            let (mark, mark_class, line_class, title_class, note) = match row.change {
                DiffChange::Kept => (
                    "=",
                    "text-muted-foreground",
                    "",
                    "min-w-0",
                    row.done.then_some("done"),
                ),
                DiffChange::Inserted => (
                    "+",
                    "text-success",
                    "bg-success-muted",
                    "min-w-0",
                    Some(if row.done { "inserted, done" } else { "inserted" }),
                ),
                DiffChange::Dropped => (
                    "-",
                    "text-destructive",
                    "bg-destructive/10",
                    "min-w-0 line-through decoration-destructive/60",
                    Some("dropped"),
                ),
            };
            let title = match row.n {
                Some(n) => format!("{n}. {}", row.title),
                None => row.title,
            };
            let label = match row.change {
                DiffChange::Kept => "kept",
                DiffChange::Inserted => "inserted",
                DiffChange::Dropped => "dropped",
            };
            view! {
                <li class=format!("flex flex-wrap items-center gap-2 rounded-sm px-2 py-1 {size} {line_class}")>
                    <span class=format!("w-3 shrink-0 font-mono font-bold {mark_class}") aria-hidden="true">{mark}</span>
                    <span class="sr-only">{label}</span>
                    <span class=title_class>{title}</span>
                    <KindBadge kind=row.kind/>
                    {note.map(|n| view! { <span class="ml-auto shrink-0 pl-2 text-xs text-muted-foreground">{n}</span> })}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="space-y-0.5">{rows}</ul> }
}

#[component]
fn DiffCard(diff: DiffView, current: u32) -> impl IntoView {
    let DiffView {
        to,
        rows,
        kept,
        inserted,
        dropped,
        ..
    } = diff;
    view! {
        <Card>
            <div class="flex flex-wrap items-center gap-3 px-5 pt-5">
                <h2 class="text-sm font-semibold">"Steps"</h2>
                <span class="text-xs text-muted-foreground">
                    <span class="font-mono">"="</span>
                    " kept · "
                    <span class="font-mono text-success">"+"</span>
                    " inserted · "
                    <span class="font-mono text-destructive">"-"</span>
                    " dropped"
                </span>
                <span class="ml-auto text-xs font-medium">
                    {format!("{kept} kept, {inserted} inserted, {dropped} dropped")}
                </span>
            </div>
            <div class="p-5 pt-3">
                <DiffRows rows=rows/>
            </div>
            <div class="flex flex-wrap gap-2 border-t px-5 py-3">
                <a href="/path" class=button_classes(ButtonVariant::Default, ButtonSize::Default)>
                    {if to == current { format!("Go to path v{to}") } else { "Go to the path".to_string() }}
                </a>
            </div>
        </Card>
    }
}

#[component]
fn VersionsBody(page: VersionsPageData) -> impl IntoView {
    let VersionsPageData {
        current,
        versions,
        diff,
        bad_params,
        change_note,
    } = page;
    let heading = diff.as_ref().map_or_else(
        || "Path versions".to_string(),
        |d| format!("Path v{} to v{}", d.from, d.to),
    );
    let subtitle = diff.as_ref().map(|d| {
        if d.from_goal == d.to_goal {
            format!("Goal: {}. Gap edits changed the steps.", d.to_goal)
        } else {
            format!("Goal changed from {} to {}.", d.from_goal, d.to_goal)
        }
    });
    let summary = diff.as_ref().map(|d| {
        format!(
            "{} inserted, {} dropped, {} kept.",
            d.inserted, d.dropped, d.kept
        )
    });
    let carried = diff.as_ref().map(|d| d.carried);
    let list = versions
        .into_iter()
        .map(|v| {
            let action = if v.current {
                view! { <Badge variant="success">"current"</Badge> }.into_any()
            } else {
                ().into_any()
            };
            let compare = (v.number > 1).then(|| {
                let href = format!("/path/versions?from={}&to={}", v.number - 1, v.number);
                view! {
                    <a href=href class=button_classes(ButtonVariant::Outline, ButtonSize::Xs)>
                        "Compare"
                    </a>
                }
            });
            view! {
                <li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm">
                    <span class="font-mono font-semibold">{format!("v{}", v.number)}</span>
                    <span class="min-w-0 flex-1">
                        {v.goal}
                        <span class="text-muted-foreground">{format!(" · {} steps", v.steps)}</span>
                    </span>
                    {action}
                    {compare}
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="mb-6 flex flex-wrap items-end gap-3">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight">{heading}</h1>
                {subtitle.map(|s| view! { <p class="mt-1 text-sm text-muted-foreground">{s}</p> })}
            </div>
            <LinkButton href="/path" variant=ButtonVariant::Outline size=ButtonSize::Sm>
                "Back to path"
            </LinkButton>
        </div>
        {bad_params
            .then(|| {
                view! {
                    <div class="mb-6">
                        <Alert variant="destructive">
                            "Those versions are not on your path. Showing the latest change."
                        </Alert>
                    </div>
                }
            })}
        <div class="space-y-6">
            {match carried {
                Some(k) => view! {
                    <Alert variant="success">
                        <p class="font-medium">{format!("{k} completed steps carried over.")}</p>
                        <p class="mt-1 text-muted-foreground">"Your progress is kept. Nothing you answered was lost."</p>
                    </Alert>
                }
                .into_any(),
                None => view! {
                    <Alert variant="info">
                        {format!("Only one version so far. Path v{current} is the first; gap edits and goal changes add a version.")}
                    </Alert>
                }
                .into_any(),
            }}
            {match change_note {
                Some((note, source)) => Some(view! {
                    <Card>
                        <div class="space-y-2 p-5" data-slot="change-note">
                            <div class="flex flex-wrap items-center gap-2">
                                <h2 class="text-sm font-semibold">"Why the path changed"</h2>
                                <SourceBadge name=source.as_str()/>
                                <span class="text-xs text-muted-foreground">"From a Tutor proposal you accepted."</span>
                            </div>
                            <p class="text-sm">{crate::ui::inline_code(note)}</p>
                        </div>
                    </Card>
                }
                .into_any()),
                None => summary
                    .map(|s| {
                        view! {
                            <Card>
                                <div class="space-y-2 p-5">
                                    <div class="flex flex-wrap items-center gap-2">
                                        <h2 class="text-sm font-semibold">"Why the path changed"</h2>
                                        <SourceBadge name="graph"/>
                                    </div>
                                    <p class="text-sm">{s}</p>
                                </div>
                            </Card>
                        }
                        .into_any()
                    }),
            }}
            {diff.map(|d| view! { <DiffCard diff=d current=current/> })}
            <Card>
                <h2 class="px-4 pt-4 text-sm font-semibold">"All versions"</h2>
                <ul class="mt-2 divide-y">{list}</ul>
            </Card>
        </div>
    }
}
