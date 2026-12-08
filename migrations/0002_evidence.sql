-- The evidence log: one row per submitted step check (decision D6).
-- Step states are derived from these rows on every read, never stored.
-- Insert only: rows are never updated or deleted.
CREATE TABLE IF NOT EXISTS evidence (
    id         INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id),
    version    INTEGER NOT NULL,
    step       TEXT NOT NULL,
    outcome    TEXT NOT NULL,
    choice     INTEGER NULL,
    note       TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS evidence_by_profile ON evidence (profile_id, id);
