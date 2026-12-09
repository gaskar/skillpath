---
title: 'Cut the demo video to 90 seconds or less'
type: chore
ticket: ''
created: '2026-12-09'
status: built
baseline_revision: '3d9a69bf1094afcc9b3273ca6a992261773e72c0'
route: oneshot
route_source: auto
risk: low
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
followup_review_recommended: false
context: [docs/CHALLENGE.md]
warnings: []
deferred: []
---

<intent-contract>

## Intent

**Problem:** The demo video is 2:58; the user wants it 1:30 at most (hard limit 90.0 s by ffprobe).

**Approach:** Re-pace `scripts/demo/record.mjs` (retime `at()` marks, shorter sleeps, drop the second-profile and home-screen-scroll beats), keep all five capabilities plus the timeout fallback with the Agent offline chip and a short badjson beat, rewrite `docs/demo-script.md` (timestamps, ~210 words narration, checklist), update length mentions (README, record.sh comments), re-record on port 3100, commit. No `src/` change, `docs/CHALLENGE.md` untouched, no axum Project goal.

</intent-contract>

## Implementation Notes

Oneshot: tooling pacing and docs only. Mid-run the orchestrator amended the intent (user feedback), and these amendments override the intent contract where they differ:
1. The video must show the REAL agent before the failure fallback: a live Claude chat turn with tool rows and a `source: agent` answer, a request that yields a Proposal card which is accepted, then AGENT_FAULT=timeout with the Agent offline chip. The badjson run is dropped.
2. record.sh: the main run has no AGENT_FAULT and passes ANTHROPIC_API_KEY or AGENT_BACKEND=claude-cli through; without either it refuses (exit 1) unless --offline. Never echo, log or write the key. Fault run unsets both.
3. No key here: do not produce the final video; verify mechanics with --offline only, keep the committed mp4, commit scripts + narration, report the one command for the user.
4. Live turns take 5-20 s: wait for the reply to finish and speed up the wait in post so the total stays <= 90 s.
5. Add a ~4 s scope-guard beat ('What is the weather now?' declined) if it fits.
6. Another agent owns src/, Cargo.* and its own README section; stage only scripts/demo/*, docs/demo-script.md, README video lines and this plan.

Decisions: timeline 88 s (main 0-74, timeout 74-88). liveWait(slot) waits for the reply (in-flight reply gone and thread grown by two items), pads a fast reply and records slow ones; record.mjs writes an ffmpeg filter (filter.txt) that speeds each wait to its slot; record.sh encodes with it and refuses to write a video over 90 s. --offline writes target/demo/skillpath-demo-offline.mp4. If the agent makes no proposal, the script falls back to `/add-gap concept:macros` with a warning. Surprise: a client-side click on a path-map step link or check link changes the URL but not the step card (src bug, not fixed here: src is out of scope), so the script points at the link and then loads its address.

## Plan Change Log

## Review Triage Log

### 2026-12-09 — Review pass
- verdicts: 8 findings — high 2, medium 3, low 2, false 1, maybe-false 0
- findings:
  - `[high]` `[patch]` Live step-note calls in page loads are unbudgeted and realEnd was theoretical, so late scenes would be cut off — go() now runs through liveWait(1 s, no pad) once the clock runs, and realEnd is the real recording position, so lateness lengthens the video and record.sh refuses > 90 s.
  - `[medium]` `[patch]` askTutor 60 s deadline below the CLI 75 s turn budget — deadline 120 s and a timeout now throws instead of continuing.
  - `[high]` `[patch]` record.sh guard accepted any AGENT_BACKEND or a blank key and could record offline over docs/demo — requires AGENT_BACKEND=claude-cli or a non-blank key, and after start requires the server log line "skillpath: agent on".
  - `[medium]` `[patch]` README and demo script describe a video not yet recorded — both now say the committed file is the earlier 2:58 offline cut until re-recorded.
  - `[low]` `[patch]` Plan Verification commands stale — updated to --offline and the refusal checks.
  - `[medium]` `[patch]` Scope-guard beat can run late with live note calls — covered by the go() compression above; offline rehearsal on time.
  - `[false]` `[reject]` Timeout scene claims the same step — neither the caption nor the narration says same step; the storyboard names /path?step=5 (Union types versus enums in v1, verified by frame).
  - `[low]` `[patch]` Proposal fallback did not wait for its card — it now goes through askTutor; a different agent-proposed edit still yields a correct "path v5" caption, so no further check.

## Verification

**Commands:**
- `SKIP_BUILD=1 scripts/demo/record.sh --offline` -- expected: no "late by" warnings, writes target/demo/skillpath-demo-offline.mp4 of <= 90.0 s, h264 1440x900 yuv420p
- `scripts/demo/record.sh` with no key and no AGENT_BACKEND (also AGENT_BACKEND=api, a blank key) -- expected: refusal message, exit 1
- `ffmpeg -ss N -i target/demo/skillpath-demo-offline.mp4 -frames:v 1` at each scene midpoint -- expected: screen matches docs/demo-script.md

## Auto Run Result

Status: built

- Summary: demo pipeline re-cut to 88 s (main 0-74 with the live agent, timeout 74-88), live agent required for the real recording, scope-guard beat added, narration rewritten (200 words). Final video NOT recorded here (no key); the committed mp4 is unchanged.
- Files: scripts/demo/record.mjs (new timeline, liveWait + ffmpeg speed-up filter, scope guard, proposal + Accept, full-load step navigation), scripts/demo/record.sh (live-agent guard, --offline to target/demo, two runs, 90 s refusal), docs/demo-script.md (1:28 storyboard, narration, checklist), README.md (Demo section).
- Review: 7 patched (high 2, medium 3, low 2), 1 rejected as false, none deferred.
- Follow-up review recommended: false (the two high patches were verified by an offline rehearsal at 87.8 s; the live timing is only verifiable with a key, see residual risks).
- Verification: `SKIP_BUILD=1 scripts/demo/record.sh --offline` -> 87.83 s, h264 1440x900 yuv420p; frames at 3-86 s match the storyboard; refusal checked with no key, AGENT_BACKEND=api and a blank key (exit 1); the speed-up filter checked on a synthetic clip (5 + 10/2.5 + 3 = 12 s).
- Residual risks: live recording untested (latency, whether Claude proposes the Macros edit; the script falls back to /add-gap with a warning). A client-side click on a path-map link changes the URL but not the step card (src bug, not fixed here).
