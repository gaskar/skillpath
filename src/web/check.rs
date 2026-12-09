//! `/path/steps/:n/check`: the step check, with the `submit_check` server function.
//!
//! The form posts the stable step key, so a version change between render and post cannot
//! misfile evidence; the server finds the key in the current version and redirects to the
//! check page at its current position with a fixed result or error code. The grade comes
//! through the `Tutor` trait (decision D4); every answer is appended to the evidence log with
//! its feedback and source. With the agent on, a non-empty explanation is reviewed by the
//! agent; a failed review is stored as pending, and `retry_review` grades it again. The
//! multiple-choice outcome alone decides whether the step is done (REQ-28).

use leptos::prelude::*;
use leptos_router::hooks::{use_params_map, use_query_map};
use serde::{Deserialize, Serialize};

use super::path::{KindBadge, StateBadge, StateView, StepContent, StepDetails, check_error};
use super::profile::ServerError;
use super::{Flash, Source};
use crate::app::{Actions, Nav, Shell};
use crate::ui::{
    Alert, Badge, Button, ButtonSize, ButtonVariant, Card, SourceBadge, button_classes, inline_code,
};

/// The most characters an explanation may have.
pub const EXPLANATION_MAX: usize = 500;

/// The agent's verdict on an explanation, as the card shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerdictView {
    Sound,
    Partial,
    Wrong,
}

impl VerdictView {
    pub fn badge(self) -> (&'static str, &'static str) {
        match self {
            VerdictView::Sound => ("Sound", "success"),
            VerdictView::Partial => ("Partly right", "warning"),
            VerdictView::Wrong => ("Not right", "destructive"),
        }
    }
}

/// The latest review of the shown explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewView {
    Graded {
        verdict: VerdictView,
        feedback: String,
        source: Source,
    },
    /// Grading failed; `evidence` is the row id the Retry grading form posts.
    Pending { evidence: i64 },
    /// The agent declined the explanation as out of scope (decision D8): no Retry.
    Declined,
}

/// The latest stored answer to a step, as the result card shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestAnswer {
    pub correct: bool,
    /// The text of the chosen option.
    pub choice: Option<String>,
    pub feedback: String,
    pub source: Source,
    pub explanation: Option<String>,
    /// The agent's review of the explanation, when there is one.
    pub review: Option<ReviewView>,
}

/// A step check: the step, its options and the latest answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckStep {
    pub content: StepContent,
    pub options: Vec<String>,
    pub latest: Option<LatestAnswer>,
    /// The first step still to do (position and title), for the "Next step" link.
    pub next: Option<(usize, String)>,
}

/// The check page data; `step` is `None` when `:n` names no step of the current version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckPageData {
    pub step: Option<CheckStep>,
}

#[cfg(feature = "ssr")]
mod server {
    //! Grading, storing and reading back check answers and their reviews.

    use std::collections::HashMap;

    use super::{CheckStep, LatestAnswer, ReviewView, VerdictView};
    use crate::agent::{Review, Verdict, check};
    use crate::db::{Answer, ReviewStatus, StoredReview};
    use crate::path::Step;
    use crate::progress::{Evidence, Outcome};
    use crate::web::path::server::{Progress, content, context, next_position, position, progress};
    use crate::web::server::{AppError, AppState, Selected, tutor_context};

    fn review_view(review: &StoredReview) -> Option<ReviewView> {
        match review.status {
            ReviewStatus::Pending => Some(ReviewView::Pending {
                evidence: review.evidence_id,
            }),
            ReviewStatus::Declined => Some(ReviewView::Declined),
            ReviewStatus::Graded => {
                let verdict = match review.verdict.as_deref().and_then(Verdict::parse)? {
                    Verdict::Sound => VerdictView::Sound,
                    Verdict::Partial => VerdictView::Partial,
                    Verdict::Wrong => VerdictView::Wrong,
                };
                Some(ReviewView::Graded {
                    verdict,
                    feedback: review.feedback.clone().unwrap_or_default(),
                    source: review.source.unwrap_or(crate::web::Source::Agent),
                })
            }
        }
    }

    async fn latest(
        state: &AppState,
        step: &Step,
        progress: &Progress,
        reviews: &HashMap<i64, StoredReview>,
    ) -> Option<LatestAnswer> {
        let answer = progress
            .answers
            .iter()
            .rev()
            .find(|a| a.evidence.step == step.key)?;
        let options = check(step).options;
        let choice = answer
            .choice
            .and_then(|c| usize::try_from(c).ok())
            .filter(|c| *c < options.len());
        let correct = answer.evidence.outcome == Outcome::Correct;
        let (feedback, source) = match (&answer.feedback, answer.source, choice) {
            (Some(feedback), Some(source), _) => (feedback.clone(), source),
            // Rows from before story 4 carry no feedback: grade again from the graph.
            (_, _, Some(c)) => {
                let grade = state.tutor.grade(step, c).await;
                (grade.feedback, grade.source)
            }
            _ => (String::new(), crate::web::Source::Graph),
        };
        Some(LatestAnswer {
            correct,
            choice: choice.map(|c| options[c].clone()),
            feedback,
            source,
            explanation: answer.note.clone(),
            review: reviews.get(&answer.id).and_then(review_view),
        })
    }

    pub async fn check_page(
        state: &AppState,
        sel: &Selected,
        n: &str,
    ) -> Result<Option<CheckStep>, AppError> {
        let current = sel.history.current();
        let Some(n) = position(current, n) else {
            return Ok(None);
        };
        let progress = progress(state, sel).await?;
        let reviews = state.db.load_reviews(sel.id).await?;
        let step = &current.steps[n - 1];
        let ctx = context(state, sel, &progress);
        let Some(content) = content(state, &ctx, &progress, n).await else {
            return Ok(None);
        };
        let next =
            next_position(current, &progress).map(|m| (m, current.steps[m - 1].title.clone()));
        Ok(Some(CheckStep {
            content,
            options: check(step).options,
            latest: latest(state, step, &progress, &reviews).await,
            next,
        }))
    }

    /// Stores the outcome of a review: a graded or pending row; nothing when unavailable.
    async fn store_review(
        state: &AppState,
        evidence_id: i64,
        review: Review,
    ) -> Result<(), AppError> {
        let stored = match review {
            Review::Graded {
                verdict,
                feedback,
                source,
            } => StoredReview {
                evidence_id,
                status: ReviewStatus::Graded,
                verdict: Some(verdict.as_str().to_string()),
                feedback: Some(feedback),
                source: Some(source),
            },
            Review::Pending(crate::web::Notice::OutOfScope) => StoredReview {
                evidence_id,
                status: ReviewStatus::Declined,
                verdict: None,
                feedback: None,
                source: Some(crate::web::Source::Agent),
            },
            Review::Pending(_) => StoredReview {
                evidence_id,
                status: ReviewStatus::Pending,
                verdict: None,
                feedback: None,
                source: None,
            },
            Review::Unavailable => return Ok(()),
        };
        state.db.append_review(&stored).await?;
        Ok(())
    }

    fn result_code(outcome: Outcome) -> &'static str {
        if outcome == Outcome::Correct {
            "correct"
        } else {
            "wrong"
        }
    }

    /// Grades and stores one check answer, and returns the redirect target.
    pub async fn submit(
        state: &AppState,
        sel: &Selected,
        key: &str,
        choice: &str,
        explanation: &str,
    ) -> Result<String, AppError> {
        let current = sel.history.current();
        let Some(index) = current.steps.iter().position(|s| s.key.as_str() == key) else {
            return Ok("/path?error=invalid".to_string());
        };
        let (n, step) = (index + 1, &current.steps[index]);
        let page = format!("/path/steps/{n}/check");
        let options = check(step).options.len();
        let Some(choice) = choice.trim().parse::<usize>().ok().filter(|c| *c < options) else {
            return Ok(format!("{page}?error=invalid"));
        };
        let explanation = explanation.trim();
        if explanation.chars().count() > super::EXPLANATION_MAX {
            return Ok(format!("{page}?error=long"));
        }
        // INV-2: the multiple-choice outcome comes from the graph, whatever the review says.
        let grade = state.tutor.grade(step, choice).await;
        let answer = Answer {
            id: 0,
            evidence: Evidence {
                version: current.number,
                step: step.key.clone(),
                outcome: grade.outcome,
            },
            choice: u32::try_from(choice).ok(),
            note: (!explanation.is_empty()).then(|| explanation.to_string()),
            feedback: Some(grade.feedback),
            source: Some(grade.source),
        };
        // Store the answer first, so a review that fails or a dropped request never loses
        // it, and the review's context includes the answer being graded.
        let id = state.db.append_evidence(sel.id, &answer).await?;
        if !explanation.is_empty() {
            let ctx = tutor_context(state, sel, state.db.load_evidence(sel.id).await?);
            let review = state.tutor.review(&ctx, step, choice, explanation).await;
            store_review(state, id, review).await?;
        }
        Ok(format!("{page}?result={}", result_code(grade.outcome)))
    }

    /// Grades a stored explanation again and appends the new review row.
    pub async fn retry(
        state: &AppState,
        sel: &Selected,
        evidence: &str,
    ) -> Result<String, AppError> {
        const INVALID: &str = "/path?error=invalid";
        let Ok(id) = evidence.trim().parse::<i64>() else {
            return Ok(INVALID.to_string());
        };
        let answers = state.db.load_evidence(sel.id).await?;
        let Some(answer) = answers.iter().find(|a| a.id == id).cloned() else {
            return Ok(INVALID.to_string());
        };
        let current = sel.history.current();
        let Some(index) = current
            .steps
            .iter()
            .position(|s| s.key == answer.evidence.step)
        else {
            return Ok(INVALID.to_string());
        };
        let step = &current.steps[index];
        let choice = answer
            .choice
            .and_then(|c| usize::try_from(c).ok())
            .filter(|c| *c < check(step).options.len());
        let (Some(choice), Some(explanation)) = (choice, answer.note.as_deref()) else {
            return Ok(INVALID.to_string());
        };
        let ctx = tutor_context(state, sel, answers.clone());
        let review = state.tutor.review(&ctx, step, choice, explanation).await;
        store_review(state, id, review).await?;
        Ok(format!(
            "/path/steps/{}/check?result={}",
            index + 1,
            result_code(answer.evidence.outcome)
        ))
    }
}

/// The check page data for the step at position `n` of the current version.
#[leptos::server(prefix = "/api", endpoint = "check_page")]
pub async fn check_page(n: String) -> Result<CheckPageData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        Ok(CheckPageData {
            step: server::check_page(&state, &sel, &n).await?,
        })
    }
    .await
    .map_err(internal)
}

/// Grades a check answer through the Tutor, appends it to the evidence log, and redirects
/// to the check page with the result code.
#[leptos::server(prefix = "/api", endpoint = "submit_check")]
pub async fn submit_check(
    #[server(default)] step: String,
    #[server(default)] choice: String,
    #[server(default)] explanation: String,
) -> Result<(), ServerFnError> {
    use super::server::{finish_action, selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::submit(&state, &sel, &step, &choice, &explanation).await
    }
    .await;
    finish_action(result, "/path")
}

/// Grades a stored explanation again through the Tutor and redirects to its check page
/// (REQ-28). Works as a plain form post with JavaScript off.
#[leptos::server(prefix = "/api", endpoint = "retry_review")]
pub async fn retry_review(#[server(default)] evidence: String) -> Result<(), ServerFnError> {
    use super::server::{finish_action, selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::retry(&state, &sel, &evidence).await
    }
    .await;
    finish_action(result, "/path")
}

/// `/path/steps/:n/check`.
#[component]
pub fn CheckPage() -> impl IntoView {
    let actions = expect_context::<Actions>();
    let params = use_params_map();
    let query = use_query_map();
    let n = move || params.with(|p| p.get("n").unwrap_or_default());
    let data = Resource::new(move || (actions.version(), n()), |(_, n)| check_page(n));
    let flash = move || query.with(|q| q.get("error").and_then(|code| check_error(&code)));
    let result = move || query.with(|q| q.get("result"));
    view! {
        <Shell nav=Nav::Path title="Check">
            <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Ok(CheckPageData { step: Some(step) }) => {
                            view! { <CheckBody step=step flash=flash() result=result()/> }.into_any()
                        }
                        Ok(CheckPageData { step: None }) => view! { <NoSuchStep/> }.into_any(),
                        Err(_) => view! { <ServerError/> }.into_any(),
                    }
                })}
            </Suspense>
        </Shell>
    }
}

#[component]
fn NoSuchStep() -> impl IntoView {
    view! {
        <h1 class="mb-6 text-2xl font-semibold tracking-tight">"Check"</h1>
        <Alert variant="destructive">"That step is not on your path."</Alert>
        <p class="mt-4">
            <a href="/path" class="inline-flex max-lg:min-h-11 items-center text-sm font-medium text-primary underline-offset-4 hover:underline">
                "Back to your path"
            </a>
        </p>
    }
}

#[component]
fn CheckBody(step: CheckStep, flash: Option<Flash>, result: Option<String>) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let CheckStep {
        content,
        options,
        latest,
        next,
    } = step;
    let n = content.n;
    let total = content.total;
    let key = content.key.clone();
    let title = content.title.clone();
    let question = content.question.clone();
    let kind = content.kind;
    let state = content.state.clone();
    let already_done = state == StateView::Done;
    let bad_result =
        matches!(result.as_deref(), Some(code) if code != "correct" && code != "wrong");
    let shown = latest.filter(|_| matches!(result.as_deref(), Some("correct" | "wrong")));
    let shown_correct = shown.as_ref().is_some_and(|a| a.correct);
    let options = options
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            view! {
                <label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-md border px-3 py-2 text-sm hover:bg-accent">
                    <input type="radio" name="choice" value=i.to_string() required=true class="size-4 shrink-0 accent-primary"/>
                    <span class="min-w-0">{inline_code(text)}</span>
                </label>
            }
        })
        .collect_view();
    let result_card = shown.map(|answer| {
        let review_badges = match &answer.review {
            Some(ReviewView::Graded { verdict, source, .. }) => {
                let (label, variant) = verdict.badge();
                let source = *source;
                Some(view! {
                    <Badge variant=variant>{label}</Badge>
                    <SourceBadge name=source.as_str()/>
                }
                .into_any())
            }
            Some(ReviewView::Pending { .. }) => {
                Some(view! { <Badge variant="warning">"Pending review"</Badge> }.into_any())
            }
            Some(ReviewView::Declined) => {
                Some(view! { <Badge variant="outline">"Not graded"</Badge> }.into_any())
            }
            None => None,
        };
        let review_body = match answer.review.clone() {
            Some(ReviewView::Graded { feedback, .. }) => {
                view! { <p class="text-sm">{inline_code(feedback)}</p> }.into_any()
            }
            Some(ReviewView::Pending { evidence }) => view! {
                <p class="text-sm text-muted-foreground">
                    "We could not grade it now. Your answer is stored and is not lost."
                </p>
                <ActionForm action=actions.retry_review attr:class="inline">
                    <input type="hidden" name="evidence" value=evidence.to_string()/>
                    <Button variant=ButtonVariant::Outline size=ButtonSize::Sm>"Retry grading"</Button>
                </ActionForm>
            }
            .into_any(),
            Some(ReviewView::Declined) => view! {
                <Alert variant="info">{crate::web::SCOPE_NOTICE}</Alert>
            }
            .into_any(),
            None => view! {
                <p class="text-xs text-muted-foreground">
                    "Stored with your answer. The agent grades explanations when it is on."
                </p>
            }
            .into_any(),
        };
        let (label, variant, border) = if answer.correct {
            ("Correct", "success", "border-success/40")
        } else {
            ("Not quite", "destructive", "border-destructive/40")
        };
        let footer = if answer.correct {
            let next_link = next.clone().map(|(m, next_title)| {
                view! {
                    <a
                        href=format!("/path/steps/{m}/check")
                        class=format!("{} ml-auto", button_classes(ButtonVariant::Default, ButtonSize::Default))
                    >
                        {format!("Next step: {next_title}")}
                    </a>
                }
            });
            view! {
                <span class="text-sm font-medium text-success">{format!("Step {n} is done.")}</span>
                {next_link}
            }
            .into_any()
        } else if already_done {
            view! {
                <span class="text-sm text-muted-foreground">
                    "An earlier correct answer keeps this step done."
                </span>
            }
            .into_any()
        } else {
            view! {
                <span class="text-sm text-muted-foreground">
                    "The step stays open. Try again below when you are ready."
                </span>
            }
            .into_any()
        };
        view! {
            <section class=format!("rounded-xl border bg-card text-card-foreground shadow-sm {border}")>
                <div class="space-y-3 p-5">
                    <div class="flex flex-wrap items-center gap-2">
                        <Badge variant=variant>{label}</Badge>
                        <SourceBadge name=answer.source.as_str()/>
                    </div>
                    {answer.choice.map(|c| view! { <p class="text-sm">"Your answer: " <span class="font-medium">{c}</span></p> })}
                    <p class="text-sm">{inline_code(answer.feedback)}</p>
                    {answer
                        .explanation
                        .map(|text| {
                            view! {
                                <div class="space-y-2">
                                    <div class="flex flex-wrap items-center gap-2">
                                        <p class="text-sm font-semibold">"Your explanation"</p>
                                        {review_badges}
                                    </div>
                                    <p class="break-words rounded-md bg-muted px-3 py-2 text-sm italic">{text}</p>
                                    {review_body}
                                </div>
                            }
                        })}
                </div>
                <div class="flex flex-wrap items-center gap-3 border-t px-5 py-3">{footer}</div>
            </section>
        }
    });
    let submit_label = match result_card.as_ref().map(|_| shown_correct) {
        Some(true) => "Answer again",
        Some(false) => "Try again",
        None => "Check answer",
    };
    view! {
        <div class="mb-6 flex flex-wrap items-end gap-3">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight">{format!("Check: {title}")}</h1>
                <p class="mt-1 text-sm text-muted-foreground">
                    "Multiple choice is graded from the graph straight away."
                </p>
            </div>
            <a
                href=format!("/path?step={n}")
                class=button_classes(ButtonVariant::Outline, ButtonSize::Sm)
            >
                "Back to path"
            </a>
        </div>
        {flash
            .map(|f| {
                view! {
                    <div class="mb-6">
                        <Alert variant=f.variant>{f.message}</Alert>
                    </div>
                }
            })}
        {bad_result
            .then(|| {
                view! {
                    <div class="mb-6">
                        <Alert variant="info">"That check result is not known. Answer the question below."</Alert>
                    </div>
                }
            })}
        <div class="space-y-6">
            {result_card}
            <Card>
                <ActionForm action=actions.submit_check attr:class="min-w-0 space-y-4 p-5">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="text-xs text-muted-foreground">{format!("Step {n} of {total}")}</span>
                        <KindBadge kind=kind/>
                        <StateBadge state=state/>
                    </div>
                    <fieldset class="space-y-2">
                        <legend class="mb-2 text-sm font-medium">{inline_code(question)}</legend>
                        {options}
                    </fieldset>
                    <div class="space-y-1.5">
                        <label for="explanation" class="text-sm font-medium">
                            "Why? "
                            <span class="font-normal text-muted-foreground">"(optional, up to 500 characters)"</span>
                        </label>
                        <textarea
                            id="explanation"
                            name="explanation"
                            maxlength="500"
                            rows="3"
                            class="flex w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        ></textarea>
                    </div>
                    <input type="hidden" name="step" value=key/>
                    <Button>{submit_label}</Button>
                </ActionForm>
            </Card>
            <Card>
                <StepDetails content=content/>
            </Card>
        </div>
    }
}
