//! The Tutor seam (decision D4): every note and grade the web layer shows comes through the
//! [`Tutor`] trait, never from a concrete tutor.
//!
//! We own the trait instead of porting LangChain or adopting rig-core (see the tech
//! evaluation). [`OfflineTutor`] works from the transfer table and the skill graph, never
//! fails, and labels everything `source: graph`. [`ClaudeTutor`] calls the Claude Messages
//! API with a bounded loop of read-only tools ([`tools`]) and falls back to the graph or its
//! note cache on every failure, labelled with its [`Source`] and a [`Notice`].
//!
//! The Tutor only words notes, grades explanations and answers chat turns. Which steps exist,
//! their order, their states and the right answer of a check come from `path`, `progress`,
//! `transfer` and the graph (INV-2), and no tutor writes state (INV-1): a chat reply may carry
//! one proposed [`PathEdit`], which only the learner's Accept post applies. [`graph_chat`] is
//! the chat answer with no agent, shared by `OfflineTutor` and every failed agent turn. Server
//! only: this module is not part of the WASM bundle.

pub mod claude;
pub mod model;
pub mod tools;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::{Answer, ProfileId};
use crate::graph::{SkillGraph, SkillId};
use crate::path::{PathEdit, PathHistory, Step};
use crate::profile::Profile;
use crate::progress::Outcome;
use crate::transfer::GapKind;
pub use crate::web::chat::ToolRow;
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

/// The most thread items a chat turn sends as memory (REQ-38).
pub const MEMORY_ITEMS: usize = 6;

/// An event of a running chat turn, sent as it happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEvent {
    /// A tool call finished.
    Tool(ToolRow),
}

/// Where a chat turn reports its events (the SSE handler reads the other end).
pub type ChatSink = tokio::sync::mpsc::UnboundedSender<ChatEvent>;

/// One chat turn: the learner's message, the step it is about, the thread so far and the
/// edits rejected in this thread.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatTurn {
    pub text: String,
    /// The 1-based position of the context step on the current path.
    pub context: Option<usize>,
    /// The thread before this message as `role: text` lines, oldest first. The last
    /// [`MEMORY_ITEMS`] are sent.
    pub memory: Vec<String>,
    /// Edits rejected in this thread: never proposed again.
    pub rejected: Vec<PathEdit>,
}

/// The answer to a chat turn. `proposal` is one validated, dry-run-able edit with its note
/// (the agent's text); it changes nothing until the learner accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReply {
    pub text: String,
    pub cites: Vec<Cite>,
    pub source: Source,
    /// Why the agent's answer is not shown, when the turn failed.
    pub notice: Option<Notice>,
    pub tools: Vec<ToolRow>,
    pub proposal: Option<(PathEdit, String)>,
    pub ms: u64,
}

/// Runs read-only tools for a turn, records a row per call and reports it to the sink.
pub struct Tap<'a> {
    pub rows: Vec<ToolRow>,
    sink: Option<&'a ChatSink>,
}

impl<'a> Tap<'a> {
    pub fn new(sink: Option<&'a ChatSink>) -> Tap<'a> {
        Tap {
            rows: Vec::new(),
            sink,
        }
    }

    /// Runs one tool, timed, and records its row.
    pub fn run(&mut self, ctx: &TutorContext, call: &tools::ToolCall) -> Result<Value, String> {
        let started = Instant::now();
        let out = tools::run(ctx, call);
        let row = ToolRow {
            name: call.name().to_string(),
            args: tools::args(call),
            result: tools::summary(call, &out),
            ok: out.is_ok(),
            ms: millis(started),
        };
        if let Some(sink) = self.sink {
            // The reader may be gone (the browser left); the turn still finishes and is stored.
            let _ = sink.send(ChatEvent::Tool(row.clone()));
        }
        self.rows.push(row);
        out
    }
}

/// Milliseconds since `started`.
pub fn millis(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The chat answer from the graph alone: runs the turn's pre-fetch tools (`read_step` for the
/// context step, `graph_search` for the text) and answers with the step's "what differs" text
/// and the best graph matches as cites. Never fails; labelled `source: graph`.
pub fn graph_chat(ctx: &TutorContext, turn: &ChatTurn, events: Option<&ChatSink>) -> ChatReply {
    let started = Instant::now();
    let mut tap = Tap::new(events);
    let step = turn
        .context
        .and_then(|n| ctx.history.current().steps.get(n.checked_sub(1)?));
    if let Some(n) = turn.context.filter(|_| step.is_some()) {
        let _ = tap.run(ctx, &tools::ToolCall::ReadStep { n });
    }
    let _ = tap.run(
        ctx,
        &tools::ToolCall::GraphSearch {
            text: turn.text.clone(),
        },
    );
    let hits: Vec<SkillId> = tools::search(&ctx.graph, &turn.text)
        .into_iter()
        .take(3)
        .collect();
    let names = || {
        hits.iter()
            .map(|id| ctx.graph.name(*id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let text = match step {
        Some(step) => OfflineTutor::note_now(step).text,
        None if !hits.is_empty() => format!(
            "The skill graph has these nodes for your question: {}. Pick a step and use /explain \
             or /quiz for more.",
            names()
        ),
        None => "The skill graph has no node that matches your question. Pick a step and use \
                 /explain or /quiz on it."
            .to_string(),
    };
    ChatReply {
        text,
        cites: hits
            .iter()
            .map(|id| Cite::check(&ctx.graph, id.0))
            .collect(),
        source: Source::Graph,
        notice: None,
        tools: tap.rows,
        proposal: None,
        ms: millis(started),
    }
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

    /// Answers one chat turn. Tool rows go to `events` as they finish. Every failure ends in
    /// the graph answer with a notice (INV-4).
    fn chat<'a>(
        &'a self,
        ctx: &'a TutorContext,
        turn: &'a ChatTurn,
        events: Option<&'a ChatSink>,
    ) -> TutorFuture<'a, ChatReply>;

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

    fn chat<'a>(
        &'a self,
        ctx: &'a TutorContext,
        turn: &'a ChatTurn,
        events: Option<&'a ChatSink>,
    ) -> TutorFuture<'a, ChatReply> {
        Box::pin(async move { graph_chat(ctx, turn, events) })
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
    fn the_offline_chat_is_the_graph_answer() {
        let ctx = context();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let turn = ChatTurn {
            text: "ownership".to_string(),
            context: Some(1),
            ..ChatTurn::default()
        };
        let reply = block(OfflineTutor.chat(&ctx, &turn, Some(&tx)));
        assert_eq!(reply.source, Source::Graph);
        assert_eq!(reply.notice, None);
        assert_eq!(reply.proposal, None);
        let step = &ctx.history.current().steps[0];
        assert_eq!(reply.text, OfflineTutor::note_now(step).text);
        let names: Vec<_> = reply.tools.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["read_step", "graph_search"]);
        assert!(matches!(rx.try_recv(), Ok(ChatEvent::Tool(_))));
        // No context: search hits only.
        let reply = block(OfflineTutor.chat(
            &ctx,
            &ChatTurn {
                text: "Rust".into(),
                ..ChatTurn::default()
            },
            None,
        ));
        assert_eq!(reply.tools.len(), 1);
        assert!(!reply.cites.is_empty());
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
