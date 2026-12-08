//! The skill graph: `skills.json` loaded read-only, with a Rust node grafted in memory.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A skill node id from `skills.json`, or [`SkillId::RUST`] for the grafted node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SkillId(pub u32);

impl SkillId {
    /// The grafted Rust node. Outside the file's id range (max 1628).
    pub const RUST: SkillId = SkillId(5000);
    pub const JAVASCRIPT: SkillId = SkillId(7);
    pub const TYPESCRIPT: SkillId = SkillId(26);
    pub const NODE_JS: SkillId = SkillId(33);
    pub const REACT_JS: SkillId = SkillId(9);
    pub const CPP: SkillId = SkillId(90);
    pub const GOLANG: SkillId = SkillId(52);
}

impl fmt::Display for SkillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// One node of the skill graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub parent_id: Option<SkillId>,
}

#[derive(Debug, Error)]
pub enum GraphError {
    #[error("cannot read skill graph {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("skill graph is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("skill id {0} appears more than once")]
    DuplicateId(SkillId),
    #[error("skill {child} names unknown parent {parent}")]
    UnknownParent { child: SkillId, parent: SkillId },
}

/// The in-memory skill graph. The source file is only ever read.
#[derive(Debug, Clone)]
pub struct SkillGraph {
    /// Nodes in file order, with the grafted Rust node last.
    skills: Vec<Skill>,
    index: HashMap<SkillId, usize>,
    /// Informational links (not prerequisites), stored in both directions.
    related: HashMap<SkillId, Vec<SkillId>>,
}

impl SkillGraph {
    /// Reads `skills.json` and grafts the Rust node.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, GraphError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|source| GraphError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_json(&text)
    }

    /// Parses the `skills.json` format and grafts the Rust node.
    pub fn from_json(text: &str) -> Result<Self, GraphError> {
        let skills: Vec<Skill> = serde_json::from_str(text)?;
        Self::from_skills(skills)
    }

    fn from_skills(mut skills: Vec<Skill>) -> Result<Self, GraphError> {
        // Decision D3: Rust is a root with related links to C++ and Golang.
        skills.push(Skill {
            id: SkillId::RUST,
            name: "Rust".to_string(),
            parent_id: None,
        });

        let mut index = HashMap::with_capacity(skills.len());
        for (i, skill) in skills.iter().enumerate() {
            if index.insert(skill.id, i).is_some() {
                return Err(GraphError::DuplicateId(skill.id));
            }
        }
        for skill in &skills {
            if let Some(parent) = skill.parent_id
                && !index.contains_key(&parent)
            {
                return Err(GraphError::UnknownParent {
                    child: skill.id,
                    parent,
                });
            }
        }

        let mut graph = SkillGraph {
            skills,
            index,
            related: HashMap::new(),
        };
        for other in [SkillId::CPP, SkillId::GOLANG] {
            if graph.contains(other) {
                graph.relate(SkillId::RUST, other);
            }
        }
        Ok(graph)
    }

    fn relate(&mut self, a: SkillId, b: SkillId) {
        self.related.entry(a).or_default().push(b);
        self.related.entry(b).or_default().push(a);
    }

    pub fn len(&self) -> usize {
        self.skills.len()
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    pub fn contains(&self, id: SkillId) -> bool {
        self.index.contains_key(&id)
    }

    pub fn get(&self, id: SkillId) -> Option<&Skill> {
        self.index.get(&id).and_then(|&i| self.skills.get(i))
    }

    /// The skill's name, or its id as text when the id is unknown.
    pub fn name(&self, id: SkillId) -> String {
        self.get(id)
            .map_or_else(|| format!("skill {id}"), |s| s.name.clone())
    }

    /// Case-insensitive exact match on the skill name.
    pub fn find_by_name(&self, name: &str) -> Option<&Skill> {
        let wanted = name.trim();
        self.skills
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(wanted))
    }

    /// Parent chain of `id`, nearest parent first, root last. Empty for a root or an unknown id.
    pub fn ancestors(&self, id: SkillId) -> Vec<SkillId> {
        let mut out = Vec::new();
        let mut seen = HashSet::from([id]);
        let mut current = self.get(id).and_then(|s| s.parent_id);
        while let Some(parent) = current {
            if !seen.insert(parent) {
                break; // parent cycle in the data: stop rather than loop forever
            }
            out.push(parent);
            current = self.get(parent).and_then(|s| s.parent_id);
        }
        out
    }

    /// Informational links of `id`. Not prerequisites.
    pub fn related(&self, id: SkillId) -> &[SkillId] {
        self.related.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn skills(&self) -> impl Iterator<Item = &Skill> {
        self.skills.iter()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    pub(crate) fn skills_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills.json")
    }

    pub(crate) fn graph() -> SkillGraph {
        SkillGraph::load(skills_path()).expect("skills.json loads")
    }

    fn file_hash(path: &Path) -> u64 {
        let bytes = std::fs::read(path).expect("read skills.json");
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        h.finish()
    }

    #[test]
    fn graft_adds_rust_and_leaves_file_untouched() {
        let path = skills_path();
        let before = file_hash(&path);
        let g = graph();
        let after = file_hash(&path);
        assert_eq!(before, after, "skills.json bytes changed");
        assert_eq!(g.len(), 101);
        let rust = g.get(SkillId::RUST).expect("Rust grafted");
        assert_eq!(rust.name, "Rust");
        assert_eq!(rust.parent_id, None);
        assert_eq!(g.find_by_name("rust").map(|s| s.id), Some(SkillId::RUST));
    }

    #[test]
    fn graft_relates_rust_to_cpp_and_golang() {
        let g = graph();
        assert_eq!(g.related(SkillId::RUST), &[SkillId::CPP, SkillId::GOLANG]);
        assert!(g.related(SkillId::CPP).contains(&SkillId::RUST));
        assert!(
            g.ancestors(SkillId::RUST).is_empty(),
            "related is not a prerequisite"
        );
    }

    #[test]
    fn ancestors_follow_parent_chain() {
        let g = graph();
        assert_eq!(
            g.ancestors(SkillId(181)),
            vec![SkillId::TYPESCRIPT, SkillId::JAVASCRIPT]
        );
        assert!(g.ancestors(SkillId(999_999)).is_empty());
        assert_eq!(g.name(SkillId::REACT_JS), "React.js");
    }

    #[test]
    fn missing_file_is_an_error() {
        let err = SkillGraph::load("/nonexistent/skills.json").err();
        assert!(matches!(err, Some(GraphError::Io { .. })));
    }

    #[test]
    fn bad_json_is_an_error() {
        assert!(matches!(
            SkillGraph::from_json("[{\"id\": 1"),
            Err(GraphError::Json(_))
        ));
    }

    #[test]
    fn duplicate_and_dangling_ids_are_errors() {
        let dup = r#"[{"id":1,"name":"A","parent_id":null},{"id":1,"name":"B","parent_id":null}]"#;
        assert!(matches!(
            SkillGraph::from_json(dup),
            Err(GraphError::DuplicateId(SkillId(1)))
        ));
        let rust_clash = r#"[{"id":5000,"name":"X","parent_id":null}]"#;
        assert!(matches!(
            SkillGraph::from_json(rust_clash),
            Err(GraphError::DuplicateId(SkillId::RUST))
        ));
        let dangling = r#"[{"id":1,"name":"A","parent_id":2}]"#;
        assert!(matches!(
            SkillGraph::from_json(dangling),
            Err(GraphError::UnknownParent { .. })
        ));
    }
}
