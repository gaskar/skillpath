# skillpath demo script

A storyboard of 1:28 for the demo video, with the narration to read over it (about 200 words,
a comfortable pace for 90 seconds). The video is screen only:
[docs/demo/skillpath-demo.mp4](demo/skillpath-demo.mp4). It is recorded by
`scripts/demo/record.sh`, which drives the release build with Playwright at 1440 x 900 and
paces every scene to the timestamps below. Each scene has a short caption at the bottom left,
so the video also reads without narration.

Persona: **Sam**, a TypeScript developer given Rust overnight. "I don't need to be told what a
variable is. Which of my instincts will betray me?"

## Setup

The recording runs two servers one after another on port 3100, because `AGENT_FAULT` is read
once at startup. Each runs from a scratch directory with a fresh `skillpath.db`, so it starts
from the seeded Sam profile and the repo's own database is untouched:

1. **main** (0:00-1:14): the live agent, no fault. `record.sh` passes `ANTHROPIC_API_KEY` or
   `AGENT_BACKEND=claude-cli` through from your environment and refuses to record without one.
2. **timeout** (1:14-1:28): `AGENT_FAULT=timeout`, no key: the agent never answers.

```sh
ANTHROPIC_API_KEY=... scripts/demo/record.sh      # or AGENT_BACKEND=claude-cli scripts/demo/record.sh
scripts/demo/record.sh --offline                  # rehearsal, no live agent: target/demo/
```

Live agent replies take a few seconds to twenty. The script waits for each reply to finish and
speeds up only that wait in the final cut, so the scene times below hold. It refuses to write a
video longer than 90 s.

The demo uses a Stack goal and graph ids. A free-text Project goal needs the agent to map it
onto graph skills and is not part of this cut.

## Storyboard and narration

| Time | Screen | Narration |
|---|---|---|
| 0:00-0:06 | `/profile`: Sam (demo), goal Stack: Rust, skills TypeScript 4, JavaScript 4, React 3, Node 3; scroll to the skills table | "This is skillpath, built in Rust with Leptos. Sam is a TypeScript developer who has to learn Rust. His profile stores skills, levels, experience and a goal." |
| 0:06-0:17 | `/gaps`: head start and gaps from the skill graph; **Remove** Macros (path v2); add **Docker** from "Gap to add" (path v3) | "Gap analysis starts from the skill graph. I remove Macros and add Docker; each edit makes a new path version." |
| 0:17-0:25 | `/path`: the map with False friend, New, Transfers and Skill colours, skipped steps; open "Union types versus enums" | "The learning path puts prerequisites first and skips what Sam knows. Each step compares TypeScript with Rust." |
| 0:25-0:31 | **Answer the check question**: "Compile error: non-exhaustive patterns", **Check answer**: Correct, step done | "A progress check grades my answer from the transfer table and marks the step done." |
| 0:31-0:34 | `/`: Next step and progress | "Home shows my progress and what comes next." |
| 0:34-0:38 | `/gaps`: **Remove** Lifetimes, path v4 | "Now the path changes: I drop Lifetimes." |
| 0:38-0:43 | `/path/versions?from=3&to=4`: kept, dropped; Union types still done | "The version diff shows what was kept and dropped. My finished step carries over." |
| 0:43-0:48 | `/path`, step "Ownership and moves"; Tutor: "What is the weather now?": the decline notice with in-scope suggestions | "The agent feature is the Tutor. It stays on topic and declines the weather." |
| 0:48-1:01 | Tutor: "How is ownership different from JS references?": tool rows, then an answer labelled `source: agent` | "In scope, Claude calls read-only tools on my profile and path, and the answer is labelled as the agent's." |
| 1:01-1:14 | Tutor: "Put Macros back on my path.": a proposal card with the dry-run diff; **Accept**: path v5 | "When I ask for a change, it comes back as a proposal with a dry-run diff. Nothing changes until I accept." |
| 1:14-1:28 | Restarted with `AGENT_FAULT=timeout`: `/path?step=5` with "The agent did not answer in 20 s. Showing the graph answer instead." and the chip "Agent offline"; then a chat message: graph answer, notice and **Retry** | "And when the LLM fails, here a forced timeout, there is no error page: the graph answer, a labelled notice, the Agent offline chip, and Retry. Malformed replies get one repair retry, then the same fallback. That's skillpath." |

## Capabilities checklist

| Capability | Where in the video |
|---|---|
| Skill profile | 0:00-0:06 |
| Gap analysis (add and remove) | 0:06-0:17 |
| Learning path | 0:17-0:25 |
| Progress check (done, next step, path change with the version diff) | 0:25-0:43 |
| Agent feature (scope guard, live tool rows and agent answer, proposal accepted) | 0:43-1:14 |
| LLM failure (`AGENT_FAULT=timeout`: graph fallback, notice, Agent offline chip, Retry) | 1:14-1:28 |

## Dry runs

- Offline rehearsal (`record.sh --offline`, 2026-12-09): scene mechanics and timing checked
  from extracted frames; the agent scenes show graph answers there.
- Final recording with the live agent (2026-12-09, `AGENT_BACKEND=claude-cli`): 5 of 5 capabilities on
  screen plus the scope guard and the timeout fallback, duration 88.0 s.
- Narrated version: `docs/demo/skillpath-demo-narrated.mp4`, the same video with this narration read
  by the macOS voice Samantha at each timestamp (`python3 scripts/demo/narrate.py <workdir>
  docs/demo/skillpath-demo.mp4 docs/demo/skillpath-demo-narrated.mp4 200`). Record your own voice
  over the silent file instead if you prefer.
- Person rehearsal, reading the narration over the video with a timer: duration ___:___.
