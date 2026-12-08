//! Step states derived from the append-only evidence log, recomputed on every call.
//!
//! Evidence is keyed by [`StepKey`] and the version it was recorded in. States for
//! version n count evidence from versions up to n, so completed steps carry over to
//! later versions without copying, and earlier versions never change.

use serde::{Deserialize, Serialize};

use crate::gap::covered_by;
use crate::path::{PathVersion, Step, StepKey};
use crate::profile::Profile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Correct,
    Incorrect,
    /// Grading failed; the answer is kept for a later retry.
    PendingReview,
}

/// One entry of the evidence log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    /// The path version the evidence was recorded in.
    pub version: u32,
    pub step: StepKey,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum StepState {
    Todo,
    Done,
    /// Already known; the reason names the known skill.
    Skipped(String),
    PendingReview,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepProgress {
    pub key: StepKey,
    pub state: StepState,
}

fn state_of(version: &PathVersion, step: &Step, profile: &Profile, log: &[Evidence]) -> StepState {
    let relevant = || {
        log.iter()
            .filter(|e| e.version <= version.number && e.step == step.key)
    };
    if relevant().any(|e| e.outcome == Outcome::Correct) {
        return StepState::Done;
    }
    if relevant().next_back().map(|e| e.outcome) == Some(Outcome::PendingReview) {
        return StepState::PendingReview;
    }
    if let Some(concept) = step.concept
        && covered_by(concept, profile).is_some()
        && let Some((_, name)) = &step.anchor
    {
        return StepState::Skipped(format!("You know this from {name}"));
    }
    StepState::Todo
}

/// The state of every step of `version`, in step order.
///
/// - Done: correct evidence for the step's key in this version or an earlier one.
/// - PendingReview: the latest evidence for the key is waiting for a grade.
/// - Skipped: a `Transfers` concept whose anchor skill the profile knows.
/// - Todo: everything else. Evidence for steps not in the version is ignored.
pub fn derive_states(
    version: &PathVersion,
    profile: &Profile,
    log: &[Evidence],
) -> Vec<StepProgress> {
    version
        .steps
        .iter()
        .map(|step| StepProgress {
            key: step.key.clone(),
            state: state_of(version, step, profile, log),
        })
        .collect()
}

/// The first step still to do, in path order.
pub fn next_step<'a>(version: &'a PathVersion, states: &[StepProgress]) -> Option<&'a Step> {
    states
        .iter()
        .find(|p| p.state == StepState::Todo)
        .and_then(|p| version.step(&p.key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gap::Gap;
    use crate::graph::SkillId;
    use crate::graph::tests::graph;
    use crate::path::{PathEdit, PathHistory};
    use crate::profile::Goal;
    use crate::profile::tests::{claim, sam};

    fn key(k: &'static str) -> StepKey {
        Gap::Concept(k).into()
    }

    fn state<'a>(states: &'a [StepProgress], k: &StepKey) -> &'a StepState {
        &states
            .iter()
            .find(|p| &p.key == k)
            .expect("step present")
            .state
    }

    fn evidence(version: u32, k: &'static str, outcome: Outcome) -> Evidence {
        Evidence {
            version,
            step: key(k),
            outcome,
        }
    }

    #[test]
    fn skip_known_transfer_concept_names_typescript() {
        let g = graph();
        let profile = sam();
        let history = PathHistory::new(&g, &profile).expect("history");
        let states = derive_states(history.current(), &profile, &[]);
        assert_eq!(
            state(&states, &key("generics")),
            &StepState::Skipped("You know this from TypeScript".into())
        );
        // False friends are never skipped, even with a known anchor.
        assert_eq!(state(&states, &key("traits")), &StepState::Todo);
        // A level-2 anchor is not known.
        let mut novice = profile.clone();
        novice.skills = vec![claim(SkillId::TYPESCRIPT, 2)];
        let states = derive_states(history.current(), &novice, &[]);
        assert_eq!(state(&states, &key("generics")), &StepState::Todo);
    }

    #[test]
    fn derived_states_follow_the_evidence_log() {
        let g = graph();
        let profile = sam();
        let history = PathHistory::new(&g, &profile).expect("history");
        let v1 = history.current();
        let log = vec![
            evidence(1, "ownership", Outcome::Incorrect),
            evidence(1, "ownership", Outcome::Correct),
            evidence(1, "borrowing", Outcome::Incorrect),
            evidence(1, "lifetimes", Outcome::PendingReview),
            evidence(2, "enums", Outcome::Correct), // from a later version: ignored for v1
            Evidence {
                version: 1,
                step: StepKey::from(Gap::Skill(SkillId::GOLANG)),
                outcome: Outcome::Correct,
            },
        ];
        let states = derive_states(v1, &profile, &log);
        assert_eq!(states.len(), v1.steps.len());
        assert_eq!(state(&states, &key("ownership")), &StepState::Done);
        assert_eq!(state(&states, &key("borrowing")), &StepState::Todo);
        assert_eq!(state(&states, &key("lifetimes")), &StepState::PendingReview);
        assert_eq!(state(&states, &key("enums")), &StepState::Todo);
        // Recomputing gives the same answer.
        assert_eq!(derive_states(v1, &profile, &log), states);
    }

    #[test]
    fn carry_over_keeps_done_steps_in_new_version() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        let done = ["enums", "option", "ownership"];
        let log: Vec<Evidence> = done
            .iter()
            .map(|k| evidence(1, k, Outcome::Correct))
            .collect();

        let v1_states = derive_states(history.current(), &profile, &log);
        history
            .apply(
                &g,
                &profile,
                &PathEdit::ChangeGoal(Goal::Role("Rust".into())),
            )
            .expect("goal change");
        let v2 = history.current();
        assert_eq!(v2.number, 2);
        let v2_states = derive_states(v2, &profile, &log);
        for k in done {
            assert_eq!(state(&v2_states, &key(k)), &StepState::Done, "{k}");
        }
        // Version 1 is unchanged by the edit.
        let v1 = history.get(1).expect("v1");
        assert_eq!(derive_states(v1, &profile, &log), v1_states);
    }

    #[test]
    fn carry_over_across_a_path_change_with_dropped_and_inserted_steps() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        let mut log: Vec<Evidence> = ["enums", "ownership", "macros"]
            .iter()
            .map(|k| evidence(1, k, Outcome::Correct))
            .collect();
        history
            .apply(&g, &profile, &PathEdit::RemoveGap(Gap::Concept("macros")))
            .expect("remove");
        let golang = StepKey::from(Gap::Skill(SkillId::GOLANG));
        let v3 = history
            .apply(&g, &profile, &PathEdit::AddGap(Gap::Skill(SkillId::GOLANG)))
            .expect("add")
            .clone();
        let d = crate::path::diff(history.get(1).expect("v1"), &v3);
        assert_eq!(d.count(crate::path::Change::Dropped), 1);
        assert_eq!(d.count(crate::path::Change::Inserted), 1);

        let states = derive_states(&v3, &profile, &log);
        assert_eq!(state(&states, &key("enums")), &StepState::Done);
        assert_eq!(state(&states, &key("ownership")), &StepState::Done);
        assert!(
            v3.step(&key("macros")).is_none(),
            "dropped step has no state"
        );
        assert_eq!(state(&states, &golang), &StepState::Todo);
        assert_eq!(state(&states, &key("borrowing")), &StepState::Todo);

        // New evidence recorded in v3 recomputes v3 but leaves v1 as it was.
        log.push(evidence(3, "borrowing", Outcome::Correct));
        let states = derive_states(&v3, &profile, &log);
        assert_eq!(state(&states, &key("borrowing")), &StepState::Done);
        let v1 = history.get(1).expect("v1");
        let v1_states = derive_states(v1, &profile, &log);
        assert_eq!(state(&v1_states, &key("borrowing")), &StepState::Todo);
        assert_eq!(state(&v1_states, &key("macros")), &StepState::Done);
    }

    #[test]
    fn next_step_is_first_todo() {
        let g = graph();
        let profile = sam();
        let history = PathHistory::new(&g, &profile).expect("history");
        let v1 = history.current();
        let log = vec![Evidence {
            version: 1,
            step: StepKey::from(Gap::Skill(SkillId::RUST)),
            outcome: Outcome::Correct,
        }];
        let states = derive_states(v1, &profile, &log);
        // Rust is done; package-manager, modules and generics are skipped for Sam.
        let next = next_step(v1, &states).map(|s| s.key.clone());
        assert_eq!(next, Some(key("enums")));
    }
}
