//! `/path`: the path map and the selected step. Also the step views and helpers shared with
//! `/` and the step check.
//!
//! Steps are addressed by their 1-based position `n` in the current version. Steps, order
//! and states come from `path` and `progress`; notes come through the `Tutor` trait (INV-2,
//! decision D4). A failed agent note shows the graph note (or the cached agent note) with a
//! fixed notice, never an error page (INV-4).

use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use serde::{Deserialize, Serialize};

use super::profile::ServerError;
use super::{Flash, Notice, Source, kind_badge};
use crate::app::{Actions, Nav, Shell};
use crate::transfer::GapKind;
use crate::ui::{
    Alert, Badge, ButtonSize, ButtonVariant, Card, CodeBlock, Icon, LinkButton, NodeChip,
    SourceBadge, inline_code,
};

/// The fixed error-code map for the path and check pages. Codes, never text, travel in the
/// URL (INV-4).
pub fn check_error(code: &str) -> Option<Flash> {
    let message = match code {
        "invalid" => "Pick one of the answers to this step's question. Nothing was saved.",
        "long" => "Keep the explanation to 500 characters or fewer. Nothing was saved.",
        "server" => "Something went wrong on the server. Nothing was saved. Try again.",
        _ => return None,
    };
    Some(Flash::error(message))
}

/// A step's state as the pages show it. `Next` is the first step still to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateView {
    Done,
    Next,
    Todo,
    /// Already known; the reason names the known skill.
    Skipped(String),
    PendingReview,
}

impl StateView {
    /// The badge label and variant.
    pub fn badge(&self) -> (&'static str, &'static str) {
        match self {
            StateView::Done => ("Done", "success"),
            StateView::Next => ("Next", "primary"),
            StateView::Todo => ("To do", "outline"),
            StateView::Skipped(_) => ("Skipped", "outline"),
            StateView::PendingReview => ("Pending review", "warning"),
        }
    }
}

/// One step in a list: position, title, kind and state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRow {
    pub n: usize,
    pub title: String,
    pub kind: Option<GapKind>,
    pub state: StateView,
}

/// A skill id the agent cited: `skill:<id>` with its name, or flagged when it is not in the
/// skill graph (REQ-26).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CiteChip {
    pub text: String,
    pub known: bool,
}

/// "from path v1, 3 min ago": the label of a cached agent note.
pub fn stale_label(version: u32, age_secs: u64) -> String {
    let age = match age_secs {
        0..60 => "less than a minute".to_string(),
        60..3600 => format!("{} min", age_secs / 60),
        3600..86400 => format!("{} h", age_secs / 3600),
        _ => format!("{} d", age_secs / 86400),
    };
    format!("from path v{version}, {age} ago")
}

/// Everything a step page shows about one step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepContent {
    pub n: usize,
    pub total: usize,
    pub key: String,
    pub title: String,
    pub kind: Option<GapKind>,
    pub state: StateView,
    /// The known TypeScript-side skill the step builds on.
    pub anchor: Option<String>,
    /// The graph's "what differs" note, shown when the Tutor note cannot be loaded at all.
    /// The Tutor note itself loads separately through `step_note` (`StepNote`).
    pub fallback: String,
    pub ts_snippet: Option<String>,
    pub rust_snippet: Option<String>,
    pub question: String,
    /// Graph nodes and concepts the step closes.
    pub chips: Vec<String>,
    pub link: Option<String>,
}

/// The Tutor's "what differs" note for one step, loaded apart from the step card so the card
/// never waits on the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepNote {
    pub note: String,
    pub source: Source,
    /// Why the agent's note is not shown, when it failed.
    pub notice: Option<Notice>,
    /// The stale label of a cached agent note.
    pub stale: Option<String>,
    /// Skill ids the agent cited.
    pub cites: Vec<CiteChip>,
}

impl StepNote {
    /// The graph note with no notice: what shows when the note request itself fails.
    pub fn graph(note: String) -> StepNote {
        StepNote {
            note,
            source: Source::Graph,
            notice: None,
            stale: None,
            cites: Vec::new(),
        }
    }
}

/// The `/path` page data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathPageData {
    pub goal: String,
    pub version: u32,
    pub rows: Vec<StepRow>,
    pub selected: Option<StepContent>,
    /// `?step=` named no step of the current version.
    pub bad_step: bool,
}

#[cfg(feature = "ssr")]
pub mod server {
    //! Step views built from the path, the evidence log and the Tutor.

    use super::{CiteChip, PathPageData, StateView, StepContent, StepNote, StepRow, stale_label};
    use crate::agent::{OfflineTutor, TutorContext, check};
    use crate::db::Answer;
    use crate::path::{PathVersion, StepKey};
    use crate::progress::{Evidence, StepProgress, StepState, derive_states, next_step};
    use crate::web::server::{AppError, AppState, Selected, goal_label, tutor_context};

    /// The evidence log of the selected profile and the states it gives the current version.
    pub struct Progress {
        pub answers: Vec<Answer>,
        pub states: Vec<StepProgress>,
        pub next: Option<StepKey>,
    }

    impl Progress {
        pub fn log(&self) -> Vec<Evidence> {
            self.answers.iter().map(|a| a.evidence.clone()).collect()
        }

        pub fn view(&self, key: &StepKey) -> StateView {
            let state = self.states.iter().find(|p| &p.key == key).map(|p| &p.state);
            match state {
                Some(StepState::Done) => StateView::Done,
                Some(StepState::Skipped(reason)) => StateView::Skipped(reason.clone()),
                Some(StepState::PendingReview) => StateView::PendingReview,
                Some(StepState::Todo) if self.next.as_ref() == Some(key) => StateView::Next,
                _ => StateView::Todo,
            }
        }

        pub fn done(&self) -> usize {
            self.states
                .iter()
                .filter(|p| p.state == StepState::Done)
                .count()
        }
    }

    pub async fn progress(state: &AppState, sel: &Selected) -> Result<Progress, AppError> {
        let answers = state.db.load_evidence(sel.id).await?;
        let log: Vec<Evidence> = answers.iter().map(|a| a.evidence.clone()).collect();
        let current = sel.history.current();
        let states = derive_states(current, &sel.profile, &log);
        let next = next_step(current, &states).map(|s| s.key.clone());
        Ok(Progress {
            answers,
            states,
            next,
        })
    }

    pub fn rows(version: &PathVersion, progress: &Progress) -> Vec<StepRow> {
        version
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| StepRow {
                n: i + 1,
                title: step.title.clone(),
                kind: step.kind(),
                state: progress.view(&step.key),
            })
            .collect()
    }

    /// The position (1-based) of the first step still to do.
    pub fn next_position(version: &PathVersion, progress: &Progress) -> Option<usize> {
        let key = progress.next.as_ref()?;
        version
            .steps
            .iter()
            .position(|s| &s.key == key)
            .map(|i| i + 1)
    }

    /// Parses a 1-based step position; `None` when it names no step of `version`.
    pub fn position(version: &PathVersion, text: &str) -> Option<usize> {
        let n = text.trim().parse::<usize>().ok()?;
        (1..=version.steps.len()).contains(&n).then_some(n)
    }

    /// The tutor context for the selected profile, from its evidence log.
    pub fn context(state: &AppState, sel: &Selected, progress: &Progress) -> TutorContext {
        tutor_context(state, sel, progress.answers.clone())
    }

    /// The step card at position `n`, from the graph only: it never waits on the Tutor
    /// (INV-2). The note loads through `note`.
    pub fn content(ctx: &TutorContext, progress: &Progress, n: usize) -> Option<StepContent> {
        let version = ctx.history.current();
        let step = version.steps.get(n.checked_sub(1)?)?;
        let mut chips = vec![step.key.to_string()];
        for id in &step.cites {
            let chip = format!("skill:{id}");
            if !chips.contains(&chip) {
                chips.push(chip);
            }
        }
        Some(StepContent {
            n,
            total: version.steps.len(),
            key: step.key.to_string(),
            title: step.title.clone(),
            kind: step.kind(),
            state: progress.view(&step.key),
            anchor: step.anchor.as_ref().map(|(_, name)| name.clone()),
            fallback: OfflineTutor::note_now(step).text,
            ts_snippet: step.concept.map(|c| c.ts_snippet.to_string()),
            rust_snippet: step.concept.map(|c| c.rust_snippet.to_string()),
            question: check(step).question,
            chips,
            link: step.concept.map(|c| c.link.to_string()),
        })
    }

    /// The Tutor note for the step with stable key `key` in the current version; `None`
    /// when the key is not on it.
    pub async fn note(state: &AppState, ctx: &TutorContext, key: &str) -> Option<StepNote> {
        let step = ctx
            .history
            .current()
            .steps
            .iter()
            .find(|s| s.key.as_str() == key)?;
        let note = state.tutor.note(ctx, step).await;
        let cites = note
            .cites
            .iter()
            .map(|c| CiteChip {
                text: match &c.name {
                    Some(name) => format!("{name} skill:{}", c.id),
                    None => format!("skill:{}", c.id),
                },
                known: c.name.is_some(),
            })
            .collect();
        Some(StepNote {
            note: note.text,
            source: note.source,
            notice: note.notice,
            stale: note.stale.map(|s| stale_label(s.version, s.age_secs)),
            cites,
        })
    }

    pub async fn path_page(
        state: &AppState,
        sel: &Selected,
        step: Option<String>,
    ) -> Result<PathPageData, AppError> {
        let current = sel.history.current();
        let progress = progress(state, sel).await?;
        let wanted = step.as_deref().map(|text| position(current, text));
        let bad_step = !current.steps.is_empty() && matches!(wanted, Some(None));
        let n = match wanted {
            Some(Some(n)) => n,
            Some(None) => 1,
            None => next_position(current, &progress).unwrap_or(1),
        };
        let ctx = context(state, sel, &progress);
        Ok(PathPageData {
            goal: goal_label(&state.graph, &sel.profile.goal),
            version: current.number,
            rows: rows(current, &progress),
            selected: content(&ctx, &progress, n),
            bad_step,
        })
    }
}

/// The path page data for the selected profile. `step` is the raw `?step=` value.
#[leptos::server(prefix = "/api", endpoint = "path_page")]
pub async fn path_page(step: Option<String>) -> Result<PathPageData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::path_page(&state, &sel, step).await
    }
    .await
    .map_err(internal)
}

/// The Tutor note for the step with stable key `key` in the current version. `None` when the
/// key is not on it; the page then shows the graph note. Keyed by the step key, not its
/// position, so a version change cannot show another step's note.
#[leptos::server(name = GetStepNote, prefix = "/api", endpoint = "step_note")]
pub async fn step_note(key: String) -> Result<Option<StepNote>, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        let progress = server::progress(&state, &sel).await?;
        let ctx = server::context(&state, &sel, &progress);
        Ok::<_, super::server::AppError>(server::note(&state, &ctx, &key).await)
    }
    .await
    .map_err(internal)
}

/// The kind badge of a step.
#[component]
pub fn KindBadge(kind: Option<GapKind>) -> impl IntoView {
    let (label, variant) = kind_badge(kind);
    view! { <Badge variant=variant full=true>{label}</Badge> }
}

/// The state badge of a step.
#[component]
pub fn StateBadge(state: StateView) -> impl IntoView {
    let (label, variant) = state.badge();
    view! { <Badge variant=variant>{label}</Badge> }
}

fn link_label(link: &str) -> &'static str {
    if link.contains("/book/") {
        "The Rust Book"
    } else if link.contains("rust-by-example") {
        "Rust by Example"
    } else {
        "Reference"
    }
}

/// The body of a step: title, what you know, the Rust snippet, what differs (the Tutor note,
/// loaded in its own `Suspense` by `TutorNote`), the check question when `question` is set,
/// and the cited nodes with the reference link.
#[component]
pub fn StepDetails(content: StepContent, #[prop(optional)] question: bool) -> impl IntoView {
    let StepContent {
        key,
        title,
        anchor,
        fallback,
        ts_snippet,
        rust_snippet,
        question: text,
        chips,
        link,
        ..
    } = content;
    let known = match &anchor {
        Some(name) => format!("You know ({name})"),
        None => "In TypeScript".to_string(),
    };
    let ts_label = anchor.clone().unwrap_or_else(|| "TypeScript".to_string());
    let left = ts_snippet.map(|code| {
        view! {
            <div class="min-w-0 rounded-lg border-l-2 border-border bg-muted/50 p-3">
                <p class="mb-2 text-xs font-semibold text-muted-foreground">{known}</p>
                <CodeBlock label=ts_label code=code/>
            </div>
        }
    });
    let chips = chips
        .into_iter()
        .map(|chip| view! { <NodeChip text=chip/> })
        .collect_view();
    view! {
        <div class="min-w-0 space-y-4 p-5">
            <h2 class="text-xl font-semibold tracking-tight">{title}</h2>
            <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
                {left}
                <div class="min-w-0 rounded-lg border-l-2 border-primary bg-muted/50 p-3">
                    <p class="text-xs font-semibold text-primary">"What differs in Rust"</p>
                    {rust_snippet
                        .map(|code| {
                            view! {
                                <div class="mt-2">
                                    <CodeBlock label="Rust".to_string() code=code/>
                                </div>
                            }
                        })}
                    <TutorNote key=key fallback=fallback/>
                </div>
            </div>
            {question
                .then(|| {
                    view! {
                        <div class="rounded-lg border p-3">
                            <p class="text-xs font-semibold text-muted-foreground">"Check question"</p>
                            <p class="mt-1 text-sm">{inline_code(text)}</p>
                        </div>
                    }
                })}
            <div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                "Closes"
                {chips}
                {link
                    .map(|href| {
                        let label = link_label(&href);
                        view! {
                            <span aria-hidden="true">"·"</span>
                            <a
                                href=href
                                class="inline-flex max-lg:min-h-11 items-center underline underline-offset-4 hover:text-foreground"
                            >
                                {label}
                            </a>
                        }
                    })}
            </div>
        </div>
    }
    .into_any()
}

/// The Tutor note of the step with stable key `key`, in its own `Resource` and `Suspense`, so
/// the step card shows at once and the note follows when the agent answers. While it loads
/// a skeleton line says so; if the note request itself fails, or the key is no longer on the
/// path, the graph note `fallback` shows, labelled `source: graph` (INV-4). With JavaScript
/// off the server streams the note into the page in order (INV-5).
#[component]
pub fn TutorNote(key: String, fallback: String) -> impl IntoView {
    let data = Resource::new(move || key.clone(), step_note);
    let skeleton = || {
        view! {
            <div class="mt-2 space-y-1.5" role="status" aria-live="polite" data-slot="note-skeleton">
                <p class="text-xs text-muted-foreground">"Tutor is writing a note..."</p>
                <div class="h-3 w-full animate-pulse rounded bg-muted" aria-hidden="true"></div>
                <div class="h-3 w-2/3 animate-pulse rounded bg-muted" aria-hidden="true"></div>
            </div>
        }
    };
    view! {
        <Suspense fallback=skeleton>
            {move || {
                let fallback = fallback.clone();
                Suspend::new(async move {
                    let note = match data.await {
                        Ok(Some(note)) => note,
                        Ok(None) | Err(_) => StepNote::graph(fallback),
                    };
                    view! { <NoteBody note=note/> }.into_any()
                })
            }}
        </Suspense>
    }
}

#[component]
fn NoteBody(note: StepNote) -> impl IntoView {
    let StepNote {
        note,
        source,
        notice,
        stale,
        cites,
    } = note;
    let alert = notice.filter(|n| n.is_alert()).map(|n| {
        view! {
            <div class="mt-2">
                <Alert variant="warning">{n.message()}</Alert>
            </div>
        }
    });
    let line = notice
        .filter(|n| !n.is_alert())
        .map(|n| view! { <p class="mt-2 text-xs text-muted-foreground">{n.message()}</p> });
    let cites = (!cites.is_empty()).then(|| {
        let chips = cites
            .into_iter()
            .map(|c| {
                if c.known {
                    view! { <NodeChip text=c.text/> }.into_any()
                } else {
                    view! {
                        <span class="inline-flex flex-wrap items-center gap-1">
                            <NodeChip text=c.text/>
                            <span class="text-[11px] text-warning">"Not in the skill graph."</span>
                        </span>
                    }
                    .into_any()
                }
            })
            .collect_view();
        view! {
            <div class="mt-2 flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                "Cites"
                {chips}
            </div>
        }
    });
    view! {
        {alert}
        <div class="mt-2 flex flex-wrap items-center gap-2" data-slot="tutor-note">
            <p class="text-xs font-semibold text-muted-foreground">"Tutor note"</p>
            <SourceBadge name=source.as_str()/>
            {stale.map(|label| view! { <span class="text-[11px] text-muted-foreground">{label}</span> })}
        </div>
        <p class="mt-1 text-sm">{inline_code(note)}</p>
        {line}
        {cites}
    }
    .into_any()
}

/// The left border colour of a map tile, by kind.
fn kind_border(kind: Option<GapKind>) -> &'static str {
    match kind {
        Some(GapKind::Transfers) => "border-l-success",
        Some(GapKind::FalseFriend) => "border-l-warning",
        Some(GapKind::New) => "border-l-info",
        None => "border-l-border",
    }
}

fn state_text(state: &StateView) -> &'static str {
    match state {
        StateView::Done => "text-success",
        StateView::Next => "text-primary",
        StateView::PendingReview => "text-warning",
        _ => "text-muted-foreground",
    }
}

/// The fixed alert for an `?error=` code on `/path`. A check posted for a step key that is
/// no longer on the path lands here with `invalid` (INV-4).
fn path_error(code: &str) -> Option<Flash> {
    match code {
        "invalid" => Some(Flash::error(
            "That step is no longer on your path. Nothing was saved.",
        )),
        _ => check_error(code),
    }
}

/// `/path`.
#[component]
pub fn PathPage() -> impl IntoView {
    let actions = expect_context::<Actions>();
    let query = use_query_map();
    let step = move || query.with(|q| q.get("step"));
    let data = Resource::new(move || (actions.version(), step()), |(_, s)| path_page(s));
    let flash = move || query.with(|q| q.get("error").and_then(|code| path_error(&code)));
    view! {
        <Shell nav=Nav::Path title="Path">
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(page) => view! { <PathBody page=page flash=flash()/> }.into_any(),
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

/// The Tutor entry links under a step: they open the Tutor with the step as context and the
/// composer pre-filled (REQ-30).
#[component]
pub fn AskLinks(base: &'static str, n: usize) -> impl IntoView {
    let link = |action: &str| format!("{base}?step={n}&tutor={action}");
    let class = crate::ui::button_classes(ButtonVariant::Outline, ButtonSize::Sm);
    view! {
        <div class="flex flex-wrap gap-2 border-t px-5 py-3" data-slot="ask-links">
            <a href=link("ask") class=class.clone()>
                <Icon name="chat" class="size-3.5"/>
                "Ask about this step"
            </a>
            <a href=link("skip") class=class.clone()>"I already know this"</a>
            <a href=link("explain") class=class>"Explain in my terms"</a>
        </div>
    }
}

#[component]
fn PathBody(page: PathPageData, flash: Option<Flash>) -> impl IntoView {
    let PathPageData {
        goal,
        version,
        rows,
        selected,
        bad_step,
    } = page;
    let count = rows.len();
    let selected_n = selected.as_ref().map(|s| s.n);
    let tiles = rows
        .into_iter()
        .map(|row| {
            let (label, _) = row.state.badge();
            let current = Some(row.n) == selected_n;
            let ring = if current { "ring-2 ring-ring" } else { "shadow-sm" };
            let tone = match row.state {
                StateView::Done | StateView::Skipped(_) => "bg-muted/60",
                _ => "bg-card",
            };
            let class = format!(
                "flex min-h-14 flex-col justify-center rounded-md border border-l-4 px-3 py-1.5 hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {} {tone} {ring}",
                kind_border(row.kind)
            );
            let (kind, _) = kind_badge(row.kind);
            let aria = format!("Step {}, {}, {}, {label}", row.n, row.title, kind);
            let skipped = match &row.state {
                StateView::Skipped(reason) => Some(reason.clone()),
                _ => None,
            };
            let title_class = if skipped.is_some() {
                "text-sm leading-tight line-through"
            } else {
                "text-sm leading-tight"
            };
            view! {
                <li class="min-w-0">
                    <a
                        href=format!("/path?step={}", row.n)
                        class=class
                        aria-label=aria
                        aria-current=current.then_some("step")
                    >
                        <span class=format!("text-[11px] font-semibold {}", state_text(&row.state))>
                            {format!("{} · {label}", row.n)}
                        </span>
                        <span class=title_class>{row.title}</span>
                        {skipped.map(|r| view! { <span class="text-[11px] text-muted-foreground">{r}</span> })}
                    </a>
                </li>
            }
        })
        .collect_view();
    let body = match selected {
        None => view! {
            <Card>
                <div class="p-5 text-sm">
                    <p>"No steps yet. "</p>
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
        Some(content) => {
            let n = content.n;
            let total = content.total;
            let kind = content.kind;
            let state = content.state.clone();
            let check = format!("/path/steps/{n}/check");
            view! {
                <Card>
                    <div id=format!("step-{n}") class="flex flex-wrap items-center gap-2 border-b px-5 py-3">
                        <span class="text-xs text-muted-foreground">{format!("Step {n} of {total}")}</span>
                        <KindBadge kind=kind/>
                        <StateBadge state=state/>
                    </div>
                    <StepDetails content=content question=true/>
                    <div class="flex flex-wrap gap-2 border-t px-5 py-3">
                        <a href=check class=crate::ui::button_classes(ButtonVariant::Default, ButtonSize::Default)>
                            "Answer the check question"
                        </a>
                    </div>
                    <AskLinks base="/path" n=n/>
                </Card>
            }
            .into_any()
        }
    };
    view! {
        <div class="mb-6 flex flex-wrap items-end gap-3">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight">"Your path"</h1>
                <p class="mt-1 text-sm text-muted-foreground">
                    {format!("{goal} · version {version} · {count} steps · prerequisites first")}
                </p>
            </div>
            <LinkButton href="/path/versions" variant=ButtonVariant::Outline size=ButtonSize::Sm>
                "Versions"
            </LinkButton>
        </div>
        {flash
            .map(|f| {
                view! {
                    <div class="mb-6">
                        <Alert variant=f.variant>{f.message}</Alert>
                    </div>
                }
            })}
        {bad_step
            .then(|| {
                view! {
                    <div class="mb-6">
                        <Alert variant="destructive">
                            "That step is not on your path. Showing the first step."
                        </Alert>
                    </div>
                }
            })}
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
                <span class="inline-flex items-center gap-1">
                    <span class="h-3 w-1 rounded-sm bg-warning" aria-hidden="true"></span>
                    "False friend"
                </span>
                <span class="inline-flex items-center gap-1">
                    <span class="h-3 w-1 rounded-sm bg-info" aria-hidden="true"></span>
                    "New"
                </span>
                <span class="inline-flex items-center gap-1">
                    <span class="h-3 w-1 rounded-sm bg-success" aria-hidden="true"></span>
                    "Transfers"
                </span>
                <span class="inline-flex items-center gap-1">
                    <span class="h-3 w-1 rounded-sm bg-border" aria-hidden="true"></span>
                    "Skill"
                </span>
                <span class="ml-auto">"In order: prerequisites first"</span>
                <SourceBadge name="graph"/>
            </div>
            <ol class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3" aria-label="Path map">
                {tiles}
            </ol>
            {body}
        </div>
    }
}
