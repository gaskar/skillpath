//! The Tutor seam (decision D4): every note and grade the web layer shows comes through the
//! [`Tutor`] trait, never from a concrete tutor.
//!
//! We own the trait instead of porting LangChain or adopting rig-core (see the tech
//! evaluation). [`OfflineTutor`] works from the transfer table and the skill graph, never
//! fails, and labels everything `source: graph`. [`ClaudeTutor`] calls the Claude Messages
//! API with a bounded loop of read-only tools ([`tools`]) and falls back to the graph or its
//! note cache on every failure, labelled with its [`Source`] and a [`Notice`].
//!
//! The Tutor only words notes and grades explanations. Which steps exist, their order, their
//! states and the right answer of a check come from `path`, `progress`, `transfer` and the
//! graph (INV-2), and no tutor writes state (INV-1). Server only: this module is not part of
//! the WASM bundle.

pub mod claude;
pub mod model;
pub mod tools;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::db::{Answer, ProfileId};
use crate::graph::{SkillGraph, SkillId};
use crate::path::{PathHistory, Step};
use crate::profile::Profile;
use crate::progress::Outcome;
use crate::transfer::GapKind;
pub use crate::web::{Notice, Source};

pub use claude::{ClaudeTutor, Fault};

/// A boxed `Send` future returned by the [`Tutor`] methods, so the trait stays object-safe
/// and can live in the app state as `Arc<dyn Tutor>`.
pub type TutorFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What the tutor may read about the selected profile: built once per request from the
/// stored profile, its path history and its evidence log. Tools only read it.
#[derive(Debug, Clone)]
pub struct TutorContext {
    pub profile_id: ProfileId,
    pub profile: Profile,
    pub history: PathHistory,
    pub answers: Vec<Answer>,
    pub graph: Arc<SkillGraph>,
}

/// A skill id the agent cited, with its graph name, or `None` when it is not in the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cite {
    pub id: u32,
    pub name: Option<String>,
}

impl Cite {
    pub fn check(graph: &SkillGraph, id: u32) -> Cite {
        let id_ = SkillId(id);
        Cite {
            id,
            name: graph.contains(id_).then(|| graph.name(id_)),
        }
    }
}

/// A cached agent note shown after a failure: the path version it was written for and its
/// age.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale {
    pub version: u32,
    pub age_secs: u64,
}

/// A note about a step: what differs in Rust, worded for the learner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub source: Source,
    /// Skill ids the agent cited (empty for graph notes).
    pub cites: Vec<Cite>,
    /// Why the agent's answer is not shown, when it failed.
    pub notice: Option<Notice>,
    /// Set when the note is a cached agent note from an earlier call.
    pub stale: Option<Stale>,
}

impl Note {
    /// A graph note with no notice.
    pub fn graph(text: String) -> Note {
        Note {
            text,
            source: Source::Graph,
            cites: Vec::new(),
            notice: None,
            stale: None,
        }
    }
}

/// The grade of a multiple-choice check answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grade {
    pub outcome: Outcome,
    /// One or two sentences shown with the result.
    pub feedback: String,
    pub source: Source,
}

/// The agent's verdict on a free-text explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Sound,
    Partial,
    Wrong,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Sound => "sound",
            Verdict::Partial => "partial",
            Verdict::Wrong => "wrong",
        }
    }

    pub fn parse(text: &str) -> Option<Verdict> {
        match text {
            "sound" => Some(Verdict::Sound),
            "partial" => Some(Verdict::Partial),
            "wrong" => Some(Verdict::Wrong),
            _ => None,
        }
    }
}

/// The review of a free-text explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Review {
    /// Graded by the agent.
    Graded {
        verdict: Verdict,
        feedback: String,
        source: Source,
    },
    /// Grading failed; the answer is stored as pending review.
    Pending(Notice),
    /// This tutor does not grade explanations (offline).
    Unavailable,
}

/// Skill ids proposed for a free-text goal: graph ids to offer, ids absent from the graph to
/// flag, and the notice when the agent failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub known: Vec<SkillId>,
    pub unknown: Vec<u32>,
    pub source: Source,
    pub notice: Option<Notice>,
}

/// Whether the agent is answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentStatus {
    /// No agent: offline mode.
    Off,
    /// The last call answered.
    On,
    /// The last call failed, or a fault is injected.
    Offline,
}

/// Writes notes, grades check answers and reviews explanations. Infallible: a tutor that can
/// fail falls back to the graph answer itself and says so through [`Source`] and [`Notice`]
/// (INV-4).
pub trait Tutor: Send + Sync {
    /// The "what differs" note for a step of the current path.
    fn note<'a>(&'a self, ctx: &'a TutorContext, step: &'a Step) -> TutorFuture<'a, Note>;

    /// Grades the option at index `choice` of the step's [`check`]. Always from the graph.
    fn grade<'a>(&'a self, step: &'a Step, choice: usize) -> TutorFuture<'a, Grade>;

    /// Reviews a free-text explanation of the answer `choice`.
    fn review<'a>(
        &'a self,
        ctx: &'a TutorContext,
        step: &'a Step,
        choice: usize,
        explanation: &'a str,
    ) -> TutorFuture<'a, Review>;

    /// Graph skills for a free-text Role or Project goal; `None` when the agent is off.
    fn suggest_goal<'a>(
        &'a self,
        ctx: &'a TutorContext,
        goal: &'a str,
    ) -> TutorFuture<'a, Option<Suggestion>>;

    /// Whether the agent is off, answering or offline.
    fn status(&self) -> AgentStatus;
}

/// A step's check question: the transfer table's question for a concept step, or a
/// self-check for a graph-skill step, which has no question of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub question: String,
    pub options: Vec<String>,
    /// Index into `options` of the right answer.
    pub answer: usize,
}

/// The check for a step. Concept steps use the transfer table as is; a graph-skill step
/// (the grafted Rust node, every step of a non-Rust goal) gets a self-check, so the next
/// step can always be checked off.
pub fn check(step: &Step) -> Check {
    match step.concept {
        Some(concept) => Check {
            question: concept.question.to_string(),
            options: concept.options.iter().map(|o| o.to_string()).collect(),
            answer: concept.answer,
        },
        None => Check {
            question: format!("Have you worked through {}?", step.title),
            options: vec!["Yes, I can use it".to_string(), "Not yet".to_string()],
            answer: 0,
        },
    }
}

/// The tutor that needs no API key: notes and grades come straight from the transfer table
/// and the graph, labelled `source: graph`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OfflineTutor;

impl OfflineTutor {
    /// The graph note for a step: the transfer table's difference, or a generic line.
    pub fn note_now(step: &Step) -> Note {
        let text = match step.concept {
            Some(concept) => concept.difference.to_string(),
            None => format!(
                "{} is a skill from the graph with no TypeScript counterpart in the transfer \
                 table. Work through it, then check it off.",
                step.title
            ),
        };
        Note::graph(text)
    }

    /// The graph grade of a multiple-choice answer.
    pub fn grade_now(step: &Step, choice: usize) -> Grade {
        let check = check(step);
        let correct = choice == check.answer;
        let outcome = if correct {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        };
        let feedback = match (step.concept, correct) {
            (Some(concept), true) => format!(
                "\"{}\" is right. {}",
                check.options[check.answer], concept.difference
            ),
            (Some(concept), false) if concept.kind == GapKind::FalseFriend => format!(
                "That is the TypeScript instinct, and it does not hold here. {}",
                concept.difference
            ),
            (Some(concept), false) => format!("Not quite. {}", concept.difference),
            (None, true) => format!("{} is checked off.", step.title),
            (None, false) => format!(
                "The step stays open. Work through {}, then answer again.",
                step.title
            ),
        };
        Grade {
            outcome,
            feedback,
            source: Source::Graph,
        }
    }
}

impl Tutor for OfflineTutor {
    fn note<'a>(&'a self, _ctx: &'a TutorContext, step: &'a Step) -> TutorFuture<'a, Note> {
        Box::pin(async move { OfflineTutor::note_now(step) })
    }

    fn grade<'a>(&'a self, step: &'a Step, choice: usize) -> TutorFuture<'a, Grade> {
        Box::pin(async move { OfflineTutor::grade_now(step, choice) })
    }

    fn review<'a>(
        &'a self,
        _ctx: &'a TutorContext,
        _step: &'a Step,
        _choice: usize,
        _explanation: &'a str,
    ) -> TutorFuture<'a, Review> {
        Box::pin(async { Review::Unavailable })
    }

    fn suggest_goal<'a>(
        &'a self,
        _ctx: &'a TutorContext,
        _goal: &'a str,
    ) -> TutorFuture<'a, Option<Suggestion>> {
        Box::pin(async { None })
    }

    fn status(&self) -> AgentStatus {
        AgentStatus::Off
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gap::Gap;
    use crate::graph::SkillId;
    use crate::graph::tests::graph;
    use crate::path::PathVersion;
    use crate::profile::Goal;

    fn version() -> PathVersion {
        let gaps = vec![Gap::Skill(SkillId::RUST), Gap::Concept("ownership")];
        PathVersion::build(&graph(), 1, Goal::Stack(SkillId::RUST), gaps).expect("version")
    }

    /// Sam's context: the seeded profile, path v1 and no answers.
    pub(crate) fn context() -> TutorContext {
        let graph = Arc::new(graph());
        let profile = crate::profile::tests::sam();
        let history = PathHistory::new(&graph, &profile).expect("history");
        TutorContext {
            profile_id: 1,
            profile,
            history,
            answers: Vec::new(),
            graph,
        }
    }

    pub(crate) fn block<T>(future: TutorFuture<'_, T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn grades_concept_checks_from_the_transfer_table() {
        let v = version();
        let step = v
            .steps
            .iter()
            .find(|s| s.concept.is_some())
            .expect("concept step");
        let concept = step.concept.expect("concept");
        let tutor: &dyn Tutor = &OfflineTutor;
        let right = block(tutor.grade(step, concept.answer));
        assert_eq!(right.outcome, Outcome::Correct);
        assert_eq!(right.source, Source::Graph);
        let wrong = block(tutor.grade(step, (concept.answer + 1) % concept.options.len()));
        assert_eq!(wrong.outcome, Outcome::Incorrect);
        let instinct = wrong.feedback.contains("TypeScript instinct");
        assert_eq!(instinct, concept.kind == GapKind::FalseFriend);
        let ctx = context();
        let note = block(tutor.note(&ctx, step));
        assert_eq!(note.text, concept.difference);
        assert_eq!(
            block(tutor.review(&ctx, step, 0, "why")),
            Review::Unavailable
        );
        assert_eq!(block(tutor.suggest_goal(&ctx, "axum")), None);
        assert_eq!(tutor.status(), AgentStatus::Off);
        assert_eq!(note.source, Source::Graph);
    }

    #[test]
    fn skill_steps_get_a_self_check() {
        let v = version();
        let step = v
            .steps
            .iter()
            .find(|s| s.concept.is_none())
            .expect("skill step");
        let check = check(step);
        assert_eq!(check.question, "Have you worked through Rust?");
        assert_eq!(check.options.len(), 2);
        let tutor: &dyn Tutor = &OfflineTutor;
        assert_eq!(block(tutor.grade(step, 0)).outcome, Outcome::Correct);
        assert_eq!(block(tutor.grade(step, 1)).outcome, Outcome::Incorrect);
        assert_eq!(block(tutor.note(&context(), step)).source, Source::Graph);
    }
}
