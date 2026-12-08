---
title: skillpath UI mockups - design notes
template: ux-quick
status: final
sources:
  - ../../README.md
  - ../brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - ../../docs/CHALLENGE.md
created: 2026-12-08
updated: 2026-12-08
---

# skillpath UI mockups - design notes

## Table of Contents

- [Goal and surfaces](#goal-and-surfaces) - screens, files, porting
- [Key flow](#key-flow) - next step and goal change
- [States and microcopy](#states-and-microcopy) - agent failures, empty states
- [Visual direction and mockups](#visual-direction-and-mockups) - tokens, components
- [Decisions made without asking](#decisions-made-without-asking)
- [Open questions](#open-questions)

## Goal and surfaces

Mobile-first, server-rendered screens for the demo persona Sam, a TypeScript developer with goal Stack: Rust. Contracts: [EXPERIENCE.md](EXPERIENCE.md) (behaviour, states, copy; wins on conflict) and [DESIGN.md](DESIGN.md) (tokens, components). Start at [index.html](index.html).

Screens: [home](mockups/01-home.html), [profile](mockups/02-profile.html), [gaps](mockups/03-gaps.html), [path](mockups/04-path.html), [version diff](mockups/05-path-versions.html), [step check and grading](mockups/06-step-check.html), [agent states](mockups/07-agent-states.html).

Porting: each mockup is plain HTML with one inline `<style>` block, identical in every file. Move that block to `static/app.css` (or keep it in `base.html`), wrap header + tab bar in `base.html`, and drop anything marked `mock-only` (the mockup bar, state labels, `#light`/`#dark` anchors). Form `action`s already use the README routes.

## Key flow

See [EXPERIENCE.md Key Flows](EXPERIENCE.md#key-flows): Sam answers the next check (with the pending-review failure branch), and Sam changes the goal and sees the v2 to v3 diff with progress carried over.

## States and microcopy

Full table: [EXPERIENCE.md State Patterns](EXPERIENCE.md#state-patterns). Load-bearing strings:

| Situation | Copy | Badge |
|---|---|---|
| Timeout / upstream | "Agent offline, showing the graph path." | `cache` + "stale - from path v2, 2 h ago", or `graph` |
| No key | "Offline mode." | `graph` |
| Grading fails | "Pending review" + "Your answer is stored and is not lost." + Retry grading | none until graded |
| Known concept | "You know this from TypeScript (level 5)." | - |
| New version | "3 completed steps carried over." | - |

## Visual direction and mockups

Calm, text-first developer tool: warm paper / dark ink neutrals, one iron-oxide accent, system fonts, monospace for code and badges. GapKind tags green / amber / blue with their word always printed. Diff uses `=`, `+`, `-` signs. Tokens and component specs: [DESIGN.md](DESIGN.md).

## Decisions made without asking

- Persona named "Sam (demo)"; numbers: head start 6 of 17, path v2 with 11 steps, 3 done, next step "Ownership and moves".
- Goal-change example: Stack: Rust to Project: "Rust web API with axum" (inserts serde and tokio, drops Lifetimes and Generics).
- Navigation: bottom tab bar with 4 tabs (Next, Path, Gaps, Profile); versions and step check are sub-pages.
- Check = multiple-choice prediction (graded from the graph, never waits on the agent) plus optional free-text explanation (agent-graded). A failed grade leaves the step Done and only the explanation pending.
- Bad JSON after retry falls back quietly (tiny note, no banner); timeouts get the visible banner.
- Agent suggestions not in the graph can be accepted as custom gaps without graph links.
- No JavaScript at all; path steps expand with `<details>`. htmx is optional enhancement only.
- Mockup-only theme switch via `#light` / `#dark` URL fragment and CSS `:has()`; the app itself just follows the OS.
- One combined `<style>` block rather than true inline `style=""` attributes, so it ports to one CSS file.

## Open questions

- Known-skill threshold: mockups say "Level 3 or higher counts as known"; confirm in the `gap` module.
- Graph node ids (`rust.ownership` ...) are placeholders until the Rust graft in `graph` is written.
- For Role and Project goals the goal value field becomes a free-text input; only the Stack select is mocked.
