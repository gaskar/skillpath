//! Gap computation: what the goal needs minus what the profile knows.
//!
//! Gaps come only from the skill graph and the transfer table (INV-2).

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::graph::{SkillGraph, SkillId};
use crate::profile::{Goal, Profile};
use crate::transfer::{self, Concept, GapKind};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanError {
    #[error("skill {0} is not in the skill graph")]
    UnknownSkill(SkillId),
    #[error("concept `{0}` is not in the transfer table")]
    UnknownConcept(String),
    #[error("the path already has the gap {0}")]
    GapAlreadyPresent(Gap),
    #[error("the path has no gap {0}")]
    GapNotPresent(Gap),
    #[error("prerequisite cycle between steps: {}", .0.join(", "))]
    Cycle(Vec<String>),
}

/// One thing the learner still needs: a graph skill or a transfer-table concept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(into = "GapRepr")]
pub enum Gap {
    Skill(SkillId),
    Concept(&'static str),
}

impl Gap {
    /// The gap for a transfer-table concept key, if the key exists.
    pub fn concept(key: &str) -> Result<Gap, PlanError> {
        transfer::concept(key)
            .map(|c| Gap::Concept(c.key))
            .ok_or_else(|| PlanError::UnknownConcept(key.to_string()))
    }

    /// Checks that the gap names a graph node or a table concept.
    pub fn validate(self, graph: &SkillGraph) -> Result<Gap, PlanError> {
        match self {
            Gap::Skill(id) if !graph.contains(id) => Err(PlanError::UnknownSkill(id)),
            Gap::Concept(key) => Gap::concept(key),
            gap => Ok(gap),
        }
    }
}

impl fmt::Display for Gap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gap::Skill(id) => write!(f, "skill:{id}"),
            Gap::Concept(key) => write!(f, "concept:{key}"),
        }
    }
}

/// Serialized form of [`Gap`]; concept keys are checked against the table on the way in.
#[derive(Serialize, Deserialize)]
enum GapRepr {
    Skill(SkillId),
    Concept(String),
}

impl<'de> Deserialize<'de> for Gap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let repr = GapRepr::deserialize(deserializer)?;
        Gap::try_from(repr).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<GapRepr> for Gap {
    type Error = PlanError;
    fn try_from(repr: GapRepr) -> Result<Self, Self::Error> {
        match repr {
            GapRepr::Skill(id) => Ok(Gap::Skill(id)),
            GapRepr::Concept(key) => Gap::concept(&key),
        }
    }
}

impl From<Gap> for GapRepr {
    fn from(gap: Gap) -> Self {
        match gap {
            Gap::Skill(id) => GapRepr::Skill(id),
            Gap::Concept(key) => GapRepr::Concept(key.to_string()),
        }
    }
}

/// The graph node a goal points at. Role and Project goals resolve by skill name;
/// when no node matches, the goal has no graph node and the user adds gaps by hand.
pub fn goal_node(graph: &SkillGraph, goal: &Goal) -> Result<Option<SkillId>, PlanError> {
    match goal {
        Goal::Stack(id) if graph.contains(*id) => Ok(Some(*id)),
        Goal::Stack(id) => Err(PlanError::UnknownSkill(*id)),
        Goal::Role(text) | Goal::Project(text) => Ok(graph.find_by_name(text).map(|s| s.id)),
    }
}

/// Gaps for the profile's own goal.
pub fn compute_gaps(graph: &SkillGraph, profile: &Profile) -> Result<Vec<Gap>, PlanError> {
    gaps_for_goal(graph, profile, &profile.goal)
}

/// Gaps for `goal`, using the profile's known skills.
///
/// - Stack: Rust gives the Rust node plus every transfer concept, in table order. Known
///   concepts stay in the path and are marked skipped there.
/// - Any other goal gives the goal node and its ancestors minus known skills, root first.
pub fn gaps_for_goal(
    graph: &SkillGraph,
    profile: &Profile,
    goal: &Goal,
) -> Result<Vec<Gap>, PlanError> {
    let Some(node) = goal_node(graph, goal)? else {
        return Ok(Vec::new());
    };
    if node == SkillId::RUST {
        let mut gaps = Vec::with_capacity(transfer::TABLE.len() + 1);
        if !profile.knows(SkillId::RUST) {
            gaps.push(Gap::Skill(SkillId::RUST));
        }
        gaps.extend(transfer::TABLE.iter().map(|c| Gap::Concept(c.key)));
        return Ok(gaps);
    }
    Ok(goal_chain(graph, node)
        .into_iter()
        .filter(|id| !profile.knows(*id))
        .map(Gap::Skill)
        .collect())
}

/// The goal node and its ancestors, root first.
fn goal_chain(graph: &SkillGraph, node: SkillId) -> Vec<SkillId> {
    let mut chain = graph.ancestors(node);
    chain.reverse();
    chain.push(node);
    chain
}

/// The known skill that covers `concept`, if any. Only `Transfers` concepts can be
/// covered: false friends and new ground are never skipped.
pub fn covered_by(concept: &Concept, profile: &Profile) -> Option<SkillId> {
    match (concept.kind, concept.anchor) {
        (GapKind::Transfers, Some(anchor)) if profile.knows(anchor) => Some(anchor),
        _ => None,
    }
}

/// "You already cover `covered` of `total`", shown before the gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HeadStart {
    pub covered: usize,
    pub total: usize,
}

/// The head start for the profile's goal: covered transfer concepts for Rust, known
/// skills on the goal chain otherwise.
pub fn head_start(graph: &SkillGraph, profile: &Profile) -> Result<HeadStart, PlanError> {
    let Some(node) = goal_node(graph, &profile.goal)? else {
        return Ok(HeadStart {
            covered: 0,
            total: 0,
        });
    };
    if node == SkillId::RUST {
        let covered = transfer::TABLE
            .iter()
            .filter(|c| covered_by(c, profile).is_some())
            .count();
        return Ok(HeadStart {
            covered,
            total: transfer::TABLE.len(),
        });
    }
    let chain = goal_chain(graph, node);
    Ok(HeadStart {
        covered: chain.iter().filter(|id| profile.knows(**id)).count(),
        total: chain.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::graph;
    use crate::profile::tests::{claim, sam};

    #[test]
    fn gap_set_for_graph_goal_excludes_known_skills() {
        let g = graph();
        let profile = Profile {
            name: "test".into(),
            skills: vec![claim(SkillId::TYPESCRIPT, 4), claim(SkillId::JAVASCRIPT, 2)],
            goal: Goal::Stack(SkillId(181)),
        };
        let gaps = compute_gaps(&g, &profile).expect("gaps");
        assert_eq!(
            gaps,
            vec![Gap::Skill(SkillId::JAVASCRIPT), Gap::Skill(SkillId(181))]
        );
    }

    #[test]
    fn gap_set_unknown_goal_is_an_error() {
        let g = graph();
        let mut profile = sam();
        profile.goal = Goal::Stack(SkillId(424_242));
        assert_eq!(
            compute_gaps(&g, &profile),
            Err(PlanError::UnknownSkill(SkillId(424_242)))
        );
    }

    #[test]
    fn gap_set_for_rust_goal_is_rust_plus_every_concept() {
        let g = graph();
        let gaps = compute_gaps(&g, &sam()).expect("gaps");
        assert_eq!(gaps.first(), Some(&Gap::Skill(SkillId::RUST)));
        assert_eq!(gaps.len(), transfer::TABLE.len() + 1);
        for c in transfer::TABLE {
            assert!(gaps.contains(&Gap::Concept(c.key)), "{}", c.key);
        }
    }

    #[test]
    fn gap_set_for_role_goal_resolves_by_name_or_is_empty() {
        let g = graph();
        let mut profile = sam();
        profile.goal = Goal::Role("Angular".into());
        assert_eq!(
            compute_gaps(&g, &profile),
            Ok(vec![Gap::Skill(SkillId(181))])
        );
        profile.goal = Goal::Project("A CLI for my team".into());
        assert_eq!(compute_gaps(&g, &profile), Ok(vec![]));
    }

    #[test]
    fn head_start_counts_covered_transfer_concepts() {
        let g = graph();
        let hs = head_start(&g, &sam()).expect("head start");
        let transfers = transfer::TABLE
            .iter()
            .filter(|c| c.kind == GapKind::Transfers)
            .count();
        assert_eq!(
            hs,
            HeadStart {
                covered: transfers,
                total: transfer::TABLE.len()
            }
        );
    }

    #[test]
    fn gap_serde_round_trip_checks_concept_keys() {
        let gap = Gap::Concept("ownership");
        let json = serde_json::to_string(&gap).expect("serialize");
        assert_eq!(serde_json::from_str::<Gap>(&json).ok(), Some(gap));
        assert!(serde_json::from_str::<Gap>(r#"{"Concept":"nope"}"#).is_err());
    }
}
