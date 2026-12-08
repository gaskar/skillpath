//! The learner's profile: claimed skills with levels, and a goal.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::graph::SkillId;

/// The level at which a claimed skill counts as known.
pub const KNOWN_LEVEL: u8 = 3;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProfileError {
    #[error("level must be between 1 and 5, got {0}")]
    InvalidLevel(u8),
}

/// A self-assessed level from 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Level(u8);

impl Level {
    pub fn new(value: u8) -> Result<Self, ProfileError> {
        if (1..=5).contains(&value) {
            Ok(Level(value))
        } else {
            Err(ProfileError::InvalidLevel(value))
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Level {
    type Error = ProfileError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Level::new(value)
    }
}

impl From<Level> for u8 {
    fn from(level: Level) -> u8 {
        level.0
    }
}

/// One skill the learner claims, with an optional "how I know" note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimedSkill {
    pub skill: SkillId,
    pub level: Level,
    pub years: u8,
    pub note: Option<String>,
}

/// What the learner is aiming for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    Role(String),
    Project(String),
    Stack(SkillId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub skills: Vec<ClaimedSkill>,
    pub goal: Goal,
}

impl Profile {
    /// The claimed level for `skill`, if claimed.
    pub fn level_of(&self, skill: SkillId) -> Option<Level> {
        self.skills
            .iter()
            .filter(|c| c.skill == skill)
            .map(|c| c.level)
            .max()
    }

    /// A claimed skill counts as known at level 3 or above.
    pub fn knows(&self, skill: SkillId) -> bool {
        self.level_of(skill).is_some_and(|l| l.get() >= KNOWN_LEVEL)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn claim(skill: SkillId, level: u8) -> ClaimedSkill {
        ClaimedSkill {
            skill,
            level: Level::new(level).expect("valid level"),
            years: 2,
            note: None,
        }
    }

    /// The seeded persona: a TypeScript developer moving to Rust.
    pub(crate) fn sam() -> Profile {
        Profile {
            name: "Sam".to_string(),
            skills: vec![
                claim(SkillId::TYPESCRIPT, 4),
                claim(SkillId::JAVASCRIPT, 4),
                claim(SkillId::REACT_JS, 3),
                claim(SkillId::NODE_JS, 3),
            ],
            goal: Goal::Stack(SkillId::RUST),
        }
    }

    #[test]
    fn level_is_validated() {
        assert!(Level::new(0).is_err());
        assert!(Level::new(6).is_err());
        assert_eq!(Level::new(5).map(Level::get), Ok(5));
        assert!(serde_json::from_str::<Level>("9").is_err());
        assert_eq!(serde_json::from_str::<Level>("3").ok(), Level::new(3).ok());
    }

    #[test]
    fn knows_at_level_three_or_above() {
        let mut p = sam();
        p.skills.push(claim(SkillId::GOLANG, 2));
        assert!(p.knows(SkillId::TYPESCRIPT));
        assert!(p.knows(SkillId::NODE_JS));
        assert!(!p.knows(SkillId::GOLANG));
        assert!(!p.knows(SkillId::CPP));
    }
}
