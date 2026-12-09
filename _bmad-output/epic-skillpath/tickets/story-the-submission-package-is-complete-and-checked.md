---
id: 6
type: story
title: "The submission package is complete and checked"
parent: epic-skillpath
covers: [REQ-42, REQ-43, REQ-44, REQ-45, REQ-46, REQ-47]
okrs: [OKR-1]
invariants: [INV-3, INV-8, INV-9]
context: [_bmad-output/decision-record-leptos-frontend/decision-record-leptos-frontend.md, docs/CHALLENGE.md, .worklog/README.md, README.md, _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md, Cargo.toml]
after: [5]
refined: true
hitl: true
risk: medium
---

# The submission package is complete and checked

## Description

The repository becomes a complete submission against the challenge checklist: a timestamped demo script, `AGENTS.md`, a final decision log, scrubbed session logs, crate metadata, and pre-submit checks that pass. A person rehearses the script, records the video of 3 minutes or less, adds its link to the README and submits before Wed 9 Dec 09:00 CET.

## Requirements

- **REQ-42 — Demo script:** The repository shall contain `docs/demo-script.md` with a timestamped storyboard of the five persona beats, totalling 3 minutes or less.
- **REQ-42 — Failure beat:** The demo script shall include a beat that restarts with `AGENT_FAULT=timeout` and shows the graph fallback on the same step.
- **REQ-42 — Bad-JSON beat:** The demo script shall include a beat with `AGENT_FAULT=badjson` showing the could-not-read graph fallback.
- **REQ-42 (OKR-1) — Dry run:** WHEN the person rehearses the demo script, the person shall record in the script how many of the five capabilities appeared on screen.
- **REQ-43 — Agent guide:** The repository shall contain `AGENTS.md` with the module layout, idioms, run and test commands and a link to `docs/CHALLENGE.md`.
- **REQ-44 — Log scrub:** IF submitted session logs contain local paths, emails or account IDs, THEN the submitter shall remove them before submission.
- **REQ-45 — Worklog About:** The decision log shall fill About your build with Rust, server-rendered web UI, the coding agent and model, Claude via HTTP and extensions built.
- **REQ-45 — Worklog entries:** The decision log shall hold D1-D6, each listing its commit hashes.
- **REQ-45 — Example removed:** The decision log shall not contain the template's example block.
- **REQ-45 — Length:** The decision log shall have fewer than 200 lines.
- **REQ-46 — Crate metadata:** `Cargo.toml` shall declare `description`, `license` and `rust-version`.
- **REQ-47 — Decision trace:** WHEN `git log --grep="Decision: Dn" --oneline` runs for each of D1-D6, git shall list at least one commit.
- **REQ-47 — Log growth:** WHEN `git log --oneline -- .worklog/README.md` runs, git shall list more than one commit.
- **INV-3 — No secrets:** IF a search of the repository, logs and database finds a key, token or `.env` value, THEN the submitter shall remove it before submission.
- **INV-8 — README checklist:** `README.md` shall hold the pre-submit checklist commands and link `AGENTS.md`, `docs/demo-script.md` and `docs/CHALLENGE.md`.
- **INV-8 — README markers:** `README.md` shall carry no *(planned)* marker for a shipped feature.
- **INV-8 — Video link:** `README.md` shall link the demo video.

## Invariants & Boundaries

- Binding invariants: `INV-3` (no secrets), `INV-8` (README current), `INV-9` (decision trail)
- Must not change: `docs/CHALLENGE.md` (kept verbatim); git history (no squash, rebase or force-push).
- Out: new product features; parked Shoulds are built only if time remains after the script is drafted.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| REQ-42 (OKR-1) | Rehearse `docs/demo-script.md` with a timer | 5 of 5 capabilities on screen in 3 minutes or less | Person, timed run |
| REQ-43 | Open `AGENTS.md` | Module layout, idioms, `cargo leptos serve`, the two install commands, `cargo test --features ssr` and both clippy commands (`ssr`; `hydrate` on wasm32), link to `docs/CHALLENGE.md` | Read |
| REQ-44, INV-3 | `grep -rE` over `.claude/` and session logs for home paths, emails, account IDs and `sk-ant` | No matches | CLI |
| REQ-45 | `wc -l .worklog/README.md`; search for "Delete this example" | Under 200 lines; no match | CLI |
| REQ-46 | `cargo metadata --no-deps` | description, license and rust_version set | CLI |
| INV-8 | `grep -n "(planned)" README.md`; open Links | No markers for shipped features; video, `AGENTS.md` and script linked | CLI / read |
| REQ-47 | The two pre-submit `git log` commands | Commits for each of D1-D6; worklog touched in several commits | CLI |

Verify: run the pre-submit commands from the README checklist: each D1-D6 grep lists commits, the worklog is under 200 lines with no example block, and the log grep finds no paths, emails, account IDs or keys.

## References

- parent — _bmad-output/epic-skillpath/epic-skillpath.md, sections Requirements and Done when
- rules — docs/CHALLENGE.md, section Submission checklist
- intent — _bmad-output/brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md, section 6
- template — .worklog/README.md, section Linking decisions to your git history

## Notes

- Person steps: rehearse and record the video, upload it, paste the link into the README, fill the submission form with the stack Rust, and submit before Wed 9 Dec 09:00 CET.
- Submit `.claude/` and the `_bmad` config as the agent files (intent section 6, item 7).
- Orchestrator 2026-12-09 04:10, user away until morning. The user explicitly delegated the overnight work: 'in the morning I need final product, readme updates, with video available for demo for 3 minutes and with the text to read during demo'. So the hitl parts this story CAN do unattended are in scope tonight: (1) docs/demo-script.md, a narration script of 3:00 or less with timestamps, covering all five capabilities (profile, gap add/remove, path, progress check with a path change and version diff, Tutor agent incl. failure behaviour via AGENT_FAULT); (2) record the demo video yourself: run the release build (cargo leptos build --release, or serve) on port 3100 with a fresh database, drive it with a Playwright script (Chromium is cached under ~/Library/Caches/ms-playwright; npx and ffmpeg are on PATH) at 1440x900 with recordVideo, pacing scenes to the script timestamps, then convert to MP4 with ffmpeg (H.264, yuv420p) at docs/demo/skillpath-demo.mp4, max 3:00. Keep the Playwright script in the repo (e.g. scripts/demo/record.mjs) so the video is reproducible; git-ignore the mp4 if over 20 MB, otherwise commit it. The video is screen-only; the narration is read by the user over it, so add on-screen scene captions where helpful. No key overnight: show offline mode plus AGENT_FAULT=timeout and badjson fallbacks; do NOT demo '/goal project "Rust web API with axum"' offline (non-graph text drops all Rust steps); pick a goal that maps to graph ids. (3) AGENTS.md, log scrub, worklog finalisation (add 0da693a to the D4 and D6 entries), README final pass (no stale planned markers, run/demo instructions, link to the video and script). Still human-only, leave as a checklist for the morning: uploading the video, submitting the form, and trying the live ANTHROPIC_API_KEY. Decide everything yourself; use bmad-party-mode for real disagreements. Disk: single default target dir, port 3100 only. Hard stop: finished and committed by about 07:30.
