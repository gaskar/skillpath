---
title: skillpath UI mockups v2 - design notes
template: ux-quick
status: final
companions: [EXPERIENCE.md, DESIGN.md]
sources:
  - ../../README.md
  - ../brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - ../tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - ../ux-mockups/ux-quick-skillpath.md
created: 2026-12-08
updated: 2026-12-08
---

# skillpath UI mockups v2 - design notes

## Table of Contents

- [Goal and surfaces](#goal-and-surfaces) - what changed from v1, screens
- [Key flow](#key-flow) - ask, check, change goal by talking
- [States and microcopy](#states-and-microcopy) - Tutor failures and proposals
- [Visual direction and mockups](#visual-direction-and-mockups) - shadcn tokens, porting
- [Architecture impact](#architecture-impact) - tool loop, memory, SSE, tables
- [Decisions made without asking](#decisions-made-without-asking)
- [Open questions](#open-questions)

## Goal and surfaces

v2 of the skillpath UI for the same persona, Sam (demo), TypeScript developer moving to Rust. Changes from [v1](../ux-mockups/ux-quick-skillpath.md) (unchanged): desktop-first at 1440 x 900 for the demo recording, shadcn/ui look in plain askama HTML, and a Tutor chat that acts on the product. Contracts: [EXPERIENCE.md](EXPERIENCE.md) (wins on conflict) and [DESIGN.md](DESIGN.md). Start at [index.html](index.html).

Screens: [dashboard](mockups/01-dashboard.html), [profile](mockups/02-profile.html), [gaps](mockups/03-gaps.html), [path map](mockups/04-path.html), [version diff](mockups/05-path-versions.html), [step check](mockups/06-step-check.html), [Tutor states](mockups/07-chat-states.html), [command menu](mockups/08-command-palette.html), [phone](mockups/09-phone.html). Each has `#light` and `#dark`.

Chat concept, alternatives and reasons: [EXPERIENCE.md, Chat concept](EXPERIENCE.md#chat-concept-the-tutor-as-a-pair-planner). In one line: the Tutor is a context-anchored thread whose output is a cited answer, a quick check, or a typed, graph-validated, dry-run proposal that only applies on Accept and becomes a path version.

## Key flow

[EXPERIENCE.md, Key Flows](EXPERIENCE.md#key-flows): ask about the next step and answer its check (timeout branch), change the goal by talking (agent-off branch through `/goal`), and "I already know this" through a one-question quiz.

## States and microcopy

Full table: [EXPERIENCE.md, State Patterns](EXPERIENCE.md#state-patterns); every Tutor state is drawn in [07-chat-states](mockups/07-chat-states.html).

| Situation | Copy | Source |
|---|---|---|
| Timeout | "The agent did not answer in 20 s." + "Showing the graph answer instead." | `graph` |
| Bad JSON | "The agent reply could not be read, even after one retry." | `graph` |
| Rate limit | "Waiting: rate limited, sends again at 14:23" + Retry now | `cache` + "stale - from path v2, 2 h ago" |
| No key | "Offline mode" / "Type / for commands, or search your path" | `graph` |
| Proposal | "Nothing changes until you accept." / "Rejected 14:33. Nothing changed." / "The path changed to v4 after this was proposed." | - |
| Unknown id | "Not in the skill graph. Accepting adds it as your own skill without graph links." | - |

## Visual direction and mockups

shadcn zinc neutrals with the v1 iron-oxide as `--primary`; tokens and component-to-partial map in [DESIGN.md](DESIGN.md). Each mockup is one self-contained HTML file: token block, small base layer, then only the Tailwind utilities that page uses (hand-compiled equivalents, same class names the Tailwind standalone CLI would emit). Zero external requests. The only script is an optional one-liner that scrolls threads to the latest message.

Porting: move the token block and base layer into `static/input.css`, let the Tailwind standalone CLI generate utilities from `templates/`, drop `mock-only` rules and set `--mockbar: 0px`. Verified with headless Chromium (Playwright) at 1440 x 900 and 390 x 844, light and dark: no horizontal overflow on the app screens.

## Architecture impact

- **Multi-step tool calling: yes, as designed.** The tool rows show a bounded agent loop (at most 4 read-only tool rounds, then one structured `TutorReply`, 20 s budget). This is the trigger named in the tech evaluation (D4): revisit rig-core behind the `Tutor` trait, or hand-roll the loop in `ClaudeTutor`. A one-call fallback exists: the server pre-fetches the tools for the intent and shows them as the same rows. The UI is identical either way, so the decision can wait for the spike.
- **Conversation memory: yes.** The last 6 thread items go into each turn. This is the second D4 revisit trigger.
- New pieces: `chat_messages` and `proposals` tables (status, base version, result version, items), SSE endpoint, `PathEdit` shared by forms and proposals, `dry_run(edit)` in `path`, slash-command parser, `/palette` route.
- The transfer table needs a TS snippet and a Rust snippet per concept, so offline "Explain" and quizzes have content.
- Agent never writes state: Accept is a normal form post. This keeps the safety and failure story from v1.

## Decisions made without asking

- Concept name "Tutor"; panel 400px on the right at >= 1280px, Sheet below that, bottom Sheet plus docked ask bar on phones.
- Tokens in HSL triplets (shadcn v3 / Tailwind v3 convention) rather than oklch, for easy hand-compiling and askama-friendly config.
- System fonts instead of Geist/Inter (no external requests).
- One thread per profile, not per step; context chips do the anchoring.
- Accept on profile proposals allows partial selection; unknown ids unchecked by default.
- "Restore v2" creates a new version rather than deleting v3.
- Slash command set: `/explain`, `/quiz`, `/skip`, `/goal`, `/add-gap`, `/remove-gap`, `/evidence`, `/retry`.
- 20 s agent timeout, 4 tool rounds, last 6 items of memory (numbers are placeholders for the spike).
- Path map nodes positioned by the server from topological depth (inline `style`), edges as one SVG.
- Sample data from v1 reused: head start 6 of 17, path v2 with 11 steps, 3 done, goal-change example to "Rust web API with axum". Graph ids for non-Rust skills (`devops.docker`, `api.graphql`, `api.serde`, `rust.tokio`) are placeholders.

## Open questions

- rig-core vs hand-rolled loop vs pre-fetch fallback: decide in the `ClaudeTutor` spike (owner: Winston / build).
- Real graph ids for evidence matching (Docker, GraphQL, unit testing) once `skills.json` is mapped (owner: build).
- Whether Cmd K ships in the first cut or only the composer slash commands (owner: PM, time permitting).
