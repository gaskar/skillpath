---
name: skillpath
status: final
sources:
  - ../../README.md
  - ../brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - ../../docs/CHALLENGE.md
updated: 2026-12-08
---

# skillpath - Experience Spine

This file wins over the mockups and `DESIGN.md` on conflict.

## Foundation

Server-rendered by axum + askama. Every action is a plain HTML form (`GET` to read, `POST` then redirect to `GET`). No JavaScript is required. htmx is optional and only replaces full-page posts in place (remove gap, retry grading); each screen works without it. Theme follows `prefers-color-scheme`.

## Information Architecture

| Screen | Route | Reached from | Mockup |
|---|---|---|---|
| Home / next step | `/` | Tab "Next", app open | [01-home](mockups/01-home.html) |
| Profile | `/profile` | Tab "Profile" | [02-profile](mockups/02-profile.html) |
| Gaps | `/gaps` | Tab "Gaps" | [03-gaps](mockups/03-gaps.html) |
| Path | `/path` | Tab "Path", home link | [04-path](mockups/04-path.html) |
| Path version diff | `/path/versions` | "Versions" button, save flash | [05-path-versions](mockups/05-path-versions.html) |
| Step check | `/path/steps/:n/check` | Next-step button | [06-step-check](mockups/06-step-check.html) |
| Agent states | (shared partials) | all screens | [07-agent-states](mockups/07-agent-states.html) |

Askama partials: `base.html` (header, agent chip, banner slot, tab bar), `_kind.html`, `_source.html`, `_step.html`, `_banner.html`.

## Voice and Tone

Plain, second person, short sentences, no exclamation marks.

| Use | Avoid |
|---|---|
| "You know this from TypeScript (level 5)." | "Great news, you can skip this!" |
| "Agent offline, showing the graph path." | "Error 504" |
| "Your answer is stored and is not lost." | "Something went wrong" |

## Component Patterns

- Head start: shows before any gap list (home and gaps). Text: `{covered} of {total}` plus "concepts already covered".
- Kind tag: one of `Transfers`, `False friend`, `New`, from `GapKind`.
- Source badge: one of `graph`, `agent`, `cache`. Every generated text block (bridge note, explanation grade, change note, suggested additions) shows one. `cache` always shows `stale - from path v{n}, {age}`.
- Agent chip in header: `Agent on` (key set, last call ok), `Agent offline` (last call failed), `Offline mode` (no key).
- Step: title, kind tag, source badge, "You know" anchor, "What differs", one check question, graph node id, link to The Book or Rust by Example.

## State Patterns

| Screen | State | Behaviour and copy |
|---|---|---|
| Home | No goal | Card "Set a goal to get a path." Primary button to profile. |
| Home | All done | "You finished all {n} steps". Links: edit gaps, change goal. |
| Profile | Validation | Field border turns `bad`; message under field, e.g. "Years must be 0 to 50." Form keeps entered values. |
| Profile | Saved, goal changed | Redirect with banner `ok`: "Profile saved. Your goal changed, so path v{n} was created." Link to diff. |
| Gaps | Removed gap | Line "Removed by you: {name}" with a Restore button. |
| Gaps | No gaps | "No gaps" card. |
| Gaps | Suggested additions | Agent-proposed skills listed with Accept / Reject. Ids not in the graph say "Not in the skill graph." Nothing is added without Accept. |
| Path | Step states | Done, Next (opened by default), To do, Skipped with reason "You know this from TypeScript (level {n})." |
| Diff | Any new version | Banner "{n} completed steps carried over." Rows `=` kept, `+` inserted, `-` dropped with reason. Summary counts. |
| Diff | Agent off | Change note is a graph summary with `graph` badge. |
| Check | Correct / wrong | MC graded from the graph instantly. Wrong keeps the step open with "Try again". |
| Check | Grading fails | MC still graded. Explanation shows "Pending review", the saved text, and "Retry grading". Step counts as done on the MC answer. |
| Any | No API key | Info banner "Offline mode." once; notes use `graph`. |
| Any | Timeout / upstream / rate limit | Warn banner "Agent offline, showing the graph path." Cached note with `cache` + stale label, else graph note. |
| Any | Bad JSON after one retry | No banner. Graph note plus a tiny line "The agent reply could not be read, even after one retry." |

## Accessibility Floor

Tap targets 44px or more. Visible focus ring on every control. Colour never carries meaning alone. Banners for agent failures use `role="status"`. Progress bars carry an `aria-label` with the numbers.

## Key Flows

### Flow 1 - Sam takes the next step

1. Sam opens `/`. Head start "6 of 17" shows first, then progress "3 of 11".
2. The next-step card shows "Ownership and moves" with anchor, difference and an agent note.
3. Sam taps "Answer the check question", picks "It does not compile", adds an explanation, submits.
4. Climax: "Correct" from the graph, agent grade on the explanation, "Step 4 is done", button to the next step.
5. Failure branch: the agent times out. The MC result still shows; the explanation is saved as "Pending review" with "Retry grading".

### Flow 2 - Sam changes the goal

1. On `/profile` Sam switches goal to Project: "Rust web API with axum" and saves.
2. A banner reports path v3 and links to `/path/versions`.
3. Climax: the diff shows 9 kept, 2 inserted, 2 dropped, and "3 completed steps carried over."
4. Failure branch: agent off. The change note falls back to a graph summary.
