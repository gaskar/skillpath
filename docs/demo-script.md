# skillpath demo script

A storyboard of 2:58 for the demo video, with the narration to read over it. The video is
screen only: [docs/demo/skillpath-demo.mp4](demo/skillpath-demo.mp4). It is recorded by
`scripts/demo/record.sh`, which drives the release build with Playwright at 1440 x 900 and
paces every scene to the timestamps below. Each scene has a small caption at the bottom left,
so the video also reads without narration.

Persona: **Sam**, a TypeScript developer given Rust overnight. "I don't need to be told what a
variable is. Which of my instincts will betray me?"

## Setup

No API key is used. The recording runs three servers one after another, because `AGENT_FAULT`
is read once at startup. Each runs from a scratch directory with a fresh `skillpath.db`, so it
starts from the seeded Sam profile, on port 3100:

```sh
cargo leptos build --release            # once, from the repo root
REPO="$PWD"; WORK="$(mktemp -d)"; cp Cargo.toml skills.json "$WORK"; cd "$WORK"
export LEPTOS_OUTPUT_NAME=skillpath LEPTOS_SITE_ROOT="$REPO/target/site" \
  LEPTOS_SITE_PKG_DIR=pkg LEPTOS_SITE_ADDR=127.0.0.1:3100 LEPTOS_ENV=PROD
# 1. offline (0:00-2:20): no key, no fault
rm -f skillpath.db*; "$REPO/target/release/skillpath"
# 2. timeout fallback (2:20-2:40)
rm -f skillpath.db*; AGENT_FAULT=timeout "$REPO/target/release/skillpath"
# 3. bad-JSON fallback (2:40-2:58)
rm -f skillpath.db*; AGENT_FAULT=badjson "$REPO/target/release/skillpath"
```

Stop each server (Ctrl+C) before starting the next. `scripts/demo/record.sh` does all of this
with the same environment variables, records each run, and joins them into one MP4. Running
from the scratch directory keeps the repo's own `skillpath.db` untouched.

The demo deliberately uses a Stack goal and slash commands with graph ids. A free-text Project
goal such as "Rust web API with axum" needs the live agent to map it onto graph skills; offline
it has no graph node and drops every step, so it is not shown.

## Storyboard and narration

| Time | Screen | Narration |
|---|---|---|
| 0:00-0:14 | `/profile`: Sam (demo), goal Stack: Rust, skills TypeScript 4, JavaScript 4, React 3, Node 3; scroll to the skills table | "This is skillpath, built in Rust. Sam is a TypeScript developer who has to learn Rust. The profile stores each skill with a level from 1 to 5, years and a note, plus the goal: Stack: Rust." |
| 0:14-0:25 | Click **New profile**: the empty profile form | "Profiles are stored in SQLite. I can create a second one and switch in the sidebar; a goal can also be a role or a project." |
| 0:25-0:37 | `/gaps`: head start "5 of 16", the 17 gaps; **Remove** Macros, "Path v2 created" | "Gap analysis starts from the skill graph, with Rust grafted on. First my head start: five concepts I already know. Then the gaps. I remove Macros: that's a new path version." |
| 0:37-0:50 | Pick **Docker** in "Gap to add", **Add gap**: Docker appears in the table, path v3 | "And I can add any skill from the graph, say Docker. That's path version three." |
| 0:50-1:10 | `/path`: the map with False friend, New, Transfers and Skill colours, skipped steps "You know this from JavaScript"; open "Union types versus enums" | "The learning path orders the gaps so prerequisites come first. Steps I already know are skipped, with the reason. Each step shows what I know in TypeScript, what differs in Rust, its kind (this one is a false friend), the graph nodes it closes, and a check question." |
| 1:10-1:20 | **Answer the check question**: pick "Compile error: non-exhaustive patterns", **Check answer**: Correct, "Step 6 is done." | "Progress check. I answer the check; it's graded from the transfer table, and the answer goes into an evidence log." |
| 1:20-1:27 | `/`: Next step, progress 1 of 17, path v3 | "Progress is derived from that log, so the home screen shows what's done and what's next." |
| 1:27-1:34 | `/gaps`: **Remove** Lifetimes, path v4 | "Now the path changes: I drop Lifetimes." |
| 1:34-1:45 | `/path/versions?from=3&to=4`: 16 kept, 0 inserted, 1 dropped; Union types still "done" | "The version diff shows what was kept, dropped and inserted. Versions are append-only, and the step I finished carries over as done." |
| 1:45-1:59 | `/path`, step "Ownership and moves"; in the Tutor column type "How is ownership different from JS references?", **Send**: two tool rows and a `graph` answer | "The agent feature is the Tutor. With a key, Claude runs a bounded loop of read-only tools. Tonight there's no key, so it answers from the graph, still showing its tool calls." |
| 1:59-2:10 | Type `/add-gap concept:macros`, **Send**: a proposal card with the dry-run diff, Accept and Reject | "The Tutor never changes my path by itself. A change comes as a proposal, with a dry-run diff of exactly what would happen." |
| 2:10-2:20 | **Accept**: "Accepted, created path v5." and the version event in the thread; Macros back on the map | "Only when I press Accept does it create a new version, and the thread records it." |
| 2:20-2:31 | Restarted with `AGENT_FAULT=timeout`. `/` then `/path?step=5`: "The agent did not answer in 20 s. Showing the graph answer instead.", chip "Agent offline" | "Failure paths. I restart with a forced timeout. Same step, no error page: the graph answer, a labelled notice, and the chip says Agent offline." |
| 2:31-2:40 | Send "Why does my match not compile?" in the Tutor: graph answer with tool rows, the timeout notice and **Retry** | "The chat degrades the same way: the graph answer, the notice, and a Retry button. My message is never lost." |
| 2:40-2:51 | Restarted with `AGENT_FAULT=badjson`. `/` then `/path?step=5`: "The agent reply could not be read, even after one retry." under the graph note | "Last, malformed output. The Tutor retries once with a repair prompt, and when that still fails it shows the graph answer with a could-not-read line." |
| 2:51-2:58 | Same page, caption "Offline first" | "Every capability works offline first, and every agent failure stays labelled. That's skillpath." |

## Capabilities checklist

| Capability | Where in the video |
|---|---|
| Skill profile | 0:00-0:25 |
| Gap analysis (add and remove) | 0:25-0:50 |
| Learning path | 0:50-1:10 |
| Progress check (done, next step, path change with carry-over) | 1:10-1:45 |
| Agent feature (Tutor chat, tool rows, proposal accepted) | 1:45-2:20 |
| Timeout fallback (`AGENT_FAULT=timeout`) | 2:20-2:40 |
| Bad-JSON fallback (`AGENT_FAULT=badjson`) | 2:40-2:58 |

## Dry runs

- Agent dry run (recording, 2026-12-09): 5 of 5 capabilities on screen, plus both fallbacks,
  duration 2:58. Checked from frames extracted at the timestamps above.
- Person rehearsal, reading the narration over the video with a timer: ___ of 5 capabilities
  on screen, duration ___:___ (fill in).

What the video does not show: the live agent (no key overnight). With a key, the same step
shows an `agent` note, explanations are graded, and the Tutor streams an `agent` answer.
