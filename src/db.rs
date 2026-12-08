//! SQLite storage for profiles, append-only path versions, the insert-only evidence log and
//! the insert-only explanation reviews (decisions D5, D6 and D4).
//!
//! Queries are checked at runtime (`sqlx::query`, not `query!`), so a fresh clone builds
//! with no `DATABASE_URL`. Migrations are embedded at compile time. Goals and gaps are
//! stored as serde JSON text, and a stored version is rebuilt with [`PathVersion::build`].

use std::collections::HashMap;
use std::str::FromStr;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::{Row, Sqlite, Transaction};
use thiserror::Error;

use crate::gap::{Gap, PlanError};
use crate::graph::{SkillGraph, SkillId};
use crate::path::{PathHistory, PathVersion, StepKey};
use crate::profile::{ClaimedSkill, Goal, Level, Profile, ProfileError};
use crate::progress::{Evidence, Outcome};
use crate::web::Source;

/// A profile's row id.
pub type ProfileId = i64;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("database migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("stored JSON is not valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("stored path cannot be rebuilt: {0}")]
    Plan(#[from] PlanError),
    #[error("seed profile is not valid: {0}")]
    Profile(#[from] ProfileError),
    #[error("stored data is not valid: {0}")]
    Corrupt(String),
}

/// One entry of the profile switcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: ProfileId,
    pub name: String,
    pub goal: Goal,
}

/// One stored check answer: the evidence the step states are derived from, plus what was
/// answered (the option index), the optional free-text explanation, and the grade feedback
/// with its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The row id; ignored by [`Db::append_evidence`], which returns the new one.
    pub id: i64,
    pub evidence: Evidence,
    pub choice: Option<u32>,
    pub note: Option<String>,
    /// The multiple-choice feedback shown with the result. `None` on rows from before
    /// story 4.
    pub feedback: Option<String>,
    pub source: Option<Source>,
}

/// Whether an explanation was graded or is waiting for a retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Graded,
    Pending,
}

/// One grading attempt of an explanation. The latest per evidence id is the one shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReview {
    pub evidence_id: i64,
    pub status: ReviewStatus,
    /// `sound`, `partial` or `wrong` for a graded review.
    pub verdict: Option<String>,
    pub feedback: Option<String>,
    pub source: Option<Source>,
}

fn outcome_text(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Correct => "Correct",
        Outcome::Incorrect => "Incorrect",
        Outcome::PendingReview => "PendingReview",
    }
}

fn parse_outcome(text: &str) -> Result<Outcome, DbError> {
    match text {
        "Correct" => Ok(Outcome::Correct),
        "Incorrect" => Ok(Outcome::Incorrect),
        "PendingReview" => Ok(Outcome::PendingReview),
        other => Err(DbError::Corrupt(format!("evidence outcome {other}"))),
    }
}

/// The database handle. Cheap to clone: it wraps a connection pool.
#[derive(Debug, Clone)]
pub struct Db {
    pool: SqlitePool,
}

/// The seeded persona: a TypeScript developer moving to Rust.
pub fn demo_profile() -> Result<Profile, ProfileError> {
    let claim = |skill, level| -> Result<ClaimedSkill, ProfileError> {
        Ok(ClaimedSkill {
            skill,
            level: Level::new(level)?,
            years: 0,
            note: None,
        })
    };
    Ok(Profile {
        name: "Sam (demo)".to_string(),
        skills: vec![
            claim(SkillId::TYPESCRIPT, 4)?,
            claim(SkillId::JAVASCRIPT, 4)?,
            claim(SkillId::REACT_JS, 3)?,
            claim(SkillId::NODE_JS, 3)?,
        ],
        goal: Goal::Stack(SkillId::RUST),
    })
}

impl Db {
    /// Opens (or creates) the database at `url`, runs the migrations, and seeds the demo
    /// profile when there are no profiles yet.
    pub async fn open(url: &str, graph: &SkillGraph) -> Result<Db, DbError> {
        let options = SqliteConnectOptions::from_str(url)?
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        sqlx::migrate!().run(&pool).await?;
        let db = Db { pool };
        db.seed(graph).await?;
        Ok(db)
    }

    async fn seed(&self, graph: &SkillGraph) -> Result<(), DbError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM profiles")
            .fetch_one(&self.pool)
            .await?;
        if count == 0 {
            self.create_profile(graph, &demo_profile()?).await?;
        }
        Ok(())
    }

    /// All profiles, lowest id first.
    pub async fn list_profiles(&self) -> Result<Vec<ProfileSummary>, DbError> {
        let rows = sqlx::query("SELECT id, name, goal FROM profiles ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter()
            .map(|row| {
                Ok(ProfileSummary {
                    id: row.try_get("id")?,
                    name: row.try_get("name")?,
                    goal: serde_json::from_str(row.try_get::<&str, _>("goal")?)?,
                })
            })
            .collect()
    }

    /// The profile and its path history, or `None` when the id is unknown.
    pub async fn load_profile(
        &self,
        graph: &SkillGraph,
        id: ProfileId,
    ) -> Result<Option<(Profile, PathHistory)>, DbError> {
        let Some(row) = sqlx::query("SELECT name, goal FROM profiles WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(None);
        };
        let name: String = row.try_get("name")?;
        let goal: Goal = serde_json::from_str(row.try_get::<&str, _>("goal")?)?;

        let skills = sqlx::query(
            "SELECT skill_id, level, years, note FROM claimed_skills \
             WHERE profile_id = ? ORDER BY position",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| claimed_skill(&row))
        .collect::<Result<Vec<_>, _>>()?;

        let versions = sqlx::query(
            "SELECT number, goal, gaps FROM path_versions WHERE profile_id = ? ORDER BY number",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            let number: i64 = row.try_get("number")?;
            let number = u32::try_from(number)
                .map_err(|_| DbError::Corrupt(format!("path version number {number}")))?;
            let goal: Goal = serde_json::from_str(row.try_get::<&str, _>("goal")?)?;
            let gaps: Vec<Gap> = serde_json::from_str(row.try_get::<&str, _>("gaps")?)?;
            Ok(PathVersion::build(graph, number, goal, gaps)?)
        })
        .collect::<Result<Vec<_>, DbError>>()?;
        let history = PathHistory::from_versions(versions)
            .ok_or_else(|| DbError::Corrupt(format!("profile {id} has no path version")))?;

        Ok(Some((Profile { name, skills, goal }, history)))
    }

    /// Stores a new profile with path v1 built from its goal, and returns its id.
    pub async fn create_profile(
        &self,
        graph: &SkillGraph,
        profile: &Profile,
    ) -> Result<ProfileId, DbError> {
        let history = PathHistory::new(graph, profile)?;
        let mut tx = self.pool.begin().await?;
        let id: ProfileId =
            sqlx::query_scalar("INSERT INTO profiles (name, goal) VALUES (?, ?) RETURNING id")
                .bind(&profile.name)
                .bind(serde_json::to_string(&profile.goal)?)
                .fetch_one(&mut *tx)
                .await?;
        insert_skills(&mut tx, id, &profile.skills).await?;
        insert_version(&mut tx, id, history.current()).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Replaces the profile's name, goal and skills. When the goal changed, `version` is the
    /// path version that change created; it is appended in the same transaction.
    pub async fn save_profile(
        &self,
        id: ProfileId,
        profile: &Profile,
        version: Option<&PathVersion>,
    ) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE profiles SET name = ?, goal = ? WHERE id = ?")
            .bind(&profile.name)
            .bind(serde_json::to_string(&profile.goal)?)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM claimed_skills WHERE profile_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        insert_skills(&mut tx, id, &profile.skills).await?;
        if let Some(version) = version {
            insert_version(&mut tx, id, version).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Appends a path version. Versions are insert-only rows.
    pub async fn append_version(
        &self,
        id: ProfileId,
        version: &PathVersion,
    ) -> Result<(), DbError> {
        let mut tx = self.pool.begin().await?;
        insert_version(&mut tx, id, version).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Appends one answer to the profile's evidence log and returns its row id. Evidence
    /// rows are insert-only.
    pub async fn append_evidence(&self, id: ProfileId, answer: &Answer) -> Result<i64, DbError> {
        let row_id: i64 = sqlx::query_scalar(
            "INSERT INTO evidence (profile_id, version, step, outcome, choice, note, feedback, source) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(id)
        .bind(i64::from(answer.evidence.version))
        .bind(answer.evidence.step.as_str())
        .bind(outcome_text(answer.evidence.outcome))
        .bind(answer.choice.map(i64::from))
        .bind(answer.note.as_deref())
        .bind(answer.feedback.as_deref())
        .bind(answer.source.map(Source::as_str))
        .fetch_one(&self.pool)
        .await?;
        Ok(row_id)
    }

    /// Appends one grading attempt of an explanation. Review rows are insert-only.
    pub async fn append_review(&self, review: &StoredReview) -> Result<(), DbError> {
        let status = match review.status {
            ReviewStatus::Graded => "graded",
            ReviewStatus::Pending => "pending",
        };
        sqlx::query(
            "INSERT INTO reviews (evidence_id, status, verdict, feedback, source) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(review.evidence_id)
        .bind(status)
        .bind(review.verdict.as_deref())
        .bind(review.feedback.as_deref())
        .bind(review.source.map(Source::as_str))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The latest review of each of the profile's evidence rows, keyed by evidence id.
    pub async fn load_reviews(&self, id: ProfileId) -> Result<HashMap<i64, StoredReview>, DbError> {
        let rows = sqlx::query(
            "SELECT r.evidence_id, r.status, r.verdict, r.feedback, r.source FROM reviews r \
             JOIN evidence e ON e.id = r.evidence_id WHERE e.profile_id = ? ORDER BY r.id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let mut latest = HashMap::new();
        for row in rows {
            let evidence_id: i64 = row.try_get("evidence_id")?;
            let status = match row.try_get::<&str, _>("status")? {
                "graded" => ReviewStatus::Graded,
                "pending" => ReviewStatus::Pending,
                other => return Err(DbError::Corrupt(format!("review status {other}"))),
            };
            let source = row
                .try_get::<Option<&str>, _>("source")?
                .map(|s| Source::parse(s).ok_or_else(|| DbError::Corrupt(format!("source {s}"))))
                .transpose()?;
            latest.insert(
                evidence_id,
                StoredReview {
                    evidence_id,
                    status,
                    verdict: row.try_get("verdict")?,
                    feedback: row.try_get("feedback")?,
                    source,
                },
            );
        }
        Ok(latest)
    }

    /// The profile's evidence log, oldest first.
    pub async fn load_evidence(&self, id: ProfileId) -> Result<Vec<Answer>, DbError> {
        let rows = sqlx::query(
            "SELECT id, version, step, outcome, choice, note, feedback, source FROM evidence \
             WHERE profile_id = ? ORDER BY id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                let version: i64 = row.try_get("version")?;
                let version = u32::try_from(version)
                    .map_err(|_| DbError::Corrupt(format!("evidence version {version}")))?;
                let step: String = row.try_get("step")?;
                let step: StepKey = serde_json::from_value(serde_json::Value::String(step))?;
                let outcome = parse_outcome(row.try_get::<&str, _>("outcome")?)?;
                let choice = row
                    .try_get::<Option<i64>, _>("choice")?
                    .map(|c| u32::try_from(c).map_err(|_| DbError::Corrupt(format!("choice {c}"))))
                    .transpose()?;
                let source = row
                    .try_get::<Option<&str>, _>("source")?
                    .map(|s| {
                        Source::parse(s).ok_or_else(|| DbError::Corrupt(format!("source {s}")))
                    })
                    .transpose()?;
                Ok(Answer {
                    id: row.try_get("id")?,
                    evidence: Evidence {
                        version,
                        step,
                        outcome,
                    },
                    choice,
                    note: row.try_get("note")?,
                    feedback: row.try_get("feedback")?,
                    source,
                })
            })
            .collect()
    }
}

fn claimed_skill(row: &sqlx::sqlite::SqliteRow) -> Result<ClaimedSkill, DbError> {
    let skill: i64 = row.try_get("skill_id")?;
    let level: i64 = row.try_get("level")?;
    let years: i64 = row.try_get("years")?;
    let skill = u32::try_from(skill).map_err(|_| DbError::Corrupt(format!("skill id {skill}")))?;
    let level = u8::try_from(level)
        .ok()
        .and_then(|l| Level::new(l).ok())
        .ok_or_else(|| DbError::Corrupt(format!("skill level {level}")))?;
    let years = u8::try_from(years).map_err(|_| DbError::Corrupt(format!("years {years}")))?;
    Ok(ClaimedSkill {
        skill: SkillId(skill),
        level,
        years,
        note: row.try_get("note")?,
    })
}

async fn insert_skills(
    tx: &mut Transaction<'_, Sqlite>,
    id: ProfileId,
    skills: &[ClaimedSkill],
) -> Result<(), DbError> {
    for (position, claim) in skills.iter().enumerate() {
        let position = i64::try_from(position)
            .map_err(|_| DbError::Corrupt(format!("skill position {position}")))?;
        sqlx::query(
            "INSERT INTO claimed_skills (profile_id, position, skill_id, level, years, note) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(position)
        .bind(i64::from(claim.skill.0))
        .bind(i64::from(claim.level.get()))
        .bind(i64::from(claim.years))
        .bind(claim.note.as_deref())
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn insert_version(
    tx: &mut Transaction<'_, Sqlite>,
    id: ProfileId,
    version: &PathVersion,
) -> Result<(), DbError> {
    sqlx::query("INSERT INTO path_versions (profile_id, number, goal, gaps) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(i64::from(version.number))
        .bind(serde_json::to_string(&version.goal)?)
        .bind(serde_json::to_string(&version.gaps)?)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
