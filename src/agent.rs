//! The Tutor seam (decision D4): every note and grade the web layer shows comes through the
//! [`Tutor`] trait, never from a concrete tutor.
//!
//! We own the trait instead of porting LangChain or adopting rig-core (see the tech
//! evaluation). [`OfflineTutor`] is the only implementation today: it works from the
//! transfer table and the skill graph, never fails, and labels everything `source: graph`.
//! Story 4 adds `ClaudeTutor` behind the same trait, with the bounded tool loop and the
//! offline fallback; the web layer does not change when it lands.
//!
//! The Tutor only words notes and grades. Which steps exist, their order, their states and
//! the right answer of a check come from `path`, `progress`, `transfer` and the graph
//! (INV-2). Server only: this module is not part of the WASM bundle.

use std::future::Future;
use std::pin::Pin;

use crate::path::Step;
use crate::progress::Outcome;
use crate::transfer::GapKind;
use crate::web::Source;

/// A boxed `Send` future returned by the [`Tutor`] methods, so the trait stays object-safe
/// and can live in the app state as `Arc<dyn Tutor>`.
pub type TutorFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A note about a step: what differs in Rust, worded for the learner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub source: Source,
}

/// The grade of a multiple-choice check answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grade {
    pub outcome: Outcome,
    /// One or two sentences shown with the result.
    pub feedback: String,
    pub source: Source,
}

/// Writes notes and grades check answers. Infallible: a tutor that can fail (story 4's
/// `ClaudeTutor`) falls back to the graph answer itself and says so through [`Source`].
pub trait Tutor: Send + Sync {
    /// The "what differs" note for a step.
    fn note<'a>(&'a self, step: &'a Step) -> TutorFuture<'a, Note>;

    /// Grades the option at index `choice` of the step's [`check`].
    fn grade<'a>(&'a self, step: &'a Step, choice: usize) -> TutorFuture<'a, Grade>;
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
    fn note_now(step: &Step) -> Note {
        let text = match step.concept {
            Some(concept) => concept.difference.to_string(),
            None => format!(
                "{} is a skill from the graph with no TypeScript counterpart in the transfer \
                 table. Work through it, then check it off.",
                step.title
            ),
        };
        Note {
            text,
            source: Source::Graph,
        }
    }

    fn grade_now(step: &Step, choice: usize) -> Grade {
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
    fn note<'a>(&'a self, step: &'a Step) -> TutorFuture<'a, Note> {
        Box::pin(async move { OfflineTutor::note_now(step) })
    }

    fn grade<'a>(&'a self, step: &'a Step, choice: usize) -> TutorFuture<'a, Grade> {
        Box::pin(async move { OfflineTutor::grade_now(step, choice) })
    }
}

#[cfg(test)]
mod tests {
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

    fn block<T>(future: TutorFuture<'_, T>) -> T {
        tokio::runtime::Builder::new_current_thread()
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
        let note = block(tutor.note(step));
        assert_eq!(note.text, concept.difference);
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
        assert_eq!(block(tutor.note(step)).source, Source::Graph);
    }
}
