-- Profiles, their claimed skills, and append-only path versions.
-- Goals and gaps are serde JSON text (Goal, Vec<Gap>).

CREATE TABLE IF NOT EXISTS profiles (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    goal TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS claimed_skills (
    profile_id INTEGER NOT NULL REFERENCES profiles(id),
    position   INTEGER NOT NULL,
    skill_id   INTEGER NOT NULL,
    level      INTEGER NOT NULL,
    years      INTEGER NOT NULL,
    note       TEXT NULL,
    PRIMARY KEY (profile_id, position)
);

-- Insert only: rows are never updated or deleted.
CREATE TABLE IF NOT EXISTS path_versions (
    profile_id INTEGER NOT NULL REFERENCES profiles(id),
    number     INTEGER NOT NULL,
    goal       TEXT NOT NULL,
    gaps       TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    PRIMARY KEY (profile_id, number)
);
