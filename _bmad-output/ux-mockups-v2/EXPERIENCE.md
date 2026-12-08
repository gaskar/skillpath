---
name: skillpath
status: final
sources:
  - ../../README.md
  - ../brainstorm-agentic-learning-path/brainstorm-agentic-learning-path.md
  - ../tech-evaluation-agent-library/tech-evaluation-agent-library.md
  - ../ux-mockups/EXPERIENCE.md
updated: 2026-12-08
---

# skillpath v2 - Experience Spine

This file wins over the mockups and `DESIGN.md` on conflict. v1 behaviour (head start first, source badges, pending review, carried-over progress) still holds unless changed here.

## Foundation

- axum + askama, server-rendered. Every action is a plain form (`POST`, then `303` to a `GET`). The product works with JavaScript off and with the agent off.
- Vendored htmx (single static file) plus its SSE extension is the only JS: it posts the composer without a reload, streams Tutor tokens, and swaps proposal cards in place. Without it, the composer posts and the page re-renders when the reply is complete (bounded by the agent timeout).
- Desktop-first: 1440 x 900 is the demo frame. Responsive down to 390px with no tab bar (see `DESIGN.md` Layout).

## Information Architecture

| Screen | Route | Mockup |
|---|---|---|
| Next step (dashboard) | `/` | [01-dashboard](mockups/01-dashboard.html) |
| Profile | `/profile` | [02-profile](mockups/02-profile.html) |
| Gaps | `/gaps` | [03-gaps](mockups/03-gaps.html) |
| Path map and step | `/path`, `/path?step=5` | [04-path](mockups/04-path.html) |
| Version diff | `/path/versions?from=2&to=3` | [05-path-versions](mockups/05-path-versions.html) |
| Step check | `/path/steps/:n/check` | [06-step-check](mockups/06-step-check.html) |
| Tutor states | partials | [07-chat-states](mockups/07-chat-states.html) |
| Command menu | `Cmd K`, `/palette?q=` | [08-command-palette](mockups/08-command-palette.html) |
| Phone | same routes | [09-phone](mockups/09-phone.html) |

Tutor routes: `POST /chat` (text, context), `GET /chat/stream/:msg` (SSE: `tool`, `token`, `done`, `error` events), `POST /chat/:msg/retry`, `POST /chat/quiz/:id`, `POST /proposals/:id/accept` (optional `items[]` for partial accept), `POST /proposals/:id/reject`, `POST /proposals/:id/recheck`.

## Chat concept: the Tutor as a pair-planner

**Chosen.** The Tutor is a thread docked beside the product, but its output is not prose about the product: every turn ends in a cited answer, a quick check, or a **typed proposal** to change the profile, gaps, goal or path. Four rules:

1. **Anchor.** The selected step, gap, skill, path version or pasted evidence travels with the message as a context chip ("Asking about: Step 4 Ownership and moves"). Every "Ask about this step", "I already know this" and "Explain in my terms" button just sets the context and a slash command. Replies cite graph nodes as chips that link back.
2. **Act.** A proposal is a `PathEdit` (the same enum the gap and profile forms produce), validated against the graph and dry-run before it is shown: the card already says "+2 -2, 3 done carry over". Accept posts a form, creates path v(n+1) and drops a version event into the thread. Reject is recorded and not re-proposed in that thread. If the path moved since, the card turns "Out of date" with a re-check.
3. **Account.** One thread per profile, interleaving messages, tool rows (what the agent read, with timing), proposals and version events. The thread is the readable changelog of the path; `/path/versions` links back to the message that caused each version.
4. **Degrade.** Slash commands, quizzes (graded from the transfer table), dry runs and graph answers never need the agent. With the agent off the Tutor still answers, labelled `source: graph`.

**Why this one.** The brainstorm named "a chat box bolted onto a CRUD app" as the failure mode. Here the chat has no powers the forms lack and the forms have no powers the chat lacks: both produce the same `PathEdit`, both create versions, both show diffs. The agent adds judgement (what to propose, how to explain it to a TypeScript developer) without ever writing state on its own, which also keeps every failure mode recoverable.

**Rejected alternatives.**

- *Free-form chat sidebar* (Q&A about the page, no actions): cheap, but it is exactly the bolted-on failure mode, and judges would see an LLM wrapper rather than an agent.
- *Chat-first app* (onboarding, gaps and path all done conversationally, forms hidden): impressive in a demo, but it hides the deterministic planner, breaks the offline baseline and blurs the judges' five-capability table.
- *Inline-only agent* (per-step popovers and margin notes, no thread): best anchoring, but no history, no multi-turn quiz and nowhere for proposals and version events to live. Kept as entry points that open the Tutor.
- *Command menu as the only agent surface*: fast for power users, invisible in a video. Kept as the second entry point.

## Thread item kinds

`enum ThreadItem { User, Agent, ToolRows, Proposal, Quiz, Explain, VersionEvent, Failure }`; one askama partial each.

| Kind | Behaviour |
|---|---|
| User | Right-aligned bubble with its context chip and optional slash-command tag. States: sent, `Not sent. Your text is kept.` + Retry, `Waiting: rate limited, sends again at {t}` + Retry now. |
| Agent | Tutor avatar, source badge (`agent`, `graph`, `cache` + stale note), time or "streaming". Body, then `Cites` node chips, then up to 3 follow-up chips. |
| Tool rows | Collapsed one-liner `agent used 3 tools: read_step, read_profile, graph_neighbors  2.4 s`; `<details>` opens rows `name(args) result ms` with ok / cache / running / failed marks. Graph-only answers show rows too, so offline behaviour is just as visible. |
| Proposal | Header `Proposal · {goal, path, gaps, profile}` and a status badge; diff rows `=`, `+`, `-`, `~`; dry-run footer; Accept / Reject. Profile proposals have per-item checkboxes; unknown skill ids are flagged "Not in the skill graph." and unchecked by default. |
| Quiz | One question from the transfer table, radio options, graded instantly from the graph. Correct after `/skip` leads to a removal proposal; wrong keeps the step and offers help. Answers are logged as evidence. |
| Explain | TS snippet and Rust snippet. Stacked in the panel; pinned to the step as the "In your terms" tab, where it shows side by side. |
| Version event | Centered divider: `Path v3 created · 9 kept, 2 inserted, 2 dropped · 3 done carried over · diff`. |

## Slash commands and the command menu

Parsed on the server, deterministic, all work offline: `/explain [step]`, `/quiz [step]`, `/skip [step|gap]` (quiz first), `/goal <kind> <value>`, `/add-gap`, `/remove-gap`, `/evidence`, `/retry`. `Cmd K` opens one list where typed text yields: "Ask the Tutor: {text}" (first, Enter), matching commands with their dry-run result, and go-to results for steps and gaps. Agent off: the Ask row is disabled with "Agent off. Graph answer below instead."

## Agent loop and tools

Read-only tools: `read_profile`, `read_path(version)`, `read_step(n)`, `read_gap(id)`, `read_answer(step)`, `read_evidence(text)`, `graph_neighbors(id)`, `graph_search(text)`, `graph_lookup(ids)`, `transfer_table(id)`, `dry_run(edit)`. No tool writes. The final model output is one structured `TutorReply { text, cites[], proposal?: PathEdit, quiz?: QuizRef, explain?: Pair }`, validated with serde and against the graph.

Bounded loop: at most 4 tool rounds and one final answer, 20 s total budget, then the graph fallback. Conversation memory: the last 6 thread items plus the current context are sent each turn. Text streams over SSE; tool rows are emitted as they finish; a proposal card is only rendered after the final JSON validates, never streamed partially.

Cheaper fallback with the same UI: the server pre-fetches the tools for the intent (context + slash command decide which), shows them as the same rows, and makes one structured call. The mockups do not change.

## State Patterns

| Where | State | Behaviour and copy |
|---|---|---|
| Tutor | Empty | "Ask about {context}" + starter chips from the context. "Changes only apply when you accept them." |
| Tutor | Streaming | Caret at the end of text, Stop replaces Send; Stop keeps the partial text labelled `agent`. |
| Tutor | Timeout | Warning alert "The agent did not answer in 20 s." + graph answer `source: graph` + "Retry with the agent". Header chip "Agent offline". |
| Tutor | Bad JSON after one retry | No alert. Graph answer + one line "The agent reply could not be read, even after one retry." |
| Tutor | Rate limited | User message queued with the resend time and Retry now. Last good answer from cache, `stale - from path v2, 2 h ago`. |
| Tutor | No key | Info box "Offline mode", composer placeholder "Type / for commands, or search your path". Not an error. |
| Tutor | Not sent | Dashed bubble, "Not sent. Your text is kept." + Retry. |
| Proposal | Pending / accepted / rejected / out of date | See thread item table. Accepted shows "Accepted {t}", Open diff, Restore v{n-1}. Restore creates a new version, never rewrites history. |
| Check | Grading fails | MC graded from the graph; explanation "Pending review" + Retry grading in the page and in the thread. Step counts as done. |
| Any page | Agent offline | Top bar and Tutor chip "Agent offline"; page alert "Agent offline, showing the graph path." on screens with generated notes. |
| Profile | Validation | Field `border-destructive`, message under the field ("Years must be 0 to 50."), values kept. |

## Voice and Tone

Plain, second person, short sentences, no exclamation marks, no emojis. The Tutor speaks the same way: "Before I propose dropping it, one quick check." not "Great question!". Failure copy says what still works: "Showing the graph answer instead.", "Your answer is stored and is not lost."

## Accessibility Floor

Visible focus ring (`--ring`) on every control. Colour never carries meaning alone. Thread is an `<ol>`; the streaming message is `aria-live="polite"`; degraded alerts are `role="status"`. Proposal cards are `role="group"` with the proposal title as label; Accept and Reject are real form buttons. Command menu uses `role="dialog"` / `listbox` / `option` with `aria-selected`. Tap targets 44px on phone layouts.

## Key Flows

### Flow 1 - Sam asks, then checks (demo beat 3-4)

1. `/`: head start 6 of 17, progress 3 of 11, next step "Ownership and moves".
2. Sam clicks "Ask about this step"; the composer shows the step chip. He asks why `a` is unusable. Tool rows appear, then a streamed answer citing `rust.ownership`, `rust.borrowing`.
3. He answers the check. Climax: "Correct" from the graph, step 4 done.
4. Failure branch (`AGENT_FAULT=timeout`): grading times out; the explanation is pending review with Retry, and the Tutor keeps answering from the graph.

### Flow 2 - Sam changes the goal by talking (demo beat 4-5)

1. In the Tutor: "I am building an axum API at work next month. Can the path focus on that?"
2. Tool rows show `graph_search` and `dry_run`. A goal proposal shows +serde, +tokio, -Lifetimes, -Generics, 3 done carry over.
3. Climax: Accept. Version event in the thread, toast "Path v3 created", `/path/versions` diff with the agent's "why the path changed" note.
4. Failure branch: agent off. Sam types `/goal project "Rust web API with axum"`; the same proposal card appears with `source: graph`, and the change note is the graph summary.

### Flow 3 - "I already know this"

1. On a gap or step Sam clicks "I already know this" (or types `/skip`).
2. One quiz question from the transfer table, graded by the graph.
3. Correct: removal proposal with the quiz logged as evidence. Wrong: step kept, help offered.
