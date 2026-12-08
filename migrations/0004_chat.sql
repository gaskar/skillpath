-- Story 5: one Tutor thread per profile, the path proposals shown in it, and the decisions
-- taken on them. Insert only: rows are never updated or deleted. A proposal's status is its
-- latest decision row (`pending` when it has none).

-- One row per thread item: a user message, an answer, tool rows, a quiz, a proposal card,
-- a version event, ... `body` is the item as serde JSON, tagged by `kind`.
CREATE TABLE IF NOT EXISTS chat_items (
    id         INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id),
    kind       TEXT NOT NULL,
    body       TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS chat_items_by_profile ON chat_items (profile_id, id);

-- A proposed path edit (serde JSON `PathEdit`), dry-run against `base_version` before it was
-- shown. `item_id` is the thread item that shows its card.
CREATE TABLE IF NOT EXISTS proposals (
    id           INTEGER PRIMARY KEY,
    profile_id   INTEGER NOT NULL REFERENCES profiles(id),
    item_id      INTEGER NOT NULL REFERENCES chat_items(id),
    edit         TEXT NOT NULL,
    base_version INTEGER NOT NULL,
    note         TEXT NOT NULL,
    source       TEXT NOT NULL,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS proposals_by_profile ON proposals (profile_id, id);

-- `accepted` (with the path version it created), `rejected` or `rechecked`.
CREATE TABLE IF NOT EXISTS proposal_decisions (
    id          INTEGER PRIMARY KEY,
    proposal_id INTEGER NOT NULL REFERENCES proposals(id),
    decision    TEXT NOT NULL,
    version     INTEGER NULL,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS proposal_decisions_by_proposal ON proposal_decisions (proposal_id, id);
