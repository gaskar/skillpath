//! The read-only tools the model may call (EXPERIENCE.md, Agent loop and tools).
//!
//! A tool call parses into a [`ToolCall`] and runs as a pure function over the
//! [`TutorContext`]: nothing here writes state (INV-1). `dry_run` previews an edit with
//! `PathHistory::dry_run`, which builds the would-be version and diffs it without storing it.
//! Bad input becomes an error tool result for the model, never a failure of the turn.

use serde::Deserialize;
use serde_json::{Value, json};

use super::model::ToolDef;
use super::{TutorContext, check};
use crate::gap::Gap;
use crate::graph::{SkillGraph, SkillId};
use crate::path::{Change, PathEdit, PathVersion};
use crate::profile::Goal;
use crate::progress::Outcome;
use crate::transfer::{self, GapKind};

/// The most hits `graph_search` returns.
pub const SEARCH_LIMIT: usize = 10;
/// The most rows `read_evidence` and `graph_neighbors` list.
const LIST_LIMIT: usize = 20;

/// One tool call, tagged by the tool name; the fields are the tool input.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "name", content = "input", rename_all = "snake_case")]
pub enum ToolCall {
    ReadProfile {},
    ReadPath {
        #[serde(default)]
        version: Option<u32>,
    },
    ReadStep {
        n: usize,
    },
    ReadGap {
        id: String,
    },
    ReadAnswer {
        step: usize,
    },
    ReadEvidence {
        #[serde(default)]
        text: String,
    },
    GraphNeighbors {
        id: u32,
    },
    GraphSearch {
        text: String,
    },
    GraphLookup {
        ids: Vec<u32>,
    },
    TransferTable {
        #[serde(default)]
        id: Option<String>,
    },
    DryRun {
        #[serde(default)]
        add: Option<String>,
        #[serde(default)]
        remove: Option<String>,
        #[serde(default)]
        goal: Option<String>,
    },
}

impl ToolCall {
    /// Parses a `tool_use` block's name and input.
    pub fn parse(name: &str, input: &Value) -> Result<ToolCall, String> {
        serde_json::from_value(json!({ "name": name, "input": input }))
            .map_err(|e| format!("bad tool call {name}: {e}"))
    }

    pub fn name(&self) -> &'static str {
        match self {
            ToolCall::ReadProfile {} => "read_profile",
            ToolCall::ReadPath { .. } => "read_path",
            ToolCall::ReadStep { .. } => "read_step",
            ToolCall::ReadGap { .. } => "read_gap",
            ToolCall::ReadAnswer { .. } => "read_answer",
            ToolCall::ReadEvidence { .. } => "read_evidence",
            ToolCall::GraphNeighbors { .. } => "graph_neighbors",
            ToolCall::GraphSearch { .. } => "graph_search",
            ToolCall::GraphLookup { .. } => "graph_lookup",
            ToolCall::TransferTable { .. } => "transfer_table",
            ToolCall::DryRun { .. } => "dry_run",
        }
    }
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

/// The JSON-schema definitions of every tool, in a fixed order.
pub fn definitions() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "read_profile",
            description: "The learner's claimed skills (graph id, name, level 1-5, years, note) and goal.",
            input_schema: object(json!({}), &[]),
        },
        ToolDef {
            name: "read_path",
            description: "The steps of a path version (default: current) with position, key, title, kind and state.",
            input_schema: object(json!({ "version": { "type": "integer" } }), &[]),
        },
        ToolDef {
            name: "read_step",
            description: "One step of the current path by 1-based position: title, kind, what differs, snippets, check question and options, cited skill ids.",
            input_schema: object(json!({ "n": { "type": "integer" } }), &["n"]),
        },
        ToolDef {
            name: "read_gap",
            description: "One gap by id (`skill:<id>` or `concept:<key>`): title, kind, whether it is on the current path.",
            input_schema: object(json!({ "id": { "type": "string" } }), &["id"]),
        },
        ToolDef {
            name: "read_answer",
            description: "The learner's latest stored check answer for the step at this position: outcome, chosen option, explanation.",
            input_schema: object(json!({ "step": { "type": "integer" } }), &["step"]),
        },
        ToolDef {
            name: "read_evidence",
            description: "Stored check answers whose step key or explanation contains the text (all when empty), newest first.",
            input_schema: object(json!({ "text": { "type": "string" } }), &[]),
        },
        ToolDef {
            name: "graph_neighbors",
            description: "A skill node's parent, children and related nodes in the skill graph.",
            input_schema: object(json!({ "id": { "type": "integer" } }), &["id"]),
        },
        ToolDef {
            name: "graph_search",
            description: "Skill graph nodes whose names match words of the text, best first, at most 10.",
            input_schema: object(json!({ "text": { "type": "string" } }), &["text"]),
        },
        ToolDef {
            name: "graph_lookup",
            description: "Names of skill ids; ids not in the graph are reported as such.",
            input_schema: object(
                json!({ "ids": { "type": "array", "items": { "type": "integer" } } }),
                &["ids"],
            ),
        },
        ToolDef {
            name: "transfer_table",
            description: "A TypeScript-to-Rust transfer concept by key, or every concept key and title when no id is given.",
            input_schema: object(json!({ "id": { "type": "string" } }), &[]),
        },
        ToolDef {
            name: "dry_run",
            description: "Previews a path edit without making it: give one of `add` or `remove` (a gap id) or `goal` (`stack:<id>`, `role:<text>`, `project:<text>`). Returns the kept, inserted and dropped steps.",
            input_schema: object(
                json!({
                    "add": { "type": "string" },
                    "remove": { "type": "string" },
                    "goal": { "type": "string" }
                }),
                &[],
            ),
        },
    ]
}

fn kind_text(kind: Option<GapKind>) -> &'static str {
    match kind {
        Some(GapKind::Transfers) => "transfers",
        Some(GapKind::FalseFriend) => "false friend",
        Some(GapKind::New) => "new",
        None => "skill",
    }
}

fn goal_text(graph: &SkillGraph, goal: &Goal) -> String {
    match goal {
        Goal::Role(text) => format!("Role: {text}"),
        Goal::Project(text) => format!("Project: {text}"),
        Goal::Stack(id) => format!("Stack: {} (skill:{id})", graph.name(*id)),
    }
}

/// Parses `skill:<id>` or `concept:<key>`, checked against the graph and the table.
pub(crate) fn parse_gap(graph: &SkillGraph, text: &str) -> Result<Gap, String> {
    let text = text.trim();
    if let Some(id) = text.strip_prefix("skill:") {
        let id = SkillId(id.parse().map_err(|_| format!("bad skill id {id}"))?);
        return Gap::Skill(id)
            .validate(graph)
            .map_err(|_| format!("skill:{id} is not in the skill graph"));
    }
    let key = text
        .strip_prefix("concept:")
        .ok_or_else(|| "a gap id is skill:<id> or concept:<key>".to_string())?;
    Gap::concept(key).map_err(|e| e.to_string())
}

/// Parses `stack:<id>`, `role:<text>` or `project:<text>`.
pub(crate) fn parse_goal(text: &str) -> Result<Goal, String> {
    let text = text.trim();
    if let Some(id) = text.strip_prefix("stack:") {
        return id
            .parse()
            .map(|id| Goal::Stack(SkillId(id)))
            .map_err(|_| format!("bad skill id {id}"));
    }
    if let Some(role) = text.strip_prefix("role:") {
        return Ok(Goal::Role(role.trim().to_string()));
    }
    if let Some(project) = text.strip_prefix("project:") {
        return Ok(Goal::Project(project.trim().to_string()));
    }
    Err("a goal is stack:<id>, role:<text> or project:<text>".to_string())
}

/// Cuts `text` to at most `max` characters, with an ellipsis when cut.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max).collect();
        out.push_str("...");
        out
    }
}

/// The call's arguments as a tool row shows them: `(4)`, `("axum api")`, `(remove concept:x)`.
pub fn args(call: &ToolCall) -> String {
    let inner = match call {
        ToolCall::ReadProfile {} => String::new(),
        ToolCall::ReadPath { version } => version.map(|v| v.to_string()).unwrap_or_default(),
        ToolCall::ReadStep { n } => n.to_string(),
        ToolCall::ReadGap { id } => clip(id, 40),
        ToolCall::ReadAnswer { step } => step.to_string(),
        ToolCall::ReadEvidence { text } | ToolCall::GraphSearch { text } => {
            format!("\"{}\"", clip(text, 40))
        }
        ToolCall::GraphNeighbors { id } => id.to_string(),
        ToolCall::GraphLookup { ids } => clip(
            &ids.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            40,
        ),
        ToolCall::TransferTable { id } => id.as_deref().map(|i| clip(i, 40)).unwrap_or_default(),
        ToolCall::DryRun { add, remove, goal } => match (add, remove, goal) {
            (Some(gap), _, _) => format!("add {}", clip(gap, 40)),
            (_, Some(gap), _) => format!("remove {}", clip(gap, 40)),
            (_, _, Some(goal)) => format!("goal {}", clip(goal, 40)),
            _ => String::new(),
        },
    };
    format!("({inner})")
}

/// A short result for a tool row: the step title, "4 skills", the first hits, "+2 -1", or
/// the error.
pub fn summary(call: &ToolCall, out: &Result<Value, String>) -> String {
    let value = match out {
        Ok(value) => value,
        Err(message) => return clip(message, 60),
    };
    let count = |key: &str| value[key].as_array().map_or(0, Vec::len);
    let text = match call {
        ToolCall::ReadProfile {} => format!("{} skills", count("skills")),
        ToolCall::ReadPath { .. } => format!(
            "v{}, {} steps",
            value["version"].as_u64().unwrap_or(0),
            count("steps")
        ),
        ToolCall::ReadStep { .. } | ToolCall::ReadGap { .. } | ToolCall::TransferTable { .. } => {
            match value["title"].as_str() {
                Some(title) => title.to_string(),
                None => format!("{} concepts", count("concepts")),
            }
        }
        ToolCall::ReadAnswer { .. } => {
            if value["answered"].as_bool() == Some(true) {
                value["outcome"].as_str().unwrap_or("answered").to_string()
            } else {
                "not answered".to_string()
            }
        }
        ToolCall::ReadEvidence { .. } => format!("{} answers", count("answers")),
        ToolCall::GraphNeighbors { .. } => value["name"].as_str().unwrap_or("").to_string(),
        ToolCall::GraphSearch { .. } => {
            let names: Vec<&str> = value["hits"]
                .as_array()
                .map(|hits| hits.iter().filter_map(|h| h["name"].as_str()).collect())
                .unwrap_or_default();
            if names.is_empty() {
                "no match".to_string()
            } else {
                names.into_iter().take(3).collect::<Vec<_>>().join(", ")
            }
        }
        ToolCall::GraphLookup { .. } => format!("{} skills", count("skills")),
        ToolCall::DryRun { .. } => format!(
            "+{} -{}, {} kept",
            count("inserted"),
            count("dropped"),
            count("kept")
        ),
    };
    clip(&text, 60)
}

fn step_at(version: &PathVersion, n: usize) -> Result<&crate::path::Step, String> {
    n.checked_sub(1)
        .and_then(|i| version.steps.get(i))
        .ok_or_else(|| format!("no step {n} on path v{}", version.number))
}

/// Skill nodes whose names share words with `text`, best first, at most [`SEARCH_LIMIT`].
pub fn search(graph: &SkillGraph, text: &str) -> Vec<SkillId> {
    const SKIP: &[&str] = &[
        "with",
        "and",
        "the",
        "for",
        "from",
        "into",
        "using",
        "developer",
    ];
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#' && c != '.')
        .map(str::to_lowercase)
        .filter(|w| w.len() >= 2 && !SKIP.contains(&w.as_str()))
        .collect();
    let mut hits: Vec<(usize, &str, SkillId)> = graph
        .skills()
        .filter_map(|s| {
            let name = s.name.to_lowercase();
            let name_words: Vec<&str> = name
                .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#' && c != '.')
                .collect();
            let score = words
                .iter()
                .map(|w| {
                    if name == *w {
                        3
                    } else if name_words.contains(&w.as_str()) {
                        2
                    } else if w.len() >= 4 && name.contains(w.as_str()) {
                        1
                    } else {
                        0
                    }
                })
                .sum::<usize>();
            (score > 0).then_some((score, s.name.as_str(), s.id))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    hits.into_iter()
        .take(SEARCH_LIMIT)
        .map(|(_, _, id)| id)
        .collect()
}

/// Runs one tool over the context. `Err` is an error tool result for the model.
pub fn run(ctx: &TutorContext, call: &ToolCall) -> Result<Value, String> {
    let graph = &*ctx.graph;
    let current = ctx.history.current();
    match call {
        ToolCall::ReadProfile {} => Ok(json!({
            "name": ctx.profile.name,
            "goal": goal_text(graph, &ctx.profile.goal),
            "skills": ctx.profile.skills.iter().map(|c| json!({
                "id": c.skill.0,
                "name": graph.name(c.skill),
                "level": c.level.get(),
                "years": c.years,
                "note": c.note,
            })).collect::<Vec<_>>(),
        })),
        ToolCall::ReadPath { version } => {
            let v = match version {
                Some(n) => ctx
                    .history
                    .get(*n)
                    .ok_or_else(|| format!("no path version {n}"))?,
                None => current,
            };
            let log: Vec<_> = ctx.answers.iter().map(|a| a.evidence.clone()).collect();
            let states = crate::progress::derive_states(v, &ctx.profile, &log);
            Ok(json!({
                "version": v.number,
                "current": v.number == current.number,
                "goal": goal_text(graph, &v.goal),
                "steps": v.steps.iter().enumerate().map(|(i, s)| {
                    let state = states.iter().find(|p| p.key == s.key).map(|p| format!("{:?}", p.state));
                    json!({ "n": i + 1, "key": s.key.as_str(), "title": s.title, "kind": kind_text(s.kind()), "state": state })
                }).collect::<Vec<_>>(),
            }))
        }
        ToolCall::ReadStep { n } => {
            let step = step_at(current, *n)?;
            let check = check(step);
            Ok(json!({
                "n": n,
                "key": step.key.as_str(),
                "title": step.title,
                "kind": kind_text(step.kind()),
                "known_anchor": step.anchor.as_ref().map(|(_, name)| name),
                "difference": step.concept.map(|c| c.difference),
                "typescript": step.concept.map(|c| c.ts_snippet),
                "rust": step.concept.map(|c| c.rust_snippet),
                "question": check.question,
                "options": check.options,
                "answer_index": check.answer,
                "cites": step.cites.iter().map(|id| id.0).collect::<Vec<_>>(),
            }))
        }
        ToolCall::ReadGap { id } => {
            let gap = parse_gap(graph, id)?;
            let (title, kind) = match gap {
                Gap::Skill(id) => (graph.name(id), None),
                Gap::Concept(key) => {
                    let c = transfer::concept(key).ok_or("unknown concept")?;
                    (c.title.to_string(), Some(c.kind))
                }
            };
            Ok(json!({
                "id": gap.to_string(),
                "title": title,
                "kind": kind_text(kind),
                "on_path": current.gaps.contains(&gap),
            }))
        }
        ToolCall::ReadAnswer { step } => {
            let s = step_at(current, *step)?;
            let options = check(s).options;
            let answer = ctx.answers.iter().rev().find(|a| a.evidence.step == s.key);
            Ok(match answer {
                None => json!({ "step": step, "answered": false }),
                Some(a) => json!({
                    "step": step,
                    "answered": true,
                    "outcome": outcome_text(a.evidence.outcome),
                    "choice": a.choice.and_then(|c| options.get(c as usize)),
                    "explanation": a.note,
                }),
            })
        }
        ToolCall::ReadEvidence { text } => {
            let needle = text.trim().to_lowercase();
            let rows: Vec<Value> = ctx
                .answers
                .iter()
                .rev()
                .filter(|a| {
                    needle.is_empty()
                        || a.evidence.step.as_str().to_lowercase().contains(&needle)
                        || a.note
                            .as_deref()
                            .is_some_and(|n| n.to_lowercase().contains(&needle))
                })
                .take(LIST_LIMIT)
                .map(|a| {
                    json!({
                        "step": a.evidence.step.as_str(),
                        "version": a.evidence.version,
                        "outcome": outcome_text(a.evidence.outcome),
                        "explanation": a.note,
                    })
                })
                .collect();
            Ok(json!({ "answers": rows }))
        }
        ToolCall::GraphNeighbors { id } => {
            let id = SkillId(*id);
            let skill = graph
                .get(id)
                .ok_or_else(|| format!("skill {id} is not in the skill graph"))?;
            let node = |id: SkillId| json!({ "id": id.0, "name": graph.name(id) });
            let children: Vec<Value> = graph
                .skills()
                .filter(|s| s.parent_id == Some(id))
                .take(LIST_LIMIT)
                .map(|s| node(s.id))
                .collect();
            Ok(json!({
                "id": id.0,
                "name": skill.name,
                "parent": skill.parent_id.map(node),
                "children": children,
                "related": graph.related(id).iter().map(|r| node(*r)).collect::<Vec<_>>(),
            }))
        }
        ToolCall::GraphSearch { text } => Ok(json!({
            "hits": search(graph, text).into_iter().map(|id| json!({
                "id": id.0,
                "name": graph.name(id),
                "known": ctx.profile.knows(id),
            })).collect::<Vec<_>>(),
        })),
        ToolCall::GraphLookup { ids } => Ok(json!({
            "skills": ids.iter().take(LIST_LIMIT).map(|id| {
                let skill = SkillId(*id);
                if graph.contains(skill) {
                    json!({ "id": id, "name": graph.name(skill), "known": ctx.profile.knows(skill) })
                } else {
                    json!({ "id": id, "error": "Not in the skill graph." })
                }
            }).collect::<Vec<_>>(),
        })),
        ToolCall::TransferTable { id } => match id.as_deref().map(str::trim) {
            None | Some("") => Ok(json!({
                "concepts": transfer::TABLE.iter().map(|c| json!({
                    "key": c.key, "title": c.title, "kind": kind_text(Some(c.kind)),
                })).collect::<Vec<_>>(),
            })),
            Some(key) => {
                let key = key.strip_prefix("concept:").unwrap_or(key);
                let c = transfer::concept(key)
                    .ok_or_else(|| format!("concept `{key}` is not in the transfer table"))?;
                Ok(json!({
                    "key": c.key,
                    "title": c.title,
                    "kind": kind_text(Some(c.kind)),
                    "anchor": c.anchor.map(|a| graph.name(a)),
                    "difference": c.difference,
                    "typescript": c.ts_snippet,
                    "rust": c.rust_snippet,
                    "prerequisites": c.prerequisites,
                    "link": c.link,
                }))
            }
        },
        ToolCall::DryRun { add, remove, goal } => {
            let edit = match (add, remove, goal) {
                (Some(gap), None, None) => PathEdit::AddGap(parse_gap(graph, gap)?),
                (None, Some(gap), None) => PathEdit::RemoveGap(parse_gap(graph, gap)?),
                (None, None, Some(goal)) => PathEdit::ChangeGoal(parse_goal(goal)?),
                _ => return Err("give exactly one of add, remove or goal".to_string()),
            };
            let diff = ctx
                .history
                .dry_run(graph, &ctx.profile, &edit)
                .map_err(|e| e.to_string())?;
            let keys = |change: Change| {
                diff.entries
                    .iter()
                    .filter(|e| e.change == change)
                    .map(|e| e.key.as_str().to_string())
                    .collect::<Vec<_>>()
            };
            Ok(json!({
                "from_version": current.number,
                "kept": keys(Change::Kept),
                "inserted": keys(Change::Inserted),
                "dropped": keys(Change::Dropped),
                "note": "Preview only. Nothing was changed.",
            }))
        }
    }
}

fn outcome_text(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Correct => "correct",
        Outcome::Incorrect => "incorrect",
        Outcome::PendingReview => "pending review",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::tests::context;

    #[test]
    fn every_definition_parses_as_a_call() {
        let defs = definitions();
        assert_eq!(defs.len(), 11);
        for def in &defs {
            let input = match def.name {
                "read_step" => json!({ "n": 1 }),
                "read_gap" => json!({ "id": "skill:5000" }),
                "read_answer" => json!({ "step": 1 }),
                "graph_neighbors" => json!({ "id": 5000 }),
                "graph_search" => json!({ "text": "rust" }),
                "graph_lookup" => json!({ "ids": [5000, 999999] }),
                "dry_run" => json!({ "remove": "concept:ownership" }),
                _ => json!({}),
            };
            let call = ToolCall::parse(def.name, &input).expect(def.name);
            assert_eq!(call.name(), def.name);
            assert!(run(&context(), &call).is_ok(), "{}", def.name);
        }
    }

    #[test]
    fn bad_input_is_an_error_result() {
        let ctx = context();
        assert!(ToolCall::parse("write_profile", &json!({})).is_err());
        assert!(ToolCall::parse("read_step", &json!({})).is_err());
        let call = ToolCall::ReadStep { n: 999 };
        assert!(run(&ctx, &call).is_err());
        let call = ToolCall::DryRun {
            add: Some("skill:999999".into()),
            remove: None,
            goal: None,
        };
        assert!(run(&ctx, &call).is_err());
    }

    #[test]
    fn dry_run_changes_nothing() {
        let ctx = context();
        let before = ctx.history.clone();
        let call = ToolCall::DryRun {
            add: None,
            remove: Some("concept:ownership".into()),
            goal: None,
        };
        let out = run(&ctx, &call).expect("dry run");
        assert_eq!(out["dropped"], json!(["concept:ownership"]));
        assert_eq!(ctx.history, before);
        assert_eq!(ctx.history.len(), 1);
    }

    #[test]
    fn search_finds_graph_skills_and_lookup_flags_unknown_ids() {
        let ctx = context();
        let hits = search(&ctx.graph, "Rust web API with axum");
        assert!(hits.len() <= SEARCH_LIMIT);
        assert!(hits.contains(&SkillId::RUST));
        let out = run(
            &ctx,
            &ToolCall::GraphLookup {
                ids: vec![5000, 999_999],
            },
        )
        .expect("lookup");
        assert_eq!(out["skills"][0]["name"], "Rust");
        assert_eq!(out["skills"][1]["error"], "Not in the skill graph.");
    }
}
