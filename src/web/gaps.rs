//! `/gaps`, with the `add_gap` and `remove_gap` server functions.

use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use serde::{Deserialize, Serialize};

use super::profile::ServerError;
use super::{Flash, created_alert};
use crate::app::{Actions, Nav, Shell};
use crate::ui::{
    Alert, Badge, Button, ButtonSize, ButtonVariant, Card, Icon, NodeChip, SourceBadge,
    select_classes,
};

/// The fixed error-code map for gap edits. Codes, never text, travel in the URL.
pub fn error_alert(code: &str) -> Option<Flash> {
    let message = match code {
        "unknown" => "That gap is not in the skill graph or the transfer table.",
        "present" => "That gap is already on your path. No version was created.",
        "missing" => "That gap is not on your path. No version was created.",
        "conflict" => {
            "Another edit created the same path version. No version was created. Try again."
        }
        "server" => "Something went wrong on the server. No version was created. Try again.",
        _ => return None,
    };
    Some(Flash::error(message))
}

/// One row of the gap table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapRow {
    pub value: String,
    pub title: String,
    pub kind: String,
    pub kind_variant: String,
    /// The known skill that already covers this concept, if any.
    pub covered_by: Option<String>,
}

/// One `<option>` of the add-gap select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapOption {
    pub value: String,
    pub label: String,
}

/// Everything the gaps page renders below the shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapsPageData {
    pub goal: String,
    pub covered_count: usize,
    pub total: usize,
    pub covered: Vec<String>,
    pub covered_from: String,
    pub rows: Vec<GapRow>,
    pub concept_options: Vec<GapOption>,
    pub skill_options: Vec<GapOption>,
}

#[cfg(feature = "ssr")]
mod server {
    //! Gap parsing, the head start and gap edits on the server.

    use std::collections::BTreeSet;

    use super::{GapOption, GapRow, GapsPageData};
    use crate::gap::{Gap, PlanError, covered_by, goal_node, head_start};
    use crate::graph::{SkillGraph, SkillId};
    use crate::path::PathEdit;
    use crate::profile::Profile;
    use crate::transfer::{self, GapKind};
    use crate::web::server::{
        AppError, AppState, Commit, Selected, commit_version, goal_label, reload_history,
    };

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

    pub fn page_data(state: &AppState, sel: &Selected) -> Result<GapsPageData, AppError> {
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
                    kind: kind.to_string(),
                    kind_variant: kind_variant.to_string(),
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
        let (covered, covered_from) = covered(graph, &sel.profile)?;
        let hs = head_start(graph, &sel.profile)?;
        Ok(GapsPageData {
            goal: goal_label(graph, &sel.profile.goal),
            covered_count: hs.covered,
            total: hs.total,
            covered,
            covered_from,
            rows,
            concept_options,
            skill_options,
        })
    }

    /// Applies a gap edit, appends the new version, and returns the redirect target with
    /// its flash code.
    pub async fn edit_gaps(
        state: &AppState,
        sel: Selected,
        value: &str,
        edit: fn(Gap) -> PathEdit,
    ) -> Result<String, AppError> {
        let Some(gap) = parse_gap(&state.graph, value) else {
            return Ok("/gaps?error=unknown".to_string());
        };
        let (db, id) = (&state.db, sel.id);
        let outcome = commit_version(
            &state.graph,
            &sel.profile,
            sel.history,
            &edit(gap),
            || Box::pin(reload_history(state, id)),
            |version| Box::pin(async move { db.append_version(id, &version).await }),
        )
        .await?;
        let code = match outcome {
            Commit::Created(n) => return Ok(format!("/gaps?created={n}")),
            Commit::Conflict => "conflict",
            Commit::Rejected(PlanError::GapAlreadyPresent(_)) => "present",
            Commit::Rejected(PlanError::GapNotPresent(_)) => "missing",
            Commit::Rejected(PlanError::UnknownSkill(_) | PlanError::UnknownConcept(_)) => {
                "unknown"
            }
            Commit::Rejected(err) => return Err(err.into()),
        };
        Ok(format!("/gaps?error={code}"))
    }
}

#[cfg(feature = "ssr")]
pub use server::parse_gap;

/// The gaps page data for the selected profile.
#[leptos::server(prefix = "/api", endpoint = "gaps_page")]
pub async fn gaps_page() -> Result<GapsPageData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::page_data(&state, &sel)
    }
    .await
    .map_err(internal)
}

/// Adds a gap: a new path version including it.
#[leptos::server(prefix = "/api", endpoint = "add_gap")]
pub async fn add_gap(#[server(default)] gap: String) -> Result<(), ServerFnError> {
    use super::server::{finish_action, selected, state};
    use crate::path::PathEdit;
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::edit_gaps(&state, sel, &gap, PathEdit::AddGap).await
    }
    .await;
    finish_action(result, "/gaps")
}

/// Removes a gap: a new path version without it.
#[leptos::server(prefix = "/api", endpoint = "remove_gap")]
pub async fn remove_gap(#[server(default)] gap: String) -> Result<(), ServerFnError> {
    use super::server::{finish_action, selected, state};
    use crate::path::PathEdit;
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::edit_gaps(&state, sel, &gap, PathEdit::RemoveGap).await
    }
    .await;
    finish_action(result, "/gaps")
}

/// `/gaps`.
#[component]
pub fn GapsPage() -> impl IntoView {
    let actions = expect_context::<Actions>();
    let query = use_query_map();
    let data = Resource::new(move || actions.version(), |_| gaps_page());
    let flash = move || {
        query.with(|q| {
            created_alert(q.get("created").as_deref())
                .or_else(|| q.get("error").and_then(|code| error_alert(&code)))
        })
    };
    view! {
        <Shell nav=Nav::Gaps title="Gaps">
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(page) => view! { <GapsBody page=page flash=flash()/> }.into_any(),
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

#[component]
fn GapsBody(page: GapsPageData, flash: Option<Flash>) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let GapsPageData {
        goal,
        covered_count,
        total,
        covered,
        covered_from,
        rows,
        concept_options,
        skill_options,
    } = page;
    let summary = if total == 0 {
        view! {
            <p class="text-sm text-muted-foreground">
                "This goal has no node in the skill graph. Add gaps by hand."
            </p>
        }
        .into_any()
    } else if covered.is_empty() {
        view! {
            <p class="text-sm text-muted-foreground">
                "Nothing on this path is covered by your profile yet."
            </p>
        }
        .into_any()
    } else {
        let badges = covered
            .into_iter()
            .map(|title| view! { <Badge variant="success" full=true wrap=true>{title}</Badge> })
            .collect_view();
        view! {
            <div class="flex flex-wrap gap-1.5">{badges}</div>
            <p class="mt-2 text-xs text-muted-foreground">{covered_from}</p>
        }
        .into_any()
    };
    let count = rows.len();
    let table = if rows.is_empty() {
        view! {
            <p class="px-5 pb-4 text-sm text-muted-foreground">
                "No gaps on this path yet. Add one below."
            </p>
        }
        .into_any()
    } else {
        let rows = rows
            .into_iter()
            .map(|row| {
                let label = format!("Remove {}", row.title);
                let variant: &'static str = match row.kind_variant.as_str() {
                    "success" => "success",
                    "warning" => "warning",
                    "info" => "info",
                    _ => "outline",
                };
                view! {
                    <tr class="border-b">
                        <td class="px-4 py-2.5 text-sm font-medium">
                            {row.title.clone()}
                            {row
                                .covered_by
                                .map(|skill| {
                                    view! {
                                        <span class="block text-xs font-normal text-muted-foreground">
                                            {format!("Covered by {skill}")}
                                        </span>
                                    }
                                })}
                        </td>
                        <td class="px-2 py-2.5">
                            <Badge variant=variant full=true>{row.kind}</Badge>
                        </td>
                        <td class="px-2 py-2.5">
                            <NodeChip text=row.value.clone()/>
                        </td>
                        <td class="px-4 py-2.5 text-right">
                            <ActionForm action=actions.remove_gap attr:class="inline">
                                <input type="hidden" name="gap" value=row.value/>
                                <Button variant=ButtonVariant::Ghost size=ButtonSize::Xs aria_label=label>
                                    "Remove"
                                </Button>
                            </ActionForm>
                        </td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <div class="relative overflow-x-auto">
                <table class="w-full min-w-[600px] text-left">
                    <thead>
                        <tr class="border-b text-xs text-muted-foreground">
                            <th scope="col" class="px-4 py-2 font-medium">"Concept"</th>
                            <th scope="col" class="px-2 py-2 font-medium">"Kind"</th>
                            <th scope="col" class="px-2 py-2 font-medium">"Graph node"</th>
                            <th scope="col" class="px-4 py-2 font-medium">
                                <span class="sr-only">"Actions"</span>
                            </th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        }
        .into_any()
    };
    let concepts = (!concept_options.is_empty()).then(|| {
        let options = concept_options
            .into_iter()
            .map(|o| view! { <option value=o.value>{o.label}</option> })
            .collect_view();
        view! { <optgroup label="Transfer concepts">{options}</optgroup> }
    });
    let skills = skill_options
        .into_iter()
        .map(|o| view! { <option value=o.value>{o.label}</option> })
        .collect_view();
    view! {
        <div class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{format!("Gaps for {goal}")}</h1>
            <p class="mt-1 text-sm text-muted-foreground">
                "What the goal needs minus what you know. Computed from skills.json and the transfer table."
            </p>
        </div>
        {flash
            .map(|f| {
                view! {
                    <div class="mb-6">
                        <Alert variant=f.variant>{f.message}</Alert>
                    </div>
                }
            })}
        <div class="space-y-6">
            <Card>
                <div class="flex flex-wrap items-start gap-4 p-5">
                    <div class="min-w-40">
                        <p class="text-xs font-medium text-muted-foreground">"Head start:"</p>
                        <p class="text-3xl font-semibold tracking-tight tabular-nums">
                            {format!("{covered_count} of {total}")}
                        </p>
                        <p class="text-xs text-muted-foreground">"concepts already covered"</p>
                    </div>
                    <div class="min-w-0 flex-1">{summary}</div>
                </div>
            </Card>
            <Card>
                <div class="flex flex-wrap items-center gap-3 p-5 pb-3">
                    <h2 class="text-base font-semibold">{format!("{count} gaps")}</h2>
                    <span class="ml-auto">
                        <SourceBadge name="graph"/>
                    </span>
                </div>
                {table}
                <ActionForm action=actions.add_gap attr:class="flex flex-wrap items-center gap-2 border-t p-5">
                    <div class="w-full max-w-64">
                        <select name="gap" aria-label="Gap to add" class=select_classes(false)>
                            {concepts}
                            <optgroup label="Graph skills">{skills}</optgroup>
                        </select>
                    </div>
                    <Button variant=ButtonVariant::Outline>
                        <Icon name="plus"/>
                        "Add gap"
                    </Button>
                    <span class="text-xs text-muted-foreground">
                        "Adding or removing a gap creates a new path version."
                    </span>
                </ActionForm>
            </Card>
        </div>
    }
}
