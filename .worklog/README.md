# Work log

Record the decisions that shaped your solution, and why you made them. Pick real choices you had to weigh, not every small step. Judges and reviewers read this alongside your code, demo and agent files.

Keep it short: a few lines per field is enough. Don't put your name or other personal details in this file.

## Linking decisions to your git history

Every decision must be traceable in your commits. Follow these three rules:

1. **Give each decision an ID**: `D1`, `D2`, `D3`, and so on, in the order you make them.
2. **Log it when you make it.** Add the entry to this file in the same commit as the first code that carries the decision out, or in an earlier commit. Don't write the log at the end.
3. **Tag every commit that carries the decision out** with a trailer on the last line of the commit message:

   ```
   Add retry wrapper for outbound HTTP calls

   Decision: D4
   ```

   A commit that carries out more than one decision gets one trailer line per decision.

Don't squash, rebase or force-push your history, because that removes the link between this log and your code.

Check your links before you submit:

```
git log --grep="Decision: D4" --oneline
git log --oneline -- .worklog/README.md
```

The first command should list the commits for that decision. The second should show this file growing over the five days, not appearing in one commit at the end.

## About your build

| | |
|---|---|
| Stack you built in | Rust |
| Interface (API, CLI, UI, other) | Web UI, rendered on the server |
| Coding agent(s) and model(s) | Claude Code with Claude Opus 5.5, driven by BMad |
| LLM used in the agent feature | Claude via the Messages API (planned) |
| Extensions built, if any | None yet |

## Decisions

Copy the block below once per decision.

### D1. Title of the decision

- **When:** day 1, 2, 3, 4 or 5
- **Area:** for example architecture, data, testing, tooling, interface, agent setup
- **Context:** what problem or question you faced
- **Options considered:** the alternatives you weighed, at least two
- **Choice:** what you went with
- **Why:** the reasons, including trade-offs you accepted
- **Agent's role:** what you asked your coding agent to do here, and where you steered, corrected or overruled it
- **Commits:** short hashes of the commits tagged `Decision: D1`, filled in as you go
- **Looking back:** would you decide the same way? What would you change with more time?

### D2. Graph-first deterministic planner, with the LLM as enrichment only

- **When:** day 1
- **Area:** architecture
- **Context:** the gaps and the path are what judges check first, and they must work with no API key and when the LLM fails.
- **Options considered:** let the LLM generate the gaps and the path from the profile; compute them deterministically from `skills.json` plus a hand-written transfer table, and use the LLM only to annotate and grade.
- **Choice:** a pure Rust planner core (`graph`, `transfer`, `profile`, `gap`, `path`, `progress`) with no web, database or LLM code. Gaps and steps come only from the graph and a static TypeScript-to-Rust table of 16 concepts written as Rust code.
- **Why:** deterministic output is testable, works offline and can't hallucinate a skill. The table can't fail at runtime because it is compiled in. Trade-off: the table is hand-written, so coverage is limited to what we wrote.
- **Agent's role:** the agent wrote the core and its unit tests from the approved story plan, which fixed the boundaries (no web, DB or LLM in this layer) and the "known at level 3" threshold.
- **Commits:** `547497b`
- **Looking back:** *(to fill in at the end)*

### D3. Graft a Rust node onto the skill graph at load time

- **When:** day 1
- **Area:** data
- **Context:** `skills.json` has no Rust node, but the goal is Stack: Rust, and the brief forbids editing the provided file.
- **Options considered:** edit `skills.json`; keep a second JSON overlay file; graft the node in memory when the graph loads.
- **Choice:** graft `Rust` in memory with id 5000 (outside the file's range, max 1628) as a root with no parent. It gets informational `related` links to C++ (90) and Golang (52), not prerequisite edges. The Rust concepts live in the transfer table, not as graph ancestors, so for Stack: Rust the gaps are the Rust node plus every transfer concept. A test hashes the file before and after loading.
- **Why:** the provided data stays byte-identical, and the graft is one documented place in `graph.rs`. A parent edge to C++ or Golang would have made those languages gaps for every Rust learner, which is wrong for a TypeScript developer.
- **Agent's role:** the open question from planning (which edges connect Rust) was settled in the story plan as root plus related links; the agent implemented it and the file-hash test.
- **Commits:** `547497b`
- **Looking back:** *(to fill in at the end)*

### D5. SQLite through sqlx, with runtime queries and append-only version rows

- **When:** day 1
- **Area:** data
- **Context:** profiles, goals and path versions must survive a restart, and a fresh clone must build and run with no database setup.
- **Options considered:** JSON files on disk; SQLite through sqlx with compile-time checked `query!` macros (needs `DATABASE_URL` or committed offline data); SQLite through sqlx with runtime `query`/`query_as`; Postgres.
- **Choice:** one SQLite file, `skillpath.db`, opened with `mode=rwc`. Migrations are embedded with `sqlx::migrate!()`; queries are runtime-checked. A path version is stored as `(profile_id, number, goal, gaps)` with goal and gaps as serde JSON, and rebuilt with `PathVersion::build`. Version rows are insert-only. An empty database is seeded with "Sam (demo)" and path v1. Gap edits and goal changes append a version; skill edits and a save with an unchanged goal do not.
- **Why:** zero setup and a clone builds with no `DATABASE_URL`. Storing only the inputs to the deterministic builder keeps rows small and the history honest. Trade-off: SQL typos surface in tests rather than at compile time, so every query is covered by `tests/web.rs`.
- **Agent's role:** the agent wrote the schema, `Db` and the restart test from the plan, which fixed runtime queries and the append-only rule, and settled story 1's deferred question (an unchanged goal appends nothing).
- **Commits:** *(this story's commit, filled in after it lands)*
- **Looking back:** *(to fill in at the end)*

### D6. Versioned path with a rebase diff and progress derived from evidence

- **When:** day 1
- **Area:** data
- **Context:** goal changes and gap edits must not lose progress, and a Tutor proposal must be previewable before it changes anything.
- **Options considered:** mutate one path in place and copy step states across; keep append-only path versions and derive step states from an evidence log on every read.
- **Choice:** `PathHistory` is an append-only list of `PathVersion`s. `apply(edit)` returns a new version, and `dry_run(edit)` returns a kept/dropped/inserted diff without creating one. Evidence is keyed by a stable `StepKey` plus the version it was recorded in; states for version n count evidence from versions up to n.
- **Why:** carry-over needs no copying, earlier versions never change, and the same `PathEdit` serves forms and Tutor proposals. Trade-off: states are recomputed on every render, which is cheap at this size.
- **Agent's role:** the agent implemented versions, diff and derived states from the plan. Which steps to skip was a product call made during the build: a false friend is not "known" even when its TypeScript anchor is, so only `Transfers` concepts with a known anchor are skipped.
- **Commits:** `547497b`
- **Looking back:** *(to fill in at the end)*

---

### Example

*Delete this example before you submit.*

### D1. Use one shared formatter config instead of editor defaults

- **When:** day 1
- **Area:** tooling
- **Context:** files written by the agent and by me were formatted differently, which made diffs noisy.
- **Options considered:** rely on editor defaults; add a formatter with a config file in the repo.
- **Choice:** a formatter with a config file, run before every commit.
- **Why:** clean diffs make the agent's changes easier to review. Trade-off: one extra setup step.
- **Agent's role:** I asked the agent to add the config and reformat the repo, then checked that only whitespace changed.
- **Commits:** `a1b2c3d`, `e4f5a6b`
- **Looking back:** same choice. I'd set it up before the first commit next time.

## Anything else

Optional: known limitations, shortcuts you took because of the five-day window, or what you'd build next.
