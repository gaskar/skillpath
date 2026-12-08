//! Ordered path steps, append-only path versions, edits, dry runs and diffs.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::gap::{Gap, PlanError, gaps_for_goal};
use crate::graph::{SkillGraph, SkillId};
use crate::profile::{Goal, Profile};
use crate::transfer::{self, Concept, GapKind};

/// Stable identity of a step across path versions, e.g. `concept:ownership` or `skill:181`.
/// Evidence is keyed by it, so progress carries over between versions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepKey(String);

impl StepKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Gap> for StepKey {
    fn from(gap: Gap) -> Self {
        StepKey(gap.to_string())
    }
}

impl fmt::Display for StepKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One step of a path: closes one gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub key: StepKey,
    pub gap: Gap,
    pub title: String,
    /// The transfer concept, with the difference, snippets, link and check question.
    /// `None` for a generic step on a graph skill.
    pub concept: Option<&'static Concept>,
    /// The known TypeScript-side skill the step builds on, and its name.
    pub anchor: Option<(SkillId, String)>,
    /// Graph node ids this step closes.
    pub cites: Vec<SkillId>,
    /// Steps that must come before this one (only those present in the version).
    pub after: Vec<StepKey>,
}

impl Step {
    fn build(graph: &SkillGraph, gap: Gap, gaps: &[Gap]) -> Result<Step, PlanError> {
        match gap.validate(graph)? {
            Gap::Skill(id) => {
                let after = graph
                    .ancestors(id)
                    .into_iter()
                    .map(Gap::Skill)
                    .filter(|g| gaps.contains(g))
                    .map(StepKey::from)
                    .collect();
                Ok(Step {
                    key: gap.into(),
                    gap,
                    title: graph.name(id),
                    concept: None,
                    anchor: None,
                    cites: vec![id],
                    after,
                })
            }
            Gap::Concept(key) => {
                let concept =
                    transfer::concept(key).ok_or_else(|| PlanError::UnknownConcept(key.into()))?;
                let after = present_prerequisites(concept, gaps)
                    .into_iter()
                    .map(StepKey::from)
                    .collect();
                Ok(Step {
                    key: gap.into(),
                    gap,
                    title: concept.title.to_string(),
                    concept: Some(concept),
                    anchor: concept.anchor.map(|a| (a, graph.name(a))),
                    cites: vec![SkillId::RUST],
                    after,
                })
            }
        }
    }

    pub fn kind(&self) -> Option<GapKind> {
        self.concept.map(|c| c.kind)
    }

    /// The check question, if the step has transfer content.
    pub fn question(&self) -> Option<&'static str> {
        self.concept.map(|c| c.question)
    }
}

/// The nearest prerequisites of `concept` present in `gaps`: a prerequisite missing from
/// the gaps is resolved through its own prerequisites, so chains survive a removed gap.
fn present_prerequisites(concept: &Concept, gaps: &[Gap]) -> Vec<Gap> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<&'static str> = concept.prerequisites.iter().rev().copied().collect();
    while let Some(key) = stack.pop() {
        if !seen.insert(key) {
            continue;
        }
        let gap = Gap::Concept(key);
        if gaps.contains(&gap) {
            if !out.contains(&gap) {
                out.push(gap);
            }
        } else if let Some(missing) = transfer::concept(key) {
            stack.extend(missing.prerequisites.iter().rev().copied());
        }
    }
    out
}

/// Orders steps so that every step follows the steps in its `after` list (Kahn's
/// algorithm). Ties go to graph skills first in gap order, then concepts in table order.
fn order_steps(steps: Vec<Step>) -> Result<Vec<Step>, PlanError> {
    let rank = |i: usize, step: &Step| match step.gap {
        Gap::Skill(_) => (0, i),
        Gap::Concept(key) => (1, transfer::position(key).unwrap_or(usize::MAX)),
    };
    let index: HashMap<&StepKey, usize> =
        steps.iter().enumerate().map(|(i, s)| (&s.key, i)).collect();
    let mut indegree = vec![0usize; steps.len()];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); steps.len()];
    for (i, step) in steps.iter().enumerate() {
        for before in &step.after {
            if let Some(&b) = index.get(before) {
                indegree[i] += 1;
                dependents[b].push(i);
            }
        }
    }
    let mut ready: BTreeSet<((u8, usize), usize)> = steps
        .iter()
        .enumerate()
        .filter(|(i, _)| indegree[*i] == 0)
        .map(|(i, s)| (rank(i, s), i))
        .collect();
    let mut order = Vec::with_capacity(steps.len());
    while let Some(entry) = ready.pop_first() {
        let i = entry.1;
        order.push(i);
        for &d in &dependents[i] {
            indegree[d] -= 1;
            if indegree[d] == 0 {
                ready.insert((rank(d, &steps[d]), d));
            }
        }
    }
    if order.len() < steps.len() {
        let placed: HashSet<usize> = order.into_iter().collect();
        let stuck = steps
            .iter()
            .enumerate()
            .filter(|(i, _)| !placed.contains(i))
            .map(|(_, s)| s.key.to_string())
            .collect();
        return Err(PlanError::Cycle(stuck));
    }
    let mut slots: Vec<Option<Step>> = steps.into_iter().map(Some).collect();
    Ok(order.into_iter().filter_map(|i| slots[i].take()).collect())
}

/// One immutable version of the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathVersion {
    pub number: u32,
    pub goal: Goal,
    pub gaps: Vec<Gap>,
    /// Steps in prerequisite order.
    pub steps: Vec<Step>,
}

impl PathVersion {
    /// Builds a version from a goal and gaps. Deterministic, so storage only needs
    /// `(number, goal, gaps)`.
    pub fn build(
        graph: &SkillGraph,
        number: u32,
        goal: Goal,
        gaps: Vec<Gap>,
    ) -> Result<PathVersion, PlanError> {
        let steps = gaps
            .iter()
            .map(|&gap| Step::build(graph, gap, &gaps))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PathVersion {
            number,
            goal,
            gaps,
            steps: order_steps(steps)?,
        })
    }

    pub fn step(&self, key: &StepKey) -> Option<&Step> {
        self.steps.iter().find(|s| &s.key == key)
    }
}

/// A change to the path. Shared by forms and Tutor proposals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathEdit {
    AddGap(Gap),
    RemoveGap(Gap),
    ChangeGoal(Goal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Change {
    Kept,
    Dropped,
    Inserted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffEntry {
    pub key: StepKey,
    pub title: String,
    pub change: Change,
}

/// The rebase diff between two versions: the new version's steps in order (kept or
/// inserted), then the dropped steps in their old order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathDiff {
    pub from: u32,
    pub to: u32,
    pub entries: Vec<DiffEntry>,
}

impl PathDiff {
    pub fn count(&self, change: Change) -> usize {
        self.entries.iter().filter(|e| e.change == change).count()
    }

    pub fn change_of(&self, key: &StepKey) -> Option<Change> {
        self.entries
            .iter()
            .find(|e| &e.key == key)
            .map(|e| e.change)
    }
}

/// Classifies every step of `a` and `b` as kept, dropped or inserted.
pub fn diff(a: &PathVersion, b: &PathVersion) -> PathDiff {
    let in_a: HashSet<&StepKey> = a.steps.iter().map(|s| &s.key).collect();
    let in_b: HashSet<&StepKey> = b.steps.iter().map(|s| &s.key).collect();
    let entry = |s: &Step, change| DiffEntry {
        key: s.key.clone(),
        title: s.title.clone(),
        change,
    };
    let mut entries: Vec<DiffEntry> = b
        .steps
        .iter()
        .map(|s| {
            entry(
                s,
                if in_a.contains(&s.key) {
                    Change::Kept
                } else {
                    Change::Inserted
                },
            )
        })
        .collect();
    entries.extend(
        a.steps
            .iter()
            .filter(|s| !in_b.contains(&s.key))
            .map(|s| entry(s, Change::Dropped)),
    );
    PathDiff {
        from: a.number,
        to: b.number,
        entries,
    }
}

/// Append-only list of path versions. Earlier versions never change (INV-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathHistory {
    versions: Vec<PathVersion>,
}

impl PathHistory {
    /// Starts a history with version 1 built from the profile's goal.
    pub fn new(graph: &SkillGraph, profile: &Profile) -> Result<PathHistory, PlanError> {
        let gaps = gaps_for_goal(graph, profile, &profile.goal)?;
        let first = PathVersion::build(graph, 1, profile.goal.clone(), gaps)?;
        Ok(PathHistory {
            versions: vec![first],
        })
    }

    /// Restores a history from stored versions, e.g. rebuilt with [`PathVersion::build`].
    /// Returns `None` when `versions` is empty.
    pub fn from_versions(versions: Vec<PathVersion>) -> Option<PathHistory> {
        (!versions.is_empty()).then_some(PathHistory { versions })
    }

    pub fn versions(&self) -> &[PathVersion] {
        &self.versions
    }

    pub fn len(&self) -> usize {
        self.versions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.versions.is_empty()
    }

    /// The latest version.
    pub fn current(&self) -> &PathVersion {
        // `versions` is never empty: built with one version, and only ever appended to.
        &self.versions[self.versions.len() - 1]
    }

    pub fn get(&self, number: u32) -> Option<&PathVersion> {
        self.versions.iter().find(|v| v.number == number)
    }

    /// Builds the version `edit` would create, without recording it.
    fn propose(
        &self,
        graph: &SkillGraph,
        profile: &Profile,
        edit: &PathEdit,
    ) -> Result<PathVersion, PlanError> {
        let current = self.current();
        let number = current.number + 1;
        match edit {
            PathEdit::AddGap(gap) => {
                let gap = gap.validate(graph)?;
                if current.gaps.contains(&gap) {
                    return Err(PlanError::GapAlreadyPresent(gap));
                }
                let mut gaps = current.gaps.clone();
                gaps.push(gap);
                PathVersion::build(graph, number, current.goal.clone(), gaps)
            }
            PathEdit::RemoveGap(gap) => {
                if !current.gaps.contains(gap) {
                    return Err(PlanError::GapNotPresent(*gap));
                }
                let gaps = current.gaps.iter().copied().filter(|g| g != gap).collect();
                PathVersion::build(graph, number, current.goal.clone(), gaps)
            }
            PathEdit::ChangeGoal(goal) => {
                let gaps = gaps_for_goal(graph, profile, goal)?;
                PathVersion::build(graph, number, goal.clone(), gaps)
            }
        }
    }

    /// Applies `edit` and returns the new version. Earlier versions stay unchanged.
    pub fn apply(
        &mut self,
        graph: &SkillGraph,
        profile: &Profile,
        edit: &PathEdit,
    ) -> Result<&PathVersion, PlanError> {
        let next = self.propose(graph, profile, edit)?;
        self.versions.push(next);
        Ok(self.current())
    }

    /// The diff `edit` would produce, without creating a version.
    pub fn dry_run(
        &self,
        graph: &SkillGraph,
        profile: &Profile,
        edit: &PathEdit,
    ) -> Result<PathDiff, PlanError> {
        let next = self.propose(graph, profile, edit)?;
        Ok(diff(self.current(), &next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::graph;
    use crate::profile::tests::sam;

    fn key(gap: Gap) -> StepKey {
        gap.into()
    }

    fn position(v: &PathVersion, k: &StepKey) -> usize {
        v.steps
            .iter()
            .position(|s| &s.key == k)
            .expect("step present")
    }

    #[test]
    fn ordering_puts_prerequisites_first() {
        let g = graph();
        let history = PathHistory::new(&g, &sam()).expect("history");
        let v = history.current();
        assert_eq!(v.steps.len(), transfer::TABLE.len() + 1);
        for step in &v.steps {
            for before in &step.after {
                assert!(
                    position(v, before) < position(v, &step.key),
                    "{before} must precede {}",
                    step.key
                );
            }
        }
        // Every table prerequisite is present, so every edge is recorded.
        let lifetimes = v.step(&key(Gap::Concept("lifetimes"))).expect("lifetimes");
        assert_eq!(lifetimes.after.len(), 2);
    }

    #[test]
    fn ordering_ties_keep_table_order() {
        let g = graph();
        let v = PathHistory::new(&g, &sam())
            .expect("history")
            .current()
            .clone();
        let keys: Vec<&str> = v.steps.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "skill:5000",
                "concept:package-manager",
                "concept:modules",
                "concept:generics",
                "concept:enums",
                "concept:option",
                "concept:result",
                "concept:ownership",
                "concept:borrowing",
                "concept:no-gc",
                "concept:closures",
                "concept:traits",
                "concept:iterators",
                "concept:lifetimes",
                "concept:futures",
                "concept:send-sync",
                "concept:macros",
            ]
        );
    }

    #[test]
    fn ordering_graph_parent_chain() {
        let g = graph();
        let gaps = vec![
            Gap::Skill(SkillId(181)),
            Gap::Skill(SkillId::TYPESCRIPT),
            Gap::Skill(SkillId::JAVASCRIPT),
        ];
        let v = PathVersion::build(&g, 1, Goal::Stack(SkillId(181)), gaps).expect("build");
        let keys: Vec<&str> = v.steps.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, vec!["skill:7", "skill:26", "skill:181"]);
        assert_eq!(v.steps[2].cites, vec![SkillId(181)]);
        assert!(
            v.steps[2].question().is_none(),
            "graph skills get a generic step"
        );
    }

    #[test]
    fn ordering_cycle_is_an_error() {
        let step = |k: &'static str, after: &'static str| Step {
            key: StepKey(k.into()),
            gap: Gap::Concept("macros"),
            title: k.into(),
            concept: None,
            anchor: None,
            cites: vec![],
            after: vec![StepKey(after.into())],
        };
        let result = order_steps(vec![step("a", "b"), step("b", "a")]);
        assert!(matches!(result, Err(PlanError::Cycle(keys)) if keys.len() == 2));
    }

    #[test]
    fn steps_cite_nodes_and_carry_checks() {
        let g = graph();
        let v = PathHistory::new(&g, &sam())
            .expect("history")
            .current()
            .clone();
        for step in &v.steps {
            assert!(!step.cites.is_empty(), "{} cites nothing", step.key);
            assert!(step.cites.iter().all(|id| g.contains(*id)));
        }
        let traits = v.step(&key(Gap::Concept("traits"))).expect("traits");
        assert!(traits.question().is_some());
        assert_eq!(
            traits.anchor,
            Some((SkillId::TYPESCRIPT, "TypeScript".into()))
        );
    }

    #[test]
    fn diff_classifies_kept_dropped_inserted() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        history
            .apply(&g, &profile, &PathEdit::RemoveGap(Gap::Concept("macros")))
            .expect("remove");
        history
            .apply(&g, &profile, &PathEdit::AddGap(Gap::Skill(SkillId::GOLANG)))
            .expect("add");
        let v1 = history.get(1).expect("v1");
        let v3 = history.get(3).expect("v3");
        let d = diff(v1, v3);
        assert_eq!((d.from, d.to), (1, 3));
        assert_eq!(
            d.change_of(&key(Gap::Concept("macros"))),
            Some(Change::Dropped)
        );
        assert_eq!(
            d.change_of(&key(Gap::Skill(SkillId::GOLANG))),
            Some(Change::Inserted)
        );
        assert_eq!(
            d.change_of(&key(Gap::Concept("ownership"))),
            Some(Change::Kept)
        );
        assert_eq!(d.count(Change::Kept), v1.steps.len() - 1);
        assert_eq!(d.entries.len(), v1.steps.len() + 1);
    }

    #[test]
    fn apply_appends_and_leaves_earlier_versions_unchanged() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        let v1_before = history.current().clone();
        let v2 = history
            .apply(
                &g,
                &profile,
                &PathEdit::ChangeGoal(Goal::Stack(SkillId(181))),
            )
            .expect("change goal")
            .clone();
        assert_eq!(v2.number, 2);
        assert_eq!(v2.gaps, vec![Gap::Skill(SkillId(181))]);
        assert_eq!(history.len(), 2);
        assert_eq!(history.get(1), Some(&v1_before));
    }

    #[test]
    fn dry_run_returns_diff_without_creating_a_version() {
        let g = graph();
        let profile = sam();
        let history = PathHistory::new(&g, &profile).expect("history");
        let edit = PathEdit::RemoveGap(Gap::Concept("lifetimes"));
        let d = history.dry_run(&g, &profile, &edit).expect("dry run");
        assert_eq!(d.count(Change::Dropped), 1);
        assert_eq!(d.count(Change::Inserted), 0);
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn dry_run_unknown_gap_is_an_error() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        let missing = Gap::Skill(SkillId::GOLANG);
        assert_eq!(
            history.dry_run(&g, &profile, &PathEdit::RemoveGap(missing)),
            Err(PlanError::GapNotPresent(missing))
        );
        assert_eq!(
            history
                .apply(
                    &g,
                    &profile,
                    &PathEdit::AddGap(Gap::Skill(SkillId(424_242)))
                )
                .err(),
            Some(PlanError::UnknownSkill(SkillId(424_242)))
        );
        assert_eq!(
            history
                .apply(&g, &profile, &PathEdit::AddGap(Gap::Concept("ownership")))
                .err(),
            Some(PlanError::GapAlreadyPresent(Gap::Concept("ownership")))
        );
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn removing_a_prerequisite_drops_the_edge() {
        let g = graph();
        let profile = sam();
        let mut history = PathHistory::new(&g, &profile).expect("history");
        let v2 = history
            .apply(
                &g,
                &profile,
                &PathEdit::RemoveGap(Gap::Concept("borrowing")),
            )
            .expect("remove");
        let lifetimes = v2.step(&key(Gap::Concept("lifetimes"))).expect("lifetimes");
        assert_eq!(
            lifetimes.after,
            vec![
                key(Gap::Concept("ownership")),
                key(Gap::Concept("generics"))
            ]
        );
        let closures = v2.step(&key(Gap::Concept("closures"))).expect("closures");
        assert_eq!(closures.after, vec![key(Gap::Concept("ownership"))]);
        assert!(
            position(v2, &key(Gap::Concept("ownership")))
                < position(v2, &key(Gap::Concept("closures")))
        );
    }
}
