//! Slash commands, quizzes, proposals and the command palette: the parts of the Tutor chat
//! that need no agent (REQ-36, REQ-37, REQ-40). Server only.
//!
//! [`Command::parse`] reads one message; [`run`] answers a command with thread items built
//! from the graph, the transfer table and the current path, never calling the agent.
//! [`propose`] turns one [`PathEdit`] into a proposal card: validated and dry-run against the
//! current version, with the graph summary as its change note unless the agent wrote one.
//! Nothing here writes state; the web layer stores the items and only the Accept post applies
//! a proposal (INV-1).

use crate::agent::tools::{parse_gap, search};
use crate::agent::{Cite, OfflineTutor, TutorContext, check};
use crate::gap::{Gap, PlanError};
use crate::graph::{SkillGraph, SkillId};
use crate::path::{Change, PathEdit, Step};
use crate::profile::Goal;
use crate::progress::{StepState, derive_states, next_step};
use crate::transfer;
use crate::web::Source;
use crate::web::chat::{
    FollowUp, ItemView, PaletteData, PaletteRow, ProposalStatus, ProposalView, encode,
};
use crate::web::path::CiteChip;
use crate::web::server::goal_label;
use crate::web::versions::{DiffChange, DiffRow};

/// A goal kind as `/goal` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalKind {
    Stack,
    Role,
    Project,
}

/// One slash command. Step and gap arguments stay raw text until [`run`] resolves them
/// against the current path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `/explain [n|name]`
    Explain(Option<String>),
    /// `/quiz [n|name]`
    Quiz(Option<String>),
    /// `/skip [n|gap|name]`: a quiz first, then a removal proposal when it is right.
    Skip(Option<String>),
    /// `/goal <stack|role|project> <value>`
    Goal(GoalKind, String),
    /// `/add-gap <gap|name>`
    AddGap(String),
    /// `/remove-gap <gap|n|name>`
    RemoveGap(String),
    /// `/evidence <text>`
    Evidence(String),
    /// `/retry`: run the last failed agent turn again.
    Retry,
}

/// Why a command could not be read: the usage line to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Usage {
    /// Not a known command.
    Unknown(String),
    Goal,
    AddGap,
    RemoveGap,
    Evidence,
}

/// Every command with its one-line description, in menu order.
pub const COMMANDS: &[(&str, &str)] = &[
    (
        "/explain",
        "re-explain the selected step from your TypeScript",
    ),
    ("/quiz", "one quick question on the selected step"),
    ("/skip", "quiz first, then propose skipping"),
    ("/goal", "change goal, shows the version diff first"),
    ("/add-gap", "add a gap, shows the version diff first"),
    ("/remove-gap", "remove a gap, shows the version diff first"),
    ("/evidence", "paste code or a CV line; graph matches only"),
    ("/retry", "retry the last failed agent call"),
];

impl Usage {
    pub fn message(&self) -> String {
        match self {
            Usage::Unknown(name) => {
                let list = COMMANDS
                    .iter()
                    .map(|(name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("`{name}` is not a command. The commands are: {list}.")
            }
            Usage::Goal => "Usage: `/goal stack Rust`, `/goal role Backend developer` or \
                            `/goal project \"Rust web API with axum\"`."
                .to_string(),
            Usage::AddGap => {
                "Usage: `/add-gap concept:macros`, `/add-gap skill:<id>` or a skill name."
                    .to_string()
            }
            Usage::RemoveGap => {
                "Usage: `/remove-gap 4`, `/remove-gap concept:ownership` or a step title."
                    .to_string()
            }
            Usage::Evidence => "Usage: `/evidence` followed by code or a CV line.".to_string(),
        }
    }
}

/// Strips one pair of surrounding quotes.
fn unquote(text: &str) -> &str {
    let text = text.trim();
    for q in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(q).and_then(|t| t.strip_suffix(q)) {
            return inner.trim();
        }
    }
    text
}

impl Command {
    /// `None` when the text is not a slash command; `Some(Err)` when it is one but cannot be
    /// read.
    pub fn parse(text: &str) -> Option<Result<Command, Usage>> {
        let text = text.trim();
        let rest = text.strip_prefix('/')?;
        let (name, arg) = match rest.split_once(char::is_whitespace) {
            Some((name, arg)) => (name, arg.trim()),
            None => (rest, ""),
        };
        let optional = || (!arg.is_empty()).then(|| unquote(arg).to_string());
        let required = |usage: Usage| {
            let value = unquote(arg);
            if value.is_empty() {
                Err(usage)
            } else {
                Ok(value.to_string())
            }
        };
        let command = match name.to_ascii_lowercase().as_str() {
            "explain" => Ok(Command::Explain(optional())),
            "quiz" => Ok(Command::Quiz(optional())),
            "skip" => Ok(Command::Skip(optional())),
            "goal" => parse_goal(arg),
            "add-gap" => required(Usage::AddGap).map(Command::AddGap),
            "remove-gap" => required(Usage::RemoveGap).map(Command::RemoveGap),
            "evidence" => required(Usage::Evidence).map(Command::Evidence),
            "retry" => Ok(Command::Retry),
            _ => Err(Usage::Unknown(format!("/{name}"))),
        };
        Some(command)
    }

    /// The command name, for the user message's tag.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Explain(_) => "/explain",
            Command::Quiz(_) => "/quiz",
            Command::Skip(_) => "/skip",
            Command::Goal(..) => "/goal",
            Command::AddGap(_) => "/add-gap",
            Command::RemoveGap(_) => "/remove-gap",
            Command::Evidence(_) => "/evidence",
            Command::Retry => "/retry",
        }
    }
}

/// `<kind> <value>`; the kind may end in `:` ("Project:") and the value may be quoted.
fn parse_goal(arg: &str) -> Result<Command, Usage> {
    let (kind, value) = arg.split_once(char::is_whitespace).ok_or(Usage::Goal)?;
    let kind = match kind.trim_end_matches(':').to_ascii_lowercase().as_str() {
        "stack" => GoalKind::Stack,
        "role" => GoalKind::Role,
        "project" => GoalKind::Project,
        _ => return Err(Usage::Goal),
    };
    let value = unquote(value);
    if value.is_empty() {
        return Err(Usage::Goal);
    }
    Ok(Command::Goal(kind, value.to_string()))
}

/// What a command produces: thread items, and proposals to store with their cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Item(ItemView),
    Proposal(Proposal),
}

/// A proposal ready to store: the edit, the version it was dry-run against, its change note
/// and source, and its card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub edit: PathEdit,
    pub base: u32,
    pub note: String,
    pub source: Source,
    pub view: ProposalView,
}

/// A graph answer item with no notice.
pub fn graph_answer(text: String, cites: Vec<CiteChip>, follow_ups: Vec<FollowUp>) -> ItemView {
    ItemView::Agent {
        text,
        cites,
        source: Source::Graph,
        notice: None,
        follow_ups,
        reply_to: None,
        declined: false,
    }
}

/// The in-scope suggestions shown with the out-of-scope notice (decision D8): ask about the
/// step, quiz it, explain it; with no step, open the path.
pub fn scope_suggestions(step: Option<usize>) -> Vec<FollowUp> {
    match step {
        Some(n) => vec![
            FollowUp {
                label: format!("Why is step {n} on my path?"),
                href: format!("/path?step={n}&tutor=why"),
            },
            follow_up("quiz", n),
            follow_up("explain", n),
        ],
        None => vec![FollowUp {
            label: "Open my path".to_string(),
            href: "/path".to_string(),
        }],
    }
}

/// Cites as the thread shows them.
pub fn cite_chips(cites: &[Cite]) -> Vec<CiteChip> {
    cites
        .iter()
        .map(|c| CiteChip {
            text: match &c.name {
                Some(name) => format!("{name} skill:{}", c.id),
                None => format!("skill:{}", c.id),
            },
            known: c.name.is_some(),
        })
        .collect()
}

/// The 1-based position of the first step still to do.
pub fn next_position(ctx: &TutorContext) -> Option<usize> {
    let current = ctx.history.current();
    let log: Vec<_> = ctx.answers.iter().map(|a| a.evidence.clone()).collect();
    let states = derive_states(current, &ctx.profile, &log);
    let next = next_step(current, &states)?;
    current
        .steps
        .iter()
        .position(|s| s.key == next.key)
        .map(|i| i + 1)
}

/// Resolves a step argument: a position, a step key or gap id, or a title fragment. With no
/// argument: the context step, then the next step, then step 1.
pub fn resolve_step(
    ctx: &TutorContext,
    arg: Option<&str>,
    context: Option<usize>,
) -> Result<usize, String> {
    let steps = &ctx.history.current().steps;
    let in_range = |n: usize| (1..=steps.len()).contains(&n);
    let Some(arg) = arg.map(str::trim).filter(|a| !a.is_empty()) else {
        return context
            .filter(|n| in_range(*n))
            .or_else(|| next_position(ctx))
            .or_else(|| in_range(1).then_some(1))
            .ok_or_else(|| "Your path has no steps yet. Add gaps first.".to_string());
    };
    if let Ok(n) = arg.parse::<usize>() {
        return if in_range(n) {
            Ok(n)
        } else {
            Err(format!(
                "There is no step {n} on path v{}.",
                ctx.history.current().number
            ))
        };
    }
    let lower = arg.to_lowercase();
    steps
        .iter()
        .position(|s| s.key.as_str() == arg)
        .or_else(|| {
            steps
                .iter()
                .position(|s| s.title.to_lowercase().contains(&lower))
        })
        .map(|i| i + 1)
        .ok_or_else(|| format!("No step on your path matches \"{arg}\"."))
}

/// Resolves a gap argument for `/add-gap`: a gap id, a concept key or title, or an exact skill
/// name.
fn resolve_gap(graph: &SkillGraph, arg: &str) -> Option<Gap> {
    let arg = arg.trim();
    if let Ok(gap) = parse_gap(graph, arg) {
        return Some(gap);
    }
    let lower = arg.to_lowercase();
    if let Some(c) = transfer::TABLE
        .iter()
        .find(|c| c.key == lower || c.title.to_lowercase() == lower)
    {
        return Some(Gap::Concept(c.key));
    }
    graph.find_by_name(arg).map(|s| Gap::Skill(s.id))
}

/// A gap's title: the skill name or the concept title.
pub fn gap_title(graph: &SkillGraph, gap: &Gap) -> String {
    match gap {
        Gap::Skill(id) => graph.name(*id),
        Gap::Concept(key) => {
            transfer::concept(key).map_or_else(|| key.to_string(), |c| c.title.to_string())
        }
    }
}

fn step_at(ctx: &TutorContext, n: usize) -> Option<&Step> {
    ctx.history.current().steps.get(n.checked_sub(1)?)
}

/// A link that pre-fills the composer with `/<action> n` for step `n`.
pub fn follow_up(action: &str, n: usize) -> FollowUp {
    FollowUp {
        label: format!("/{action} {n}"),
        href: format!("/path?step={n}&tutor={action}"),
    }
}

/// Answers a slash command (all but `/retry`, which the web layer runs) with no agent.
pub fn run(ctx: &TutorContext, context: Option<usize>, command: &Command) -> Vec<Out> {
    let answer = |text: String| vec![Out::Item(graph_answer(text, Vec::new(), Vec::new()))];
    match command {
        Command::Explain(arg) => match resolve_step(ctx, arg.as_deref(), context) {
            Ok(n) => {
                step_at(ctx, n).map_or_else(Vec::new, |step| vec![Out::Item(explain(n, step))])
            }
            Err(why) => answer(why),
        },
        Command::Quiz(arg) | Command::Skip(arg) => {
            let skip = matches!(command, Command::Skip(_));
            let n = match command {
                // `/skip concept:x` names a gap: find its step.
                Command::Skip(Some(text)) => match parse_gap(&ctx.graph, text) {
                    Ok(gap) => ctx
                        .history
                        .current()
                        .steps
                        .iter()
                        .position(|s| s.gap == gap)
                        .map(|i| i + 1)
                        .ok_or_else(|| format!("{gap} is not on your path.")),
                    Err(_) => resolve_step(ctx, Some(text), context),
                },
                _ => resolve_step(ctx, arg.as_deref(), context),
            };
            match n {
                Ok(n) => step_at(ctx, n)
                    .map_or_else(Vec::new, |step| vec![Out::Item(quiz(n, step, skip))]),
                Err(why) => answer(why),
            }
        }
        Command::Goal(kind, value) => {
            let goal = match kind {
                GoalKind::Role => Goal::Role(value.clone()),
                GoalKind::Project => Goal::Project(value.clone()),
                GoalKind::Stack => {
                    let id = value
                        .strip_prefix("skill:")
                        .unwrap_or(value)
                        .parse::<u32>()
                        .ok()
                        .map(SkillId)
                        .filter(|id| ctx.graph.contains(*id))
                        .or_else(|| ctx.graph.find_by_name(value).map(|s| s.id));
                    match id {
                        Some(id) => Goal::Stack(id),
                        None => {
                            return answer(format!(
                                "\"{value}\" is not a stack in the skill graph. {}",
                                Usage::Goal.message()
                            ));
                        }
                    }
                }
            };
            proposal_or_answer(ctx, PathEdit::ChangeGoal(goal))
        }
        Command::AddGap(arg) => match resolve_gap(&ctx.graph, arg) {
            Some(gap) => proposal_or_answer(ctx, PathEdit::AddGap(gap)),
            None => answer(format!(
                "\"{arg}\" is not in the skill graph or the transfer table. {}",
                Usage::AddGap.message()
            )),
        },
        Command::RemoveGap(arg) => {
            let gap = parse_gap(&ctx.graph, arg).ok().or_else(|| {
                resolve_step(ctx, Some(arg), None)
                    .ok()
                    .and_then(|n| step_at(ctx, n))
                    .map(|s| s.gap)
            });
            match gap {
                Some(gap) => proposal_or_answer(ctx, PathEdit::RemoveGap(gap)),
                None => answer(format!(
                    "\"{arg}\" is not a gap on your path. {}",
                    Usage::RemoveGap.message()
                )),
            }
        }
        Command::Evidence(text) => {
            let hits: Vec<Cite> = search(&ctx.graph, text)
                .into_iter()
                .take(5)
                .map(|id| Cite::check(&ctx.graph, id.0))
                .collect();
            let found = if hits.is_empty() {
                "No skill in the graph matches this evidence.".to_string()
            } else {
                "Skills in the graph that match this evidence are cited below.".to_string()
            };
            vec![Out::Item(graph_answer(
                format!(
                    "{found} Profile proposals from evidence are not built, so nothing was \
                     proposed. Add skills on the profile page."
                ),
                cite_chips(&hits),
                Vec::new(),
            ))]
        }
        Command::Retry => Vec::new(),
    }
}

/// The explain item: the step's TypeScript and Rust snippet pair and what differs.
pub fn explain(n: usize, step: &Step) -> ItemView {
    ItemView::Explain {
        n,
        title: step.title.clone(),
        difference: OfflineTutor::note_now(step).text,
        anchor: step.anchor.as_ref().map(|(_, name)| name.clone()),
        ts: step.concept.map(|c| c.ts_snippet.to_string()),
        rust: step.concept.map(|c| c.rust_snippet.to_string()),
    }
}

/// The quiz item: the step's check question from the transfer table.
pub fn quiz(n: usize, step: &Step, skip: bool) -> ItemView {
    let check = check(step);
    let intro = if skip {
        format!("Before I propose dropping step {n}, one quick check.")
    } else {
        format!("One quick question on step {n}.")
    };
    ItemView::Quiz {
        key: step.key.to_string(),
        n,
        title: step.title.clone(),
        intro,
        question: check.question,
        options: check.options,
        skip,
        answered: false,
    }
}

/// A proposal card for `edit`, or a graph answer saying why it does not apply.
fn proposal_or_answer(ctx: &TutorContext, edit: PathEdit) -> Vec<Out> {
    match propose(ctx, edit, None) {
        Ok(proposal) => vec![Out::Proposal(proposal)],
        Err(why) => vec![Out::Item(graph_answer(
            format!(
                "That change does not apply to path v{}: {why}.",
                ctx.history.current().number
            ),
            Vec::new(),
            Vec::new(),
        ))],
    }
}

/// Builds a proposal card: dry-runs `edit` on the current version. The note is `agent_note`
/// (source agent) or the graph summary (source graph).
pub fn propose(
    ctx: &TutorContext,
    edit: PathEdit,
    agent_note: Option<String>,
) -> Result<Proposal, PlanError> {
    let graph = &*ctx.graph;
    let current = ctx.history.current();
    let diff = ctx.history.dry_run(graph, &ctx.profile, &edit)?;
    let log: Vec<_> = ctx.answers.iter().map(|a| a.evidence.clone()).collect();
    let states = derive_states(current, &ctx.profile, &log);
    let done = |key: &crate::path::StepKey| {
        states
            .iter()
            .any(|p| &p.key == key && p.state == StepState::Done)
    };
    let kind_of = |key: &str| {
        key.strip_prefix("concept:")
            .and_then(transfer::concept)
            .map(|c| c.kind)
    };
    let mut rows = Vec::new();
    let mut position = 0;
    for entry in &diff.entries {
        if entry.change != Change::Dropped {
            position += 1;
        }
        let change = match entry.change {
            Change::Kept => continue,
            Change::Inserted => DiffChange::Inserted,
            Change::Dropped => DiffChange::Dropped,
        };
        rows.push(DiffRow {
            n: (change == DiffChange::Inserted).then_some(position),
            title: entry.title.clone(),
            kind: kind_of(entry.key.as_str()),
            change,
            done: done(&entry.key),
        });
    }
    let kept = diff.count(Change::Kept);
    let inserted = diff.count(Change::Inserted);
    let dropped = diff.count(Change::Dropped);
    let carried = diff
        .entries
        .iter()
        .filter(|e| e.change == Change::Kept && done(&e.key))
        .count();
    let counts =
        format!("{kept} kept, {inserted} inserted, {dropped} dropped, {carried} done carried over");
    let (title, scope, summary) = match &edit {
        PathEdit::AddGap(gap) => {
            let name = gap_title(graph, gap);
            (
                format!("Add gap: {name}"),
                "gaps",
                format!("Adds the gap {name}: {counts}."),
            )
        }
        PathEdit::RemoveGap(gap) => {
            let name = gap_title(graph, gap);
            (
                format!("Remove gap: {name}"),
                "gaps",
                format!("Removes the gap {name}: {counts}."),
            )
        }
        PathEdit::ChangeGoal(goal) => {
            let to = goal_label(graph, goal);
            (
                format!("Change goal to {to}"),
                "goal",
                format!(
                    "Goal changes from {} to {to}: {counts}.",
                    goal_label(graph, &ctx.profile.goal)
                ),
            )
        }
    };
    let (note, source) = match agent_note {
        Some(text) => (text, Source::Agent),
        None => (summary, Source::Graph),
    };
    let view = ProposalView {
        id: 0,
        title,
        scope: scope.to_string(),
        rows,
        kept,
        inserted,
        dropped,
        carried,
        base: current.number,
        note: note.clone(),
        source,
        status: ProposalStatus::Pending,
    };
    Ok(Proposal {
        edit,
        base: current.number,
        note,
        source,
        view,
    })
}

/// The graded answer to a quiz: the result item, plus the removal proposal (right answer
/// after `/skip`) or graph help with an `/explain` link (wrong answer after `/skip`).
pub fn grade_quiz(
    ctx: &TutorContext,
    quiz_item: i64,
    n: usize,
    step: &Step,
    choice: usize,
    skip: bool,
) -> (crate::agent::Grade, Vec<Out>) {
    let grade = OfflineTutor::grade_now(step, choice);
    let correct = grade.outcome == crate::progress::Outcome::Correct;
    let chosen = check(step).options.get(choice).cloned().unwrap_or_default();
    let mut out = vec![Out::Item(ItemView::QuizResult {
        quiz: quiz_item,
        correct,
        choice: chosen,
        feedback: grade.feedback.clone(),
    })];
    if skip && correct {
        out.extend(proposal_or_answer(ctx, PathEdit::RemoveGap(step.gap)));
    } else if skip {
        out.push(Out::Item(graph_answer(
            format!(
                "Step {n} stays on your path. {} Work through it, then try the check again.",
                OfflineTutor::note_now(step).text
            ),
            Vec::new(),
            vec![follow_up("explain", n)],
        )));
    }
    (grade, out)
}

/// The command palette for `q`: the Ask row (disabled with the agent off), matching commands
/// and go-to results for steps and gaps.
pub fn palette(ctx: &TutorContext, q: &str, agent_on: bool) -> PaletteData {
    let q = q.trim();
    let lower = q.to_lowercase();
    let say = |text: &str| format!("/?tutor=open&say={}", encode(text));
    let mut commands: Vec<PaletteRow> = Vec::new();
    let mut goto = Vec::new();
    if q.is_empty() || q.starts_with('/') {
        let name = lower.split_whitespace().next().unwrap_or("");
        commands.extend(
            COMMANDS
                .iter()
                .filter(|(cmd, _)| name.is_empty() || cmd.starts_with(name))
                .map(|(cmd, hint)| PaletteRow {
                    label: cmd.to_string(),
                    hint: hint.to_string(),
                    href: say(&format!("{cmd} ")),
                }),
        );
    } else {
        commands.extend(
            COMMANDS
                .iter()
                .filter(|(cmd, hint)| cmd.contains(&lower) || hint.contains(&lower))
                .map(|(cmd, hint)| PaletteRow {
                    label: cmd.to_string(),
                    hint: hint.to_string(),
                    href: say(&format!("{cmd} ")),
                }),
        );
        let steps = &ctx.history.current().steps;
        let matching: Vec<(usize, &Step)> = steps
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.title.to_lowercase().contains(&lower) || s.key.as_str().contains(&lower)
            })
            .map(|(i, s)| (i + 1, s))
            .collect();
        for (n, step) in matching.iter().take(2) {
            for (action, hint) in [
                ("explain", "TypeScript and Rust side by side"),
                ("quiz", "one quick question"),
                ("skip", "quiz first, then propose skipping"),
            ] {
                commands.push(PaletteRow {
                    label: format!("/{action} {n}"),
                    hint: format!("{}: {hint}", step.title),
                    href: format!("/path?step={n}&tutor={action}"),
                });
            }
        }
        for (n, step) in matching.iter().take(5) {
            goto.push(PaletteRow {
                label: format!("Step {n}: {}", step.title),
                hint: "Open on the path".to_string(),
                href: format!("/path?step={n}"),
            });
        }
        if let Some((_, step)) = matching.first() {
            goto.push(PaletteRow {
                label: format!("Gaps: {}", step.title),
                hint: "Open the gap table".to_string(),
                href: "/gaps".to_string(),
            });
        }
    }
    PaletteData {
        q: q.to_string(),
        agent_on,
        commands,
        goto,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::tests::context;

    fn parse(text: &str) -> Result<Command, Usage> {
        Command::parse(text).expect("a slash command")
    }

    #[test]
    fn plain_text_is_not_a_command() {
        assert_eq!(Command::parse("why is `a` unusable"), None);
        assert_eq!(Command::parse(""), None);
    }

    #[test]
    fn every_command_parses() {
        assert_eq!(parse("/explain 4"), Ok(Command::Explain(Some("4".into()))));
        assert_eq!(parse("/explain"), Ok(Command::Explain(None)));
        assert_eq!(parse("/QUIZ 2"), Ok(Command::Quiz(Some("2".into()))));
        assert_eq!(parse("/skip"), Ok(Command::Skip(None)));
        assert_eq!(
            parse("/skip concept:ownership"),
            Ok(Command::Skip(Some("concept:ownership".into())))
        );
        assert_eq!(
            parse("/goal project \"Rust web API with axum\""),
            Ok(Command::Goal(
                GoalKind::Project,
                "Rust web API with axum".into()
            ))
        );
        assert_eq!(
            parse("/goal Project: Rust web API with axum"),
            Ok(Command::Goal(
                GoalKind::Project,
                "Rust web API with axum".into()
            ))
        );
        assert_eq!(
            parse("/goal stack Rust"),
            Ok(Command::Goal(GoalKind::Stack, "Rust".into()))
        );
        assert_eq!(
            parse("/add-gap skill:5000"),
            Ok(Command::AddGap("skill:5000".into()))
        );
        assert_eq!(
            parse("/remove-gap concept:ownership"),
            Ok(Command::RemoveGap("concept:ownership".into()))
        );
        assert_eq!(
            parse("/evidence fn main() {}"),
            Ok(Command::Evidence("fn main() {}".into()))
        );
        assert_eq!(parse("/retry"), Ok(Command::Retry));
    }

    #[test]
    fn usage_errors() {
        assert_eq!(parse("/goal"), Err(Usage::Goal));
        assert_eq!(parse("/goal planet Mars"), Err(Usage::Goal));
        assert_eq!(parse("/goal project \"\""), Err(Usage::Goal));
        assert_eq!(parse("/add-gap"), Err(Usage::AddGap));
        assert_eq!(parse("/remove-gap  "), Err(Usage::RemoveGap));
        assert_eq!(parse("/evidence"), Err(Usage::Evidence));
        let unknown = parse("/unknown x");
        assert_eq!(unknown, Err(Usage::Unknown("/unknown".into())));
        let message = Usage::Unknown("/unknown".into()).message();
        for (name, _) in COMMANDS {
            assert!(message.contains(name), "{message}");
        }
    }

    #[test]
    fn steps_default_to_the_context_then_the_next_step() {
        let ctx = context();
        assert_eq!(resolve_step(&ctx, None, Some(3)), Ok(3));
        let next = next_position(&ctx).expect("a next step");
        assert_eq!(resolve_step(&ctx, None, None), Ok(next));
        assert_eq!(resolve_step(&ctx, None, Some(999)), Ok(next));
        assert_eq!(resolve_step(&ctx, Some("2"), Some(3)), Ok(2));
        assert!(resolve_step(&ctx, Some("999"), None).is_err());
        let own = resolve_step(&ctx, Some("ownership"), None).expect("by title");
        assert_eq!(
            ctx.history.current().steps[own - 1].title,
            "Ownership and moves"
        );
        let by_key = resolve_step(&ctx, Some("concept:ownership"), None).expect("by key");
        assert_eq!(own, by_key);
    }

    #[test]
    fn explain_and_quiz_come_from_the_transfer_table() {
        let ctx = context();
        let own = resolve_step(&ctx, Some("ownership"), None).expect("step");
        let out = run(&ctx, Some(own), &Command::Explain(None));
        match out.as_slice() {
            [Out::Item(ItemView::Explain { ts, rust, n, .. })] => {
                assert_eq!(*n, own);
                assert!(ts.is_some() && rust.is_some());
            }
            other => panic!("{other:?}"),
        }
        let out = run(&ctx, None, &Command::Skip(Some("concept:ownership".into())));
        match out.as_slice() {
            [
                Out::Item(ItemView::Quiz {
                    skip, options, n, ..
                }),
            ] => {
                assert!(*skip);
                assert_eq!(*n, own);
                assert!(options.len() >= 2);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn goal_and_gap_commands_build_dry_run_proposals() {
        let ctx = context();
        let before = ctx.history.clone();
        let out = run(
            &ctx,
            None,
            &Command::Goal(GoalKind::Project, "Rust web API with axum".into()),
        );
        let [Out::Proposal(p)] = out.as_slice() else {
            panic!("{out:?}")
        };
        assert_eq!(
            p.edit,
            PathEdit::ChangeGoal(Goal::Project("Rust web API with axum".into()))
        );
        assert_eq!(p.source, Source::Graph);
        assert!(
            p.note
                .starts_with("Goal changes from Stack: Rust to Project: Rust web API with axum:"),
            "{}",
            p.note
        );
        assert!(p.note.ends_with("done carried over."), "{}", p.note);
        assert_eq!(p.base, 1);
        let out = run(&ctx, None, &Command::RemoveGap("concept:ownership".into()));
        let [Out::Proposal(p)] = out.as_slice() else {
            panic!("{out:?}")
        };
        assert_eq!(p.view.dropped, 1);
        assert_eq!(p.view.title, "Remove gap: Ownership and moves");
        // Already present: a graph answer saying why, no proposal.
        let out = run(&ctx, None, &Command::AddGap("concept:ownership".into()));
        assert!(
            matches!(out.as_slice(), [Out::Item(ItemView::Agent { text, .. })] if text.contains("does not apply"))
        );
        let out = run(&ctx, None, &Command::AddGap("no such skill".into()));
        assert!(matches!(
            out.as_slice(),
            [Out::Item(ItemView::Agent { .. })]
        ));
        let out = run(&ctx, None, &Command::Goal(GoalKind::Stack, "Rust".into()));
        assert!(matches!(out.as_slice(), [Out::Proposal(_)]));
        let out = run(&ctx, None, &Command::Goal(GoalKind::Stack, "Mars".into()));
        assert!(matches!(out.as_slice(), [Out::Item(_)]));
        // Nothing was applied.
        assert_eq!(ctx.history, before);
    }

    #[test]
    fn evidence_lists_graph_matches_only() {
        let ctx = context();
        let out = run(&ctx, None, &Command::Evidence("Rust and TypeScript".into()));
        let [
            Out::Item(ItemView::Agent {
                text,
                cites,
                source,
                ..
            }),
        ] = out.as_slice()
        else {
            panic!("{out:?}")
        };
        assert!(text.contains("profile proposals") || text.contains("Profile proposals"));
        assert!(!cites.is_empty());
        assert_eq!(*source, Source::Graph);
    }

    #[test]
    fn skip_quiz_right_proposes_removal_wrong_offers_help() {
        let ctx = context();
        let n = resolve_step(&ctx, Some("ownership"), None).expect("step");
        let step = step_at(&ctx, n).expect("step").clone();
        let answer = check(&step).answer;
        let (grade, out) = grade_quiz(&ctx, 7, n, &step, answer, true);
        assert_eq!(grade.outcome, crate::progress::Outcome::Correct);
        assert!(matches!(
            &out[0],
            Out::Item(ItemView::QuizResult {
                quiz: 7,
                correct: true,
                ..
            })
        ));
        assert!(matches!(&out[1], Out::Proposal(p) if p.edit == PathEdit::RemoveGap(step.gap)));
        let wrong = (answer + 1) % check(&step).options.len();
        let (grade, out) = grade_quiz(&ctx, 8, n, &step, wrong, true);
        assert_eq!(grade.outcome, crate::progress::Outcome::Incorrect);
        assert_eq!(out.len(), 2);
        assert!(
            matches!(&out[1], Out::Item(ItemView::Agent { follow_ups, .. }) if follow_ups[0].label == format!("/explain {n}"))
        );
        // A plain quiz adds no proposal and no help.
        let (_, out) = grade_quiz(&ctx, 9, n, &step, answer, false);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn palette_lists_ask_commands_and_go_to_rows() {
        let ctx = context();
        let p = palette(&ctx, "own", false);
        assert!(!p.agent_on);
        assert!(
            p.goto
                .iter()
                .any(|r| r.label.contains("Ownership and moves")
                    && r.href.starts_with("/path?step="))
        );
        assert!(p.commands.iter().any(|r| r.label.starts_with("/explain ")));
        let all = palette(&ctx, "", true);
        assert_eq!(all.commands.len(), COMMANDS.len());
        assert!(all.goto.is_empty());
        let slash = palette(&ctx, "/go", true);
        assert_eq!(slash.commands.len(), 1);
        assert_eq!(slash.commands[0].label, "/goal");
    }
}
