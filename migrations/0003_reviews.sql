-- Story 4: the grade feedback and its source on each evidence row, and agent reviews of
-- free-text explanations. Rows from before this migration have NULL feedback and source.
ALTER TABLE evidence ADD COLUMN feedback TEXT NULL;
ALTER TABLE evidence ADD COLUMN source TEXT NULL;

-- One row per grading attempt of an explanation. The latest row per evidence id wins; a
-- retry inserts a new row. Insert only: rows are never updated or deleted.
CREATE TABLE IF NOT EXISTS reviews (
    id          INTEGER PRIMARY KEY,
    evidence_id INTEGER NOT NULL REFERENCES evidence(id),
    status      TEXT NOT NULL,
    verdict     TEXT NULL,
    feedback    TEXT NULL,
    source      TEXT NULL,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS reviews_by_evidence ON reviews (evidence_id, id);
