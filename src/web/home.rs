//! `/`: the next step, the head start and progress on the current path version.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::path::{KindBadge, StepContent, StepDetails, StepRow};
use super::profile::ServerError;
use crate::app::{Actions, Nav, Shell};
use crate::ui::{ButtonSize, ButtonVariant, Card, LinkButton, SourceBadge, button_classes};

/// The dashboard data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomePageData {
    pub goal: String,
    pub version: u32,
    pub head_covered: usize,
    pub head_total: usize,
    pub done: usize,
    pub total: usize,
    /// The first step that is neither done nor skipped.
    pub next: Option<StepContent>,
    /// The steps still to do after the next one.
    pub coming: Vec<StepRow>,
    /// Steps skipped because the profile already knows them; not counted as done.
    pub skipped: usize,
}

#[cfg(feature = "ssr")]
mod server {
    use super::HomePageData;
    use crate::gap::head_start;
    use crate::web::path::StateView;
    use crate::web::path::server::{content, context, next_position, progress, rows};
    use crate::web::server::{AppError, AppState, Selected, goal_label};

    /// How many steps "Coming up" lists after the next step.
    const COMING_UP: usize = 3;

    pub async fn page_data(state: &AppState, sel: &Selected) -> Result<HomePageData, AppError> {
        let current = sel.history.current();
        let progress = progress(state, sel).await?;
        let hs = head_start(&state.graph, &sel.profile)?;
        let next_n = next_position(current, &progress);
        let next = match next_n {
            Some(n) => content(state, &context(state, sel, &progress), &progress, n).await,
            None => None,
        };
        let all = rows(current, &progress);
        let skipped = all
            .iter()
            .filter(|r| matches!(r.state, StateView::Skipped(_)))
            .count();
        let coming = all
            .into_iter()
            .filter(|r| Some(r.n) > next_n && r.state == StateView::Todo)
            .take(COMING_UP)
            .collect();
        Ok(HomePageData {
            goal: goal_label(&state.graph, &sel.profile.goal),
            version: current.number,
            head_covered: hs.covered,
            head_total: hs.total,
            done: progress.done(),
            total: current.steps.len(),
            next,
            coming,
            skipped,
        })
    }
}

/// The dashboard data for the selected profile.
#[leptos::server(prefix = "/api", endpoint = "home_page")]
pub async fn home_page() -> Result<HomePageData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::page_data(&state, &sel).await
    }
    .await
    .map_err(internal)
}

/// `/`.
#[component]
pub fn HomePage() -> impl IntoView {
    let actions = expect_context::<Actions>();
    let data = Resource::new(move || actions.version(), |_| home_page());
    view! {
        <Shell nav=Nav::Home title="Next step">
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(page) => view! { <HomeBody page=page/> }.into_any(),
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

#[component]
fn Stat(label: &'static str, value: String, children: Children) -> impl IntoView {
    view! {
        <Card>
            <div class="p-4">
                <p class="text-xs font-medium text-muted-foreground">{label}</p>
                <p class="mt-1 text-2xl font-semibold tracking-tight tabular-nums">{value}</p>
                <div class="mt-1 text-xs text-muted-foreground">{children()}</div>
            </div>
        </Card>
    }
}

#[component]
fn HomeBody(page: HomePageData) -> impl IntoView {
    let HomePageData {
        goal,
        version,
        head_covered,
        head_total,
        done,
        total,
        next,
        coming,
        skipped,
    } = page;
    let percent = (done * 100).checked_div(total).unwrap_or(0);
    let next_card = match next {
        Some(content) => {
            let n = content.n;
            let kind = content.kind;
            let source = content.source;
            let check = format!("/path/steps/{n}/check");
            view! {
                <section class="rounded-xl border border-primary/40 bg-card text-card-foreground shadow-sm">
                    <div class="flex flex-wrap items-center gap-2 border-b px-5 py-3">
                        <span class="inline-flex items-center gap-1 whitespace-nowrap rounded-md border border-primary/30 bg-primary/10 px-2 py-0.5 text-xs font-semibold text-primary">
                            {format!("Next step · {n} of {total}")}
                        </span>
                        <KindBadge kind=kind/>
                        <SourceBadge name=source.as_str()/>
                    </div>
                    <StepDetails content=content/>
                    <div class="flex flex-wrap items-center gap-2 border-t px-5 py-3">
                        <a href=check class=button_classes(ButtonVariant::Default, ButtonSize::Default)>
                            "Answer the check question"
                        </a>
                        <a
                            href=format!("/path?step={n}")
                            class=button_classes(ButtonVariant::Ghost, ButtonSize::Default)
                        >
                            "Open on the map"
                        </a>
                    </div>
                    <super::path::AskLinks base="/" n=n/>
                </section>
            }
            .into_any()
        }
        None if total == 0 => view! {
            <Card>
                <div class="p-5 text-sm">
                    <p class="font-medium">"No steps yet."</p>
                    <a
                        href="/gaps"
                        class="inline-flex max-lg:min-h-11 items-center font-medium text-primary underline-offset-4 hover:underline"
                    >
                        "Add gaps."
                    </a>
                </div>
            </Card>
        }
        .into_any(),
        None => view! {
            <Card>
                <div class="p-5 text-sm">
                    <p class="font-medium">"Every step is done."</p>
                    {(skipped > 0)
                        .then(|| {
                            view! {
                                <p class="mt-1 text-muted-foreground">
                                    {format!(
                                        "{skipped} skipped steps you already know are not counted as done.",
                                    )}
                                </p>
                            }
                        })}
                    <p class="mt-1 text-muted-foreground">
                        "Change the goal or add gaps to get a new path version."
                    </p>
                </div>
            </Card>
        }
        .into_any(),
    };
    let coming = (!coming.is_empty()).then(|| {
        let items = coming
            .into_iter()
            .map(|row| {
                view! {
                    <li>
                        <a
                            href=format!("/path?step={}", row.n)
                            class="flex min-h-11 items-center gap-3 px-4 py-2.5 text-sm hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        >
                            <span class="flex size-6 shrink-0 items-center justify-center rounded-full border text-xs tabular-nums text-muted-foreground">
                                {row.n}
                            </span>
                            <span class="min-w-0 flex-1">{row.title}</span>
                            <KindBadge kind=row.kind/>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! {
            <Card>
                <div class="flex items-center justify-between px-4 pt-4">
                    <h3 class="text-sm font-semibold">"Coming up"</h3>
                    <LinkButton href="/path" variant=ButtonVariant::Link size=ButtonSize::Sm>
                        "Open the map"
                    </LinkButton>
                </div>
                <ul class="mt-2 divide-y">{items}</ul>
            </Card>
        }
    });
    view! {
        <div class="mb-6 flex flex-wrap items-end gap-3">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight">"Next step"</h1>
                <p class="mt-1 text-sm text-muted-foreground">
                    {format!("Goal: {goal} · path v{version} · prerequisites first")}
                </p>
            </div>
            <LinkButton href="/profile" variant=ButtonVariant::Outline size=ButtonSize::Sm>
                "Change goal"
            </LinkButton>
        </div>
        <div class="space-y-6">
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
                <Stat label="Your head start" value=format!("{head_covered} of {head_total}")>
                    "concepts on this path you already cover"
                </Stat>
                <Stat label="Progress" value=format!("{done} of {total}")>
                    {format!("steps done on path v{version}")}
                    <div
                        class="relative mt-3 h-2 w-full overflow-hidden rounded-full bg-primary/15"
                        role="progressbar"
                        aria-valuemin="0"
                        aria-valuemax=total.to_string()
                        aria-valuenow=done.to_string()
                        aria-label=format!("{done} of {total} steps done")
                    >
                        <div class="h-full bg-primary" style=format!("width:{percent}%")></div>
                    </div>
                </Stat>
                <Stat label="Path version" value=format!("v{version}")>
                    <a
                        href="/path/versions"
                        class="inline-flex max-lg:min-h-11 items-center underline underline-offset-4 hover:text-foreground"
                    >
                        "Compare versions"
                    </a>
                </Stat>
            </div>
            {next_card}
            {coming}
        </div>
    }
}
