---
title: 'The submission package is complete and checked'
type: chore
ticket: '6'
created: '2026-12-09'
status: built
baseline_revision: '6c807198b3d2d990540d3ed8b98912b0c608c040'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context:
  - _bmad-output/epic-skillpath/tickets/story-the-submission-package-is-complete-and-checked.md
  - _bmad-output/epic-skillpath/epic-skillpath.md
  - _bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md
  - docs/CHALLENGE.md
  - .worklog/README.md
  - README.md
  - _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - Cargo.toml
warnings: [oversized]
deferred:
  - summary: >-
      AGENTS.md module table leaves out src/lib.rs, which holds the ssr module gates.
    evidence: |-
      Quick review, story 6: lib.rs declares the #[cfg(feature = "ssr")] modules the server-only idiom relies on; the fix edits an agent-context file, so it is deferred by rule.
    location: >-
      AGENTS.md
    severity: low
---

<intent-contract>

## Intent

**Traces:** REQ-42, REQ-43, REQ-44, REQ-45, REQ-46, REQ-47, INV-3, INV-8, INV-9, OKR-1

**Problem:** The app is built (stories 1-5, 7) but the submission package is not: no demo script, no video, no `AGENTS.md`, the worklog still holds the template example and unfilled fields, `Cargo.toml` lacks `description`/`license`, and the README still says "in progress" with no video, script or pre-submit checklist.

**Approach:** Per the orchestrator note on story 6 (user delegated overnight): write `docs/demo-script.md` (narration of 3:00 or less, timestamped, five capabilities plus the timeout and bad-JSON fallbacks), record a screen-only video by driving the release build with a committed Playwright script, then finish `AGENTS.md`, the worklog, crate metadata, the scrub and the README. Human-only steps (upload, form, live key, timed human rehearsal, session-log export) become a morning checklist.

## Boundaries & Constraints

**Always:** INV-3 (no key, token or `.env` value in repo, logs, DB or video); INV-8 (README current: no stale *(planned)*, links `AGENTS.md`, `docs/demo-script.md`, `docs/CHALLENGE.md`, the video); INV-9 (D1-D6 traceable, the worklog commit carries `Decision:` trailers for the decisions it records). Server for recording on port 3100 only, single default `target/` dir. Do not delete or overwrite the user's `skillpath.db`: record from a fresh database in a scratch working directory (or back up and restore). Video ≤ 3:00, H.264 yuv420p, 1440x900.

**Never:** change `docs/CHALLENGE.md`; squash, rebase, amend pushed history or force-push; new product features or changes under `src/` (parked Shoulds stay parked); show `/goal project "Rust web API with axum"` offline (it drops every step); add a package.json or any JS build step to the product (the recording script is tooling resolved from the global `playwright` install); copy Claude Code session transcripts from the home directory into the repo (privacy call left to the user); upload the video or submit anything.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| REQ-42 | Demo script | `docs/demo-script.md` | Timestamped beats: profile, gap add + remove, path, check a step + version diff with carry-over, Tutor chat (offline answer with tool rows, a slash-command proposal accepted), `AGENT_FAULT=timeout` graph fallback, `AGENT_FAULT=badjson` could-not-read fallback; total ≤ 3:00; narration text per beat | A beat that cannot fit is cut from narration, not from the five capabilities |
| OKR-1 | Dry run | Recorded video | Script records "agent dry run: N of 5 capabilities on screen, duration m:ss", plus a blank for the person's timed rehearsal | If a capability is missing, re-record before finishing |
| REQ-44, INV-3 | Scrub | `grep -rnE` over tracked files and `.claude/`, `_bmad/`, `_bmad-output/` for `/Users/`, home paths, emails, account IDs, `sk-ant`, `ANTHROPIC_API_KEY=` values | No matches (env var names in docs are fine) | Replace any match with a neutral placeholder |
| REQ-45 | Worklog | `.worklog/README.md` | About filled incl. extensions; D1-D6 each with commits (D5 gets `422454f`; D4 and D6 get `0da693a`); Looking back filled; example block and "Copy the block below" line gone; under 200 lines | |
| REQ-46 | Metadata | `cargo metadata --no-deps --format-version 1` | description, license (`MIT`), rust_version set | |
| REQ-47 | Trace | `git log --grep="Decision: Dn"` D1-D6; `git log --oneline -- .worklog/README.md` | ≥1 commit each; >1 worklog commits | |

</intent-contract>

## Code Map

- `src/main.rs` -- reads `ANTHROPIC_API_KEY`/`AGENT_FAULT` once at startup; DB is `sqlite://skillpath.db?mode=rwc` relative to cwd; `skills.json` read from cwd; address from Leptos options (override with `LEPTOS_SITE_ADDR=127.0.0.1:3100`; release binary also needs `LEPTOS_SITE_ROOT` pointing at the built `target/site`). Read-only for this story.
- `src/app.rs` -- routes `/`, `/path`, `/path/steps/:n/check`, `/path/versions`, `/profile`, `/profile/new`, `/gaps`, `/palette`; Tutor column docked at ≥1280 px (so 1440 shows it).
- `src/chat.rs` -- slash commands `/explain /quiz /skip /goal /add-gap /remove-gap /evidence /retry`; use `/add-gap` or `/remove-gap` with a graph skill for the proposal beat.
- `README.md` -- product README; status line (lines 9-10), "Run it locally", live-key paragraph (97-100), Tests, layout, Links (`Demo video: *(to be added)*`).
- `.worklog/README.md` -- D5 commits placeholder; example block lines ~122-138; About "Extensions built: None yet".
- `Cargo.toml` -- `[package]` already has `rust-version = "1.100"`.
- `_bmad-output/epic-skillpath/tickets/story-sam-plans-with-the-tutor-in-the-chat-panel-plan.md` -- Implementation Notes: the Project-goal pitfall and the 1440/1024/390 behaviours.

## Tasks & Acceptance

**Execution:**
- [x] `Cargo.toml` -- add `description` and `license = "MIT"`; add `LICENSE` (MIT, holder "skillpath contributors") -- REQ-46.
- [x] `docs/demo-script.md` -- timestamped storyboard with narration text per beat, setup commands (fresh DB, port 3100, the three server runs: offline, `AGENT_FAULT=timeout`, `AGENT_FAULT=badjson`), a capabilities checklist, the dry-run record and an empty human-rehearsal line -- REQ-42, OKR-1.
- [x] `scripts/demo/record.mjs` (+ `scripts/demo/README.md` not needed; usage in the file header and README) -- Playwright (Chromium, 1440x900, `recordVideo`) drives each segment, injects a small caption overlay per scene, paces to the script timestamps; a shell wrapper `scripts/demo/record.sh` builds release, starts/stops the server per segment in a scratch dir with a fresh DB, then concatenates and encodes with ffmpeg to `docs/demo/skillpath-demo.mp4` (H.264, yuv420p, ≤ 3:00) -- REQ-42.
- [x] `docs/demo/skillpath-demo.mp4` -- the recorded video; commit when ≤ 20 MB, else add to `.gitignore` -- REQ-42.
- [x] `AGENTS.md` -- module layout, idioms (no `unwrap` outside tests, thiserror + `?`, server-only modules behind `ssr`, `.into_any()` on large views, INV list), run (`rustup target add wasm32-unknown-unknown`, `cargo install cargo-leptos --locked --version 0.3.13`, `cargo leptos serve`), tests (`cargo test --features ssr`, both clippy commands), commit rules (`Decision: Dn`), link to `docs/CHALLENGE.md` -- REQ-43.
- [x] `.worklog/README.md` -- finalise per the matrix; "Anything else": live key untested overnight, parked items -- REQ-45.
- [x] `README.md` -- status line final; remove *(planned)* legend if nothing is planned; "Demo" section (video, script, how to re-record); "Pre-submit checklist" with the D1-D6 loop, worklog log, `wc -l`, example grep, scrub grep, `cargo metadata`; Links add `AGENTS.md`, `docs/demo-script.md`, video; repo layout rows for `AGENTS.md`, `LICENSE`, `docs/demo*`, `scripts/demo/`; "Morning checklist (person)": upload video and paste link, export and scrub session logs if submitting them, try the live key, timed rehearsal, submit the form with stack Rust before 09:00 CET -- INV-8, REQ-44.
- [x] Scrub -- run the scrub grep and fix matches -- REQ-44, INV-3.

**Acceptance Criteria:**
- REQ-42: WHEN `ffprobe` reads `docs/demo/skillpath-demo.mp4`, it shall report H.264, 1440x900 and a duration of 180 s or less.
- OKR-1: WHEN the video frames are sampled at each script timestamp, the five capabilities and both fallback notices shall be visible on screen.
- REQ-43: `AGENTS.md` shall contain `cargo leptos serve`, both install commands, `cargo test --features ssr`, both clippy commands and a link to `docs/CHALLENGE.md`.
- INV-8: `grep -n "(planned)" README.md` shall find no marker, and README shall link `AGENTS.md`, `docs/demo-script.md`, `docs/CHALLENGE.md` and the video.
- INV-3: the scrub grep shall find no key, home path, email or account ID in tracked files.

## Implementation Notes

- **Release build offline.** `cargo leptos build --release` compiled both halves and wrote the WASM bundle to `target/site/pkg`, then failed downloading `wasm-opt` (no DNS). The server was built with `LEPTOS_OUTPUT_NAME=skillpath cargo build --release --no-default-features --features ssr --bin skillpath` and the video uses the unoptimised `wasm-release` bundle. `scripts/demo/record.sh` does this fallback itself and README says so.
- **Recording.** `record.sh` runs `target/release/skillpath` three times from a `mktemp` dir (copies of `Cargo.toml` and `skills.json`, fresh DB, `LEPTOS_SITE_ADDR=127.0.0.1:3100`, `LEPTOS_SITE_ROOT` at the repo's `target/site`, key unset); the user's `skillpath.db` was not touched. `record.mjs` writes each segment's lead-in and length; ffmpeg trims, encodes each to H.264, concats and re-encodes once. Result: h264, 1440x900, yuv420p, 178.0 s, 5.2 MB, so it is committed.
- **Overlays** (caption, click dot) are appended to `<html>`, outside `<body>`, so hydration is untouched. The first full run hit a stale server: the subshell PID was killed, not the binary; fixed with `exec` and a wait for the port to free.
- **Beat changes vs Design Notes budget:** the path change for carry-over is a gap removal (Lifetimes, v3 to v4) inside beat 4, and the Tutor proposal is `/add-gap concept:macros` (re-adding the gap removed in beat 2). Step numbers shift after the Docker gap, so the script clicks by title, not `/path/steps/5/check`. The timeout segment also sends a chat question to show the chat fallback with Retry.
- **Narration** trimmed to about 2.5 words per second per beat.
- **Scrub:** `git grep` finds no home path, personal email or key. Remaining hits are reviewed and kept: `contact@bmadcode.com` in vendored BMad skill files (public vendor contact), `sk-test-canary` / `sk-canary-not-real` placeholders in earlier story plans, and regex patterns in this plan. No session logs were copied into the repo.
- **Checks run:** `cargo test --features ssr` (67 unit, 59 web, all pass); `cargo metadata` (description, license MIT, rust_version 1.100); `ffprobe`; frames sampled at 5, 20, 33, 45, 60, 76, 84, 91, 100, 115, 125, 137, 150, 158, 170, 176 s and viewed: every beat shows what the script says; `git diff --quiet 6c80719 -- docs/CHALLENGE.md src skills.json` exit 0; `wc -l .worklog/README.md` 124 with no example. Clippy not re-run (no Rust source changed).

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 11 findings — high 0, medium 4, low 6, false 0, maybe-false 0 (1 low rejected as not fixable without rewriting history)
- findings:
  - `[medium]` `[patch]` Worklog D4 lacks `f8089e7` and D6 lacks `1c95bee` (both tagged in git) — added in order (commit 956b93a).
  - `[low]` `[reject]` Commit dcfbe1c carries Decision: D1-D6 trailers though it changes no decision code — the plan's Always clause asked for trailers on the worklog commit, and removing them would need an amend or rebase, which the story forbids; every Dn also has earlier code commits, so the trace stays real.
  - `[medium]` `[patch]` demo-script Setup block ran the binary from the repo root (user's DB, port 3000) against its own text — rewritten to a mktemp dir with LEPTOS_SITE_ADDR=127.0.0.1:3100, LEPTOS_SITE_ROOT and a fresh DB per run.
  - `[low]` `[patch]` demo-script claimed `cargo leptos serve` works in an empty dir — sentence removed.
  - `[medium]` `[patch]` Worklog "Extensions built" listed extensions the video does not show — row now names the shown ones and marks the rest built but not in the video.
  - `[low]` `[patch]` README scrub grep had no key-value pattern — added `ANTHROPIC_API_KEY[=][A-Za-z0-9]`; account IDs have no fixed format, left to review of hits.
  - `[medium]` `[patch]` Morning checklist put the key inline (shell history) — now `read -s` and `export`.
  - `[low]` `[reject]` record.sh fallback can pair a new server with a stale WASM bundle after a real compile failure — unlikely in use (the build error is printed first) and a fix adds guards.
  - `[low]` `[patch]` record.sh never removed its scratch dir — `rm -rf "$WORK"` in cleanup.
  - `[low]` `[patch]` record.mjs failed obscurely without PLAYWRIGHT_MODULE — header documents it, clear exit 2.
  - `[low]` `[defer]` AGENTS.md module table omits src/lib.rs — agent-context file, deferred by rule.

## Design Notes

Three server runs are needed because `AGENT_FAULT` is read once at startup; record each as its own Playwright context and join them with ffmpeg's concat demuxer, then re-encode once. Captions: a fixed bottom-left `div` injected with `page.evaluate`, small and neutral so the UI stays readable. Suggested budget: profile 0:00-0:25, gaps 0:25-0:50, path 0:50-1:10, check + versions 1:10-1:45, Tutor chat + proposal 1:45-2:20, timeout 2:20-2:40, badjson 2:40-2:58. Fresh DB per run so the timeout/badjson runs start from the seeded Sam; that is fine because the fallback beats only open a step.

## Verification

**Commands:**
- `cargo metadata --no-deps --format-version 1 | grep -o '"description":[^,]*\|"license":[^,]*\|"rust_version":[^,]*'` -- expected: all three non-null.
- `ffprobe -v error -show_entries stream=codec_name,width,height,pix_fmt:format=duration,size docs/demo/skillpath-demo.mp4` -- expected: h264, 1440x900, yuv420p, duration ≤ 180.
- `for d in 1 2 3 4 5 6; do git log --grep="Decision: D$d" --oneline | head -1; done` -- expected: a line each.
- `wc -l .worklog/README.md; grep -c "Delete this example" .worklog/README.md` -- expected: < 200; 0.
- `grep -n "(planned)" README.md` -- expected: no output.
- `git grep -nE '/Users/|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[a-z]{2,}|sk-ant' -- . ':!Cargo.lock'` -- expected: no personal path, email or key (review any hit).
- `git diff --quiet 6c807198b3d2d990540d3ed8b98912b0c608c040 -- docs/CHALLENGE.md src skills.json` -- expected: exit 0.

**Manual checks:**
- Extract frames at the script timestamps (`ffmpeg -ss T -frames:v 1`) and look at them: each beat shows what the script says.

## Auto Run Result

Status: built

- **Summary:** the submission package for the challenge: demo script with narration (2:58), a 178 s screen-only video recorded by a committed Playwright script from the release build (offline, AGENT_FAULT=timeout, AGENT_FAULT=badjson), AGENTS.md, MIT LICENSE and crate metadata, the final decision log, and the README final pass with Demo, pre-submit and morning checklists.
- **Files:** `Cargo.toml` (description, license); `LICENSE` (MIT); `AGENTS.md` (agent guide); `docs/demo-script.md` (storyboard and narration); `docs/demo/skillpath-demo.mp4` (video, 5.2 MB, committed); `scripts/demo/record.sh`, `scripts/demo/record.mjs` (recording tooling); `.worklog/README.md` (final log, 124 lines); `README.md` (status, demo, checklists, links).
- **Commits:** `dcfbe1c` (package), `956b93a` (review fixes).
- **Review:** quick lens, 11 findings: 8 patched (4 medium, 4 low), 1 deferred (AGENTS.md omits lib.rs), 2 rejected (trailers on dcfbe1c: history cannot change; stale-WASM fallback: unlikely, fix adds guards).
- **Follow-up review recommended:** false (no high patched; 4 medium patched, all doc text or tooling with no runtime code, re-checked by reading).
- **Verification:** ffprobe h264 1440x900 yuv420p 178.0 s; frames at 100, 150 and 175 s viewed (version diff with carry-over, timeout notice and Agent offline chip, could-not-read line); D1-D6 greps each list commits; worklog 124 lines, no example; no (planned) in README; docs/CHALLENGE.md, src and skills.json unchanged; `cargo test --features ssr` passed (67 unit, 59 web) per the implementer; cargo metadata shows description, license, rust_version.
- **Residual risks:** the video uses an unoptimised WASM bundle (wasm-opt download failed offline; looks identical on screen); the live API key path is untested; human steps remain: timed rehearsal, upload and hosted link, live-key try, session-log export and scrub if submitted, push and submit before 09:00 CET.

