//! The Tutor chat: the thread, the composer, proposal cards, quizzes, the command palette and
//! their server functions (story 5, decisions D4 and D6).
//!
//! The thread is one insert-only list of items per profile. Slash commands, quizzes, graph
//! answers and proposals need no agent; a free-text message runs one bounded Tutor turn.
//! Nothing a reply says changes state: only the Accept form creates a path version, through
//! the same `commit_version` as the gap and profile forms (INV-1, INV-7). Every action is a
//! server function behind an `ActionForm`, so it posts as a plain form and redirects with
//! JavaScript off (INV-5). With JavaScript on, the composer stores the message and the panel
//! reads the reply from `GET /chat/stream/{msg}` over server-sent events.

use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_query_map};
use serde::{Deserialize, Serialize};

use super::path::CiteChip;
use super::versions::{DiffRow, DiffRows};
use super::{Flash, Notice, Source};
use crate::app::Actions;
use crate::ui::{
    Alert, Button, ButtonSize, ButtonVariant, CodeBlock, Icon, NodeChip, Sheet, SheetSide,
    SourceBadge,
};

/// The most characters a message may have.
pub const MESSAGE_MAX: usize = 2000;

/// The fixed alert for a `?chat=` code. Codes, never text, travel in the URL.
pub fn chat_alert(code: &str) -> Option<Flash> {
    let message = match code {
        "invalid" => "That action does not apply any more. Nothing was changed.",
        "stale" => {
            "The path changed after this was proposed. Nothing was changed. Re-check the proposal."
        }
        "empty" => "Type a message or a /command. Nothing was sent.",
        "long" => "Keep a message to 2000 characters or fewer. Nothing was sent.",
        "server" => "Something went wrong on the server. Nothing was changed. Try again.",
        _ => return None,
    };
    Some(Flash::error(message))
}

/// One tool call of a turn, as the thread shows it: name, short arguments, a short result,
/// whether it worked, and its time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolRow {
    pub name: String,
    pub args: String,
    pub result: String,
    pub ok: bool,
    pub ms: u64,
}

/// The step a message is about: `step:<key>` with the step's position and title when sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextChip {
    /// `step:<step key>`, the value the composer posts.
    pub value: String,
    /// "Step 4".
    pub label: String,
    pub title: String,
}

/// A link under an answer that pre-fills the composer, e.g. `/explain 5`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowUp {
    pub label: String,
    pub href: String,
}

/// A proposal's status. Pending until a decision row exists; out of date while pending on an
/// older path version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProposalStatus {
    #[default]
    Pending,
    /// Accepted; created this path version.
    Accepted(u32),
    Rejected,
    /// Pending, but the path is now at this newer version.
    OutOfDate(u32),
    /// Replaced by a fresh proposal on a newer version.
    Rechecked,
}

/// A proposal card: one path edit, dry-run against `base` before it was shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalView {
    /// The proposal id the Accept, Reject and Re-check forms post (set when loaded).
    #[serde(default)]
    pub id: i64,
    /// "Add gap: Macros", "Change goal to Project: ...".
    pub title: String,
    /// "gaps" or "goal".
    pub scope: String,
    /// The inserted and dropped steps.
    pub rows: Vec<DiffRow>,
    pub kept: usize,
    pub inserted: usize,
    pub dropped: usize,
    /// Done steps that carry over.
    pub carried: usize,
    pub base: u32,
    /// The agent's proposal text, or the graph summary.
    pub note: String,
    pub source: Source,
    #[serde(default)]
    pub status: ProposalStatus,
}

/// One thread item. Stored as serde JSON (insert-only); `answered` and a proposal's id and
/// status are filled in when the thread is loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemView {
    /// A message from the learner, with its context chip and slash command.
    User {
        text: String,
        context: Option<ContextChip>,
        command: Option<String>,
        /// A question with no reply that is not being answered now (its stream never ran):
        /// shown with Retry. Set when the thread is loaded.
        #[serde(default)]
        waiting: bool,
    },
    /// A Tutor answer: from the agent, or from the graph.
    Agent {
        text: String,
        cites: Vec<CiteChip>,
        source: Source,
        notice: Option<Notice>,
        follow_ups: Vec<FollowUp>,
        #[serde(default)]
        reply_to: Option<i64>,
        /// An out-of-scope turn: `text` is the fixed notice and `follow_ups` the in-scope
        /// suggestions (decision D8).
        #[serde(default)]
        declined: bool,
    },
    /// The tools a turn ran, with their timing.
    ToolRows {
        rows: Vec<ToolRow>,
        source: Source,
        ms: u64,
        #[serde(default)]
        reply_to: Option<i64>,
    },
    Proposal(ProposalView),
    /// One question from the transfer table; `skip` when it comes before a removal proposal.
    Quiz {
        key: String,
        n: usize,
        title: String,
        intro: String,
        question: String,
        options: Vec<String>,
        skip: bool,
        #[serde(default)]
        answered: bool,
    },
    /// The graded answer to the quiz item `quiz`.
    QuizResult {
        quiz: i64,
        correct: bool,
        choice: String,
        feedback: String,
    },
    /// The step's TypeScript and Rust snippet pair.
    Explain {
        n: usize,
        title: String,
        difference: String,
        anchor: Option<String>,
        ts: Option<String>,
        rust: Option<String>,
    },
    /// A path version created from a proposal.
    VersionEvent {
        from: u32,
        to: u32,
        kept: usize,
        inserted: usize,
        dropped: usize,
        carried: usize,
    },
    /// An agent turn that failed: the graph answer, the fixed notice, and Retry for the user
    /// message `msg`.
    Failure {
        text: String,
        cites: Vec<CiteChip>,
        notice: Notice,
        msg: i64,
        /// A later retry answered the message: no Retry. Set when the thread is loaded.
        #[serde(default)]
        answered: bool,
    },
}

impl ItemView {
    /// The `kind` column value.
    pub fn kind(&self) -> &'static str {
        match self {
            ItemView::User { .. } => "user",
            ItemView::Agent { .. } => "agent",
            ItemView::ToolRows { .. } => "tool_rows",
            ItemView::Proposal(_) => "proposal",
            ItemView::Quiz { .. } => "quiz",
            ItemView::QuizResult { .. } => "quiz_result",
            ItemView::Explain { .. } => "explain",
            ItemView::VersionEvent { .. } => "version_event",
            ItemView::Failure { .. } => "failure",
        }
    }

    /// The user message this item answers, if it is part of an agent turn.
    pub fn reply_to(&self) -> Option<i64> {
        match self {
            ItemView::Agent { reply_to, .. } | ItemView::ToolRows { reply_to, .. } => *reply_to,
            ItemView::Failure { msg, .. } => Some(*msg),
            _ => None,
        }
    }
}

/// One loaded thread item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadItem {
    pub id: i64,
    /// "14:02" (UTC).
    pub time: String,
    pub item: ItemView,
}

/// Everything the Tutor panel renders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadView {
    pub items: Vec<ThreadItem>,
    pub agent_on: bool,
    pub agent_offline: bool,
    /// The model backend the agent runs on.
    pub agent_backend: Option<String>,
    /// The step the composer asks about.
    pub context: Option<ContextChip>,
    /// The composer's pre-filled text.
    pub prefill: String,
    /// The Sheet starts open (an entry link or a post brought the learner here).
    pub open: bool,
    /// Starter links for an empty thread.
    pub starters: Vec<FollowUp>,
}

/// One row of the command palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteRow {
    pub label: String,
    pub hint: String,
    pub href: String,
}

/// The command palette for a query: the Ask row, matching commands and go-to results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteData {
    pub q: String,
    /// The agent answers questions; when off, the Ask row is disabled.
    pub agent_on: bool,
    pub commands: Vec<PaletteRow>,
    pub goto: Vec<PaletteRow>,
}

/// A redirect target from a posted `next`: a local path (with its query) or `/`. Drops the
/// one-shot parameters (the entry action, the pre-fill and every page's flash codes), keeping
/// navigation such as `step`, `from`, `to` and `q`, then adds `tutor=open` and the given
/// flash parameters.
pub fn back_to(next: &str, extra: &[(&str, String)]) -> String {
    let next = next.trim();
    let local = next.starts_with('/')
        && !next.starts_with("//")
        && next.chars().all(|c| c.is_ascii_graphic() && c != '\\');
    let next = if local { next } else { "/" };
    let next = next.split('#').next().unwrap_or("/");
    let (path, query) = next.split_once('?').unwrap_or((next, ""));
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter(|p| {
            let key = p.split('=').next().unwrap_or("");
            !matches!(
                key,
                "tutor"
                    | "say"
                    | "chat"
                    | "created"
                    | "error"
                    | "result"
                    | "saved"
                    | "new"
                    | "invalid"
            )
        })
        .map(str::to_string)
        .collect();
    pairs.push("tutor=open".to_string());
    pairs.extend(extra.iter().map(|(k, v)| format!("{k}={v}")));
    format!("{path}?{}", pairs.join("&"))
}

#[cfg(feature = "ssr")]
pub mod server {
    //! The thread on the server: loading and storing items, running a turn, the proposal
    //! decisions, quiz answers and the `/chat/stream/{msg}` SSE handler.

    use std::collections::HashSet;
    use std::convert::Infallible;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use axum::extract::{Path, State};
    use axum::response::sse::{Event, KeepAlive, Sse};
    use axum_extra::extract::CookieJar;
    use futures::stream::{self, Stream};

    use super::{ContextChip, ItemView, ProposalStatus, ThreadItem, ToolRow};
    use crate::agent::{ChatEvent, ChatReply, ChatTurn, TutorContext};
    use crate::chat::{self, Command, Out, Proposal};
    use crate::db::{Answer, DbError, Decision, NewProposal, ProfileId};
    use crate::path::{Change, PathEdit, diff};
    use crate::progress::{Evidence, StepState, derive_states};
    use crate::web::Source;
    use crate::web::server::{
        AppError, AppState, Selected, is_unique_violation, reload_history, selected_from,
        tutor_context,
    };

    /// How many words one `token` event carries, and the pause between events.
    const TOKEN_WORDS: usize = 4;
    const TOKEN_PAUSE: Duration = Duration::from_millis(25);

    /// A message or proposal being worked on; dropped when the work ends. Keeps one message
    /// from running twice (two tabs, a reconnecting stream) and one proposal from being
    /// accepted twice at once.
    pub struct Claim {
        set: Arc<Mutex<HashSet<i64>>>,
        id: i64,
    }

    impl Claim {
        pub fn take(set: &Arc<Mutex<HashSet<i64>>>, id: i64) -> Option<Claim> {
            let mut running = set.lock().unwrap_or_else(|e| e.into_inner());
            running.insert(id).then(|| Claim {
                set: set.clone(),
                id,
            })
        }
    }

    impl Drop for Claim {
        fn drop(&mut self) {
            let mut running = self.set.lock().unwrap_or_else(|e| e.into_inner());
            running.remove(&self.id);
        }
    }

    fn json_error(err: serde_json::Error) -> AppError {
        AppError::Db(DbError::Json(err))
    }

    /// One loaded item, with the edit of a proposal card.
    pub struct Loaded {
        pub id: i64,
        pub time: String,
        pub item: ItemView,
        pub edit: Option<PathEdit>,
    }

    /// The selected profile's thread, oldest first, with proposal ids and statuses and quiz
    /// answers filled in.
    pub async fn load(state: &AppState, sel: &Selected) -> Result<Vec<Loaded>, AppError> {
        let rows = state.db.load_thread(sel.id).await?;
        let current = sel.history.current().number;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let item: ItemView = serde_json::from_str(&row.body).map_err(json_error)?;
            items.push((row, item));
        }
        let answered: HashSet<i64> = items
            .iter()
            .filter_map(|(_, item)| match item {
                ItemView::QuizResult { quiz, .. } => Some(*quiz),
                _ => None,
            })
            .collect();
        // Messages with a successful reply, and messages with any reply.
        let replied: HashSet<i64> = items
            .iter()
            .filter_map(|(_, item)| match item {
                ItemView::Agent {
                    reply_to: Some(m), ..
                } => Some(*m),
                _ => None,
            })
            .collect();
        let any_reply: HashSet<i64> = items
            .iter()
            .filter_map(|(_, item)| item.reply_to())
            .collect();
        let running: HashSet<i64> = state
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Ok(items
            .into_iter()
            .map(|(row, mut item)| {
                let mut edit = None;
                match &mut item {
                    ItemView::Proposal(view) => {
                        if let Some(p) = &row.proposal {
                            view.id = p.id;
                            view.status = match p.decision {
                                None if p.base_version != current => {
                                    ProposalStatus::OutOfDate(current)
                                }
                                None => ProposalStatus::Pending,
                                Some(Decision::Accepted(n)) => ProposalStatus::Accepted(n),
                                Some(Decision::Rejected) => ProposalStatus::Rejected,
                                Some(Decision::Rechecked) => ProposalStatus::Rechecked,
                            };
                            edit = Some(p.edit.clone());
                        }
                    }
                    ItemView::Quiz { answered: a, .. } => *a = answered.contains(&row.id),
                    ItemView::User {
                        text,
                        command: None,
                        waiting,
                        ..
                    } => {
                        *waiting = !text.trim_start().starts_with('/')
                            && !any_reply.contains(&row.id)
                            && !running.contains(&row.id);
                    }
                    ItemView::Failure {
                        msg, answered: a, ..
                    } => *a = replied.contains(msg),
                    _ => {}
                }
                Loaded {
                    id: row.id,
                    time: row.created_at.get(11..16).unwrap_or("").to_string(),
                    item,
                    edit,
                }
            })
            .collect())
    }

    /// The thread as the panel shows it.
    pub fn view(items: Vec<Loaded>) -> Vec<ThreadItem> {
        items
            .into_iter()
            .map(|l| ThreadItem {
                id: l.id,
                time: l.time,
                item: l.item,
            })
            .collect()
    }

    /// One thread item as a `role: text` memory line (REQ-38).
    pub fn memory_line(item: &ItemView) -> String {
        match item {
            ItemView::User { text, .. } => format!("user: {text}"),
            ItemView::Agent { text, .. } | ItemView::Failure { text, .. } => {
                format!("tutor: {text}")
            }
            ItemView::ToolRows { rows, .. } => format!(
                "tools: {}",
                rows.iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            ItemView::Proposal(p) => format!("tutor proposal: {} ({:?})", p.title, p.status),
            ItemView::Quiz { question, .. } => format!("tutor quiz: {question}"),
            ItemView::QuizResult { correct, .. } => format!(
                "user answered the quiz: {}",
                if *correct { "right" } else { "wrong" }
            ),
            ItemView::Explain { title, .. } => format!("tutor explained: {title}"),
            ItemView::VersionEvent { to, .. } => format!("event: path v{to} created"),
        }
    }

    /// The edits rejected in this thread.
    pub fn rejected(items: &[Loaded]) -> Vec<PathEdit> {
        items
            .iter()
            .filter(|l| {
                matches!(&l.item, ItemView::Proposal(p) if p.status == ProposalStatus::Rejected)
            })
            .filter_map(|l| l.edit.clone())
            .collect()
    }

    /// Appends one item to the thread.
    pub async fn store(state: &AppState, id: ProfileId, item: &ItemView) -> Result<i64, AppError> {
        let body = serde_json::to_string(item).map_err(json_error)?;
        Ok(state.db.append_chat_item(id, item.kind(), &body).await?)
    }

    /// Appends a proposal card with its proposal.
    pub async fn store_proposal(
        state: &AppState,
        id: ProfileId,
        proposal: &Proposal,
    ) -> Result<i64, AppError> {
        let item = ItemView::Proposal(proposal.view.clone());
        let body = serde_json::to_string(&item).map_err(json_error)?;
        let new = NewProposal {
            edit: &proposal.edit,
            base_version: proposal.base,
            note: &proposal.note,
            source: proposal.source,
        };
        let (item_id, _) = state
            .db
            .append_proposal(id, item.kind(), &body, &new)
            .await?;
        Ok(item_id)
    }

    /// Stores a command's output in order.
    pub async fn store_outs(
        state: &AppState,
        id: ProfileId,
        outs: Vec<Out>,
    ) -> Result<(), AppError> {
        for out in outs {
            match out {
                Out::Item(item) => store(state, id, &item).await?,
                Out::Proposal(p) => store_proposal(state, id, &p).await?,
            };
        }
        Ok(())
    }

    /// The step position and chip for a posted `step:<key>` context, when the step is on the
    /// current path.
    pub fn context_chip(sel: &Selected, value: &str) -> Option<(usize, ContextChip)> {
        let key = value.trim().strip_prefix("step:")?;
        let steps = &sel.history.current().steps;
        let i = steps.iter().position(|s| s.key.as_str() == key)?;
        Some((i + 1, chip(i + 1, &steps[i])))
    }

    /// The chip for step `n`.
    pub fn chip(n: usize, step: &crate::path::Step) -> ContextChip {
        ContextChip {
            value: format!("step:{}", step.key),
            label: format!("Step {n}"),
            title: step.title.clone(),
        }
    }

    /// The tutor context with the evidence log.
    pub async fn tutor_ctx(state: &AppState, sel: &Selected) -> Result<TutorContext, AppError> {
        Ok(tutor_context(
            state,
            sel,
            state.db.load_evidence(sel.id).await?,
        ))
    }

    /// What `send` did.
    pub enum Sent {
        /// Answered (a command, or a turn run in the request).
        Done,
        /// Stored; the reply streams from `/chat/stream/{id}`.
        Stream(i64),
        /// Not sent; the flash code.
        Code(&'static str),
    }

    /// Stores a message and answers it: a slash command at once, a question with a turn
    /// (or, with `stream`, later over SSE).
    pub async fn send(
        state: &AppState,
        sel: &Selected,
        text: &str,
        context: &str,
        stream: bool,
    ) -> Result<Sent, AppError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Sent::Code("empty"));
        }
        if text.chars().count() > super::MESSAGE_MAX {
            return Ok(Sent::Code("long"));
        }
        let chip = context_chip(sel, context);
        let parsed = Command::parse(text);
        let command = match &parsed {
            Some(Ok(c)) => Some(c.name().to_string()),
            Some(Err(_)) => text.split_whitespace().next().map(str::to_string),
            None => None,
        };
        let msg = store(
            state,
            sel.id,
            &ItemView::User {
                text: text.to_string(),
                context: chip.as_ref().map(|(_, c)| c.clone()),
                command,
                waiting: false,
            },
        )
        .await?;
        let n = chip.map(|(n, _)| n);
        match parsed {
            Some(Ok(Command::Retry)) => retry_last(state, sel).await?,
            Some(Ok(command)) => {
                let ctx = tutor_ctx(state, sel).await?;
                store_outs(state, sel.id, chat::run(&ctx, n, &command)).await?;
            }
            Some(Err(usage)) => {
                let answer = chat::graph_answer(usage.message(), Vec::new(), Vec::new());
                store(state, sel.id, &answer).await?;
            }
            None if stream => return Ok(Sent::Stream(msg)),
            None => {
                answer(state, sel, msg).await?;
            }
        }
        Ok(Sent::Done)
    }

    /// The turn for the user message `msg`, or `None` when it is not one of this profile's
    /// messages.
    pub async fn prepare(
        state: &AppState,
        sel: &Selected,
        items: &[Loaded],
        msg: i64,
    ) -> Result<Option<(TutorContext, ChatTurn)>, AppError> {
        let Some(at) = items.iter().position(|l| l.id == msg) else {
            return Ok(None);
        };
        let ItemView::User { text, context, .. } = &items[at].item else {
            return Ok(None);
        };
        let turn = ChatTurn {
            text: text.clone(),
            context: context
                .as_ref()
                .and_then(|c| context_chip(sel, &c.value))
                .map(|(n, _)| n),
            memory: items[..at].iter().map(|l| memory_line(&l.item)).collect(),
            rejected: rejected(items),
        };
        Ok(Some((tutor_ctx(state, sel).await?, turn)))
    }

    /// Runs the turn for `msg` in this request and stores its reply.
    pub async fn answer(state: &AppState, sel: &Selected, msg: i64) -> Result<bool, AppError> {
        let Some(_claim) = Claim::take(&state.running, msg) else {
            return Ok(false);
        };
        let items = load(state, sel).await?;
        if !needs_answer(&items, msg) {
            return Ok(false);
        }
        let Some((ctx, turn)) = prepare(state, sel, &items, msg).await? else {
            return Ok(false);
        };
        let reply = state.tutor.chat(&ctx, &turn, None).await;
        store_reply(state, &ctx, msg, &reply).await?;
        Ok(true)
    }

    /// `/retry`: runs the last failed turn again.
    async fn retry_last(state: &AppState, sel: &Selected) -> Result<(), AppError> {
        let items = load(state, sel).await?;
        let failed = items.iter().rev().find_map(|l| match &l.item {
            ItemView::Failure { msg, .. } if needs_answer(&items, *msg) => Some(*msg),
            _ => None,
        });
        match failed {
            Some(msg) => {
                answer(state, sel, msg).await?;
            }
            None => {
                let answer = chat::graph_answer(
                    "There is no failed agent turn to retry.".to_string(),
                    Vec::new(),
                    Vec::new(),
                );
                store(state, sel.id, &answer).await?;
            }
        }
        Ok(())
    }

    /// Stores a turn's reply: its tool rows, the answer (or the failure with Retry), and the
    /// proposal card when the reply carries a valid edit. Returns the last item id.
    pub async fn store_reply(
        state: &AppState,
        ctx: &TutorContext,
        msg: i64,
        reply: &ChatReply,
    ) -> Result<i64, AppError> {
        let id = ctx.profile_id;
        if !reply.tools.is_empty() {
            let rows = ItemView::ToolRows {
                rows: reply.tools.clone(),
                source: reply.source,
                ms: reply.ms,
                reply_to: Some(msg),
            };
            store(state, id, &rows).await?;
        }
        let cites = chat::cite_chips(&reply.cites);
        let item = match reply.notice {
            Some(notice) => ItemView::Failure {
                text: reply.text.clone(),
                cites,
                notice,
                msg,
                answered: false,
            },
            None => ItemView::Agent {
                text: reply.text.clone(),
                cites,
                source: reply.source,
                notice: None,
                follow_ups: reply
                    .declined
                    .map(|d| chat::scope_suggestions(d.step))
                    .unwrap_or_default(),
                reply_to: Some(msg),
                declined: reply.declined.is_some(),
            },
        };
        let mut last = store(state, id, &item).await?;
        if let Some((edit, note)) = &reply.proposal
            && let Ok(proposal) = chat::propose(ctx, edit.clone(), Some(note.clone()))
        {
            last = store_proposal(state, id, &proposal).await?;
        }
        Ok(last)
    }

    /// The latest answer to the user message `msg`: an agent or graph answer, or a failure.
    fn latest_reply(items: &[Loaded], msg: i64) -> Option<&ItemView> {
        items.iter().rev().map(|l| &l.item).find(|item| match item {
            ItemView::Agent { reply_to, .. } => *reply_to == Some(msg),
            ItemView::Failure { msg: m, .. } => *m == msg,
            _ => false,
        })
    }

    /// Whether `msg` is a plain-text (not slash-command) user message whose latest reply is
    /// missing or a failure: the only messages a turn, a stream or Retry may run for.
    pub fn needs_answer(items: &[Loaded], msg: i64) -> bool {
        let plain = items.iter().any(|l| {
            l.id == msg
                && matches!(&l.item, ItemView::User { text, command: None, .. }
                    if !text.trim_start().starts_with('/'))
        });
        plain
            && matches!(
                latest_reply(items, msg),
                None | Some(ItemView::Failure { .. })
            )
    }

    /// The version event for the path version `n`, created from version `n - 1`.
    async fn version_event(state: &AppState, sel: &Selected, n: u32) -> Result<ItemView, AppError> {
        let history = reload_history(state, sel.id).await?;
        let (Some(a), Some(b)) = (history.get(n.saturating_sub(1)), history.get(n)) else {
            return Err(AppError::Request(format!("path version {n} vanished")));
        };
        let d = diff(a, b);
        let log: Vec<Evidence> = state
            .db
            .load_evidence(sel.id)
            .await?
            .into_iter()
            .map(|a| a.evidence)
            .collect();
        let done_a = derive_states(a, &sel.profile, &log);
        let carried = d
            .entries
            .iter()
            .filter(|e| {
                e.change == Change::Kept
                    && done_a
                        .iter()
                        .any(|p| p.key == e.key && p.state == StepState::Done)
            })
            .count();
        Ok(ItemView::VersionEvent {
            from: a.number,
            to: b.number,
            kept: d.count(Change::Kept),
            inserted: d.count(Change::Inserted),
            dropped: d.count(Change::Dropped),
            carried,
        })
    }

    /// The outcome of a proposal post: the redirect's flash parameter.
    pub enum Decided {
        Created(u32),
        Done,
        Code(&'static str),
    }

    /// The selected profile's pending proposal `id`, or why it cannot be decided.
    async fn pending_proposal(
        state: &AppState,
        sel: &Selected,
        id: &str,
    ) -> Result<Result<crate::db::StoredProposal, &'static str>, AppError> {
        let Ok(id) = id.trim().parse::<i64>() else {
            return Ok(Err("invalid"));
        };
        match state.db.proposal(id).await? {
            Some(p) if p.profile_id == sel.id && p.decision.is_none() => Ok(Ok(p)),
            _ => Ok(Err("invalid")),
        }
    }

    /// Accept: appends one path version (INV-1, INV-7), records the decision and adds the
    /// version event to the thread. Under the claim the proposal is read again and the
    /// history reloaded, so it applies only to the exact version it was dry-run on; a version
    /// number taken meanwhile means the path moved on (`stale`), never a re-applied edit.
    pub async fn accept(state: &AppState, sel: Selected, id: &str) -> Result<Decided, AppError> {
        let p = match pending_proposal(state, &sel, id).await? {
            Ok(p) => p,
            Err(code) => return Ok(Decided::Code(code)),
        };
        let Some(_claim) = Claim::take(&state.running, -p.id) else {
            return Ok(Decided::Code("invalid"));
        };
        let p = match pending_proposal(state, &sel, id).await? {
            Ok(p) => p,
            Err(code) => return Ok(Decided::Code(code)),
        };
        let Some((mut profile, mut history)) = state.db.load_profile(&state.graph, sel.id).await?
        else {
            return Ok(Decided::Code("invalid"));
        };
        if p.base_version != history.current().number {
            return Ok(Decided::Code("stale"));
        }
        if let PathEdit::ChangeGoal(goal) = &p.edit {
            profile.goal = goal.clone();
        }
        let version = match history.apply(&state.graph, &profile, &p.edit) {
            Ok(version) => version.clone(),
            Err(_) => return Ok(Decided::Code("stale")),
        };
        let n = version.number;
        let stored = match &p.edit {
            PathEdit::ChangeGoal(_) => {
                state
                    .db
                    .save_profile(sel.id, &profile, Some(&version))
                    .await
            }
            _ => state.db.append_version(sel.id, &version).await,
        };
        match stored {
            Ok(()) => {}
            Err(err) if is_unique_violation(&err) => return Ok(Decided::Code("stale")),
            Err(err) => return Err(err.into()),
        }
        state
            .db
            .append_decision(p.id, Decision::Accepted(n))
            .await?;
        let event = version_event(state, &sel, n).await?;
        store(state, sel.id, &event).await?;
        Ok(Decided::Created(n))
    }

    /// Reject: records the decision; the path is unchanged.
    pub async fn reject(state: &AppState, sel: &Selected, id: &str) -> Result<Decided, AppError> {
        let p = match pending_proposal(state, sel, id).await? {
            Ok(p) => p,
            Err(code) => return Ok(Decided::Code(code)),
        };
        // The same claim as Accept, so one decision wins and is read again under it.
        let Some(_claim) = Claim::take(&state.running, -p.id) else {
            return Ok(Decided::Code("invalid"));
        };
        match pending_proposal(state, sel, id).await? {
            Ok(p) => {
                state.db.append_decision(p.id, Decision::Rejected).await?;
                Ok(Decided::Done)
            }
            Err(code) => Ok(Decided::Code(code)),
        }
    }

    /// Re-check an out-of-date proposal: a fresh card on the current version, or a graph
    /// answer saying why the edit no longer applies.
    pub async fn recheck(state: &AppState, sel: &Selected, id: &str) -> Result<Decided, AppError> {
        let p = match pending_proposal(state, sel, id).await? {
            Ok(p) => p,
            Err(code) => return Ok(Decided::Code(code)),
        };
        let Some(_claim) = Claim::take(&state.running, -p.id) else {
            return Ok(Decided::Code("invalid"));
        };
        let p = match pending_proposal(state, sel, id).await? {
            Ok(p) => p,
            Err(code) => return Ok(Decided::Code(code)),
        };
        let current = sel.history.current().number;
        if p.base_version == current {
            return Ok(Decided::Code("invalid"));
        }
        let ctx = tutor_ctx(state, sel).await?;
        let note = (p.source == Source::Agent).then(|| p.note.clone());
        match chat::propose(&ctx, p.edit.clone(), note) {
            Ok(fresh) => {
                store_proposal(state, sel.id, &fresh).await?;
                state.db.append_decision(p.id, Decision::Rechecked).await?;
            }
            Err(why) => {
                let answer = chat::graph_answer(
                    format!("This change no longer applies to path v{current}: {why}."),
                    Vec::new(),
                    Vec::new(),
                );
                store(state, sel.id, &answer).await?;
            }
        }
        Ok(Decided::Done)
    }

    /// Grades a quiz answer from the graph (INV-2), logs it as evidence like a check answer,
    /// and adds the result, plus a removal proposal or help after `/skip` (REQ-40).
    pub async fn answer_quiz(
        state: &AppState,
        sel: &Selected,
        item: &str,
        choice: &str,
    ) -> Result<Decided, AppError> {
        let Ok(item) = item.trim().parse::<i64>() else {
            return Ok(Decided::Code("invalid"));
        };
        // Claimed by its chat item id: item ids are unique across messages and quizzes, and
        // proposals claim negative ids, so no key collides. `answered` is read under it.
        let Some(_claim) = Claim::take(&state.running, item) else {
            return Ok(Decided::Code("invalid"));
        };
        let items = load(state, sel).await?;
        let Some(ItemView::Quiz {
            key,
            skip,
            answered: false,
            ..
        }) = items.iter().find(|l| l.id == item).map(|l| l.item.clone())
        else {
            return Ok(Decided::Code("invalid"));
        };
        let current = sel.history.current();
        let Some(index) = current.steps.iter().position(|s| s.key.as_str() == key) else {
            return Ok(Decided::Code("invalid"));
        };
        let step = &current.steps[index];
        let options = crate::agent::check(step).options.len();
        let Some(choice) = choice.trim().parse::<usize>().ok().filter(|c| *c < options) else {
            return Ok(Decided::Code("invalid"));
        };
        let grade = crate::agent::OfflineTutor::grade_now(step, choice);
        let answer = Answer {
            id: 0,
            evidence: Evidence {
                version: current.number,
                step: step.key.clone(),
                outcome: grade.outcome,
            },
            choice: u32::try_from(choice).ok(),
            note: None,
            feedback: Some(grade.feedback),
            source: Some(grade.source),
        };
        state.db.append_evidence(sel.id, &answer).await?;
        let ctx = tutor_ctx(state, sel).await?;
        let (_, outs) = chat::grade_quiz(&ctx, item, index + 1, step, choice, skip);
        store_outs(state, sel.id, outs).await?;
        Ok(Decided::Done)
    }

    /// Retry: runs the turn for one of this profile's user messages again.
    pub async fn retry(state: &AppState, sel: &Selected, msg: &str) -> Result<Decided, AppError> {
        let Ok(msg) = msg.trim().parse::<i64>() else {
            return Ok(Decided::Code("invalid"));
        };
        if answer(state, sel, msg).await? {
            Ok(Decided::Done)
        } else {
            Ok(Decided::Code("invalid"))
        }
    }

    /// The panel's view: the thread, the context chip, the composer pre-fill and whether the
    /// Sheet starts open. `step` is a 1-based position on the current path; `tutor` is the
    /// entry action (`ask`, `skip`, `explain`, `quiz`, `why`, `open`); `say` pre-fills text.
    pub async fn thread_view(
        state: &AppState,
        sel: &Selected,
        step: Option<String>,
        tutor: Option<String>,
        say: Option<String>,
    ) -> Result<super::ThreadView, AppError> {
        use super::{FollowUp, ThreadView};
        let items = view(load(state, sel).await?);
        let ctx = tutor_ctx(state, sel).await?;
        let steps = &sel.history.current().steps;
        let asked = step
            .as_deref()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|n| (1..=steps.len()).contains(n));
        let n = asked.or_else(|| chat::next_position(&ctx));
        let context = n.and_then(|n| steps.get(n - 1).map(|s| chip(n, s)));
        let mut prefill = match (asked, tutor.as_deref()) {
            (Some(n), Some("skip")) => format!("/skip {n}"),
            (Some(n), Some("explain")) => format!("/explain {n}"),
            (Some(n), Some("quiz")) => format!("/quiz {n}"),
            (Some(n), Some("why")) => format!("Why is step {n} on my path?"),
            _ => String::new(),
        };
        if let Some(say) = say.filter(|s| !s.trim().is_empty()) {
            prefill = say.chars().take(super::MESSAGE_MAX).collect();
        }
        // After a send with JavaScript on the URL keeps its entry action; do not offer the
        // same text again.
        let last_user = items.iter().rev().find_map(|i| match &i.item {
            ItemView::User { text, .. } => Some(text.trim().to_string()),
            _ => None,
        });
        if last_user.as_deref() == Some(prefill.trim()) && !prefill.is_empty() {
            prefill.clear();
        }
        let starters = match n {
            Some(n) if items.is_empty() => vec![
                FollowUp {
                    label: format!("Explain step {n} in my terms"),
                    href: format!("?step={n}&tutor=explain"),
                },
                FollowUp {
                    label: format!("Quiz me on step {n}"),
                    href: format!("?step={n}&tutor=quiz"),
                },
                FollowUp {
                    label: "I already know this".to_string(),
                    href: format!("?step={n}&tutor=skip"),
                },
                FollowUp {
                    label: "Why is this step on my path?".to_string(),
                    href: format!("?step={n}&tutor=why"),
                },
            ],
            _ => Vec::new(),
        };
        Ok(ThreadView {
            items,
            agent_on: state.agent_on,
            agent_offline: state.tutor.status() == crate::agent::AgentStatus::Offline,
            agent_backend: state.agent_backend.clone(),
            context,
            prefill,
            open: tutor.is_some(),
            starters,
        })
    }

    /// Splits a reply into `token` chunks of a few words; joined, they give the text back.
    pub fn chunks(text: &str) -> Vec<String> {
        let words: Vec<&str> = text.split(' ').collect();
        let count = words.len().div_ceil(TOKEN_WORDS);
        words
            .chunks(TOKEN_WORDS)
            .enumerate()
            .map(|(i, chunk)| {
                let mut part = chunk.join(" ");
                if i + 1 < count {
                    part.push(' ');
                }
                part
            })
            .collect()
    }

    fn event(name: &str, data: &str) -> Event {
        Event::default().event(name).data(data)
    }

    /// `GET /chat/stream/{msg}`: streams the reply to a stored, unanswered user message as
    /// `tool`, `token`, `error` and `done` events (decision D4). Always 200; anything else
    /// (another profile's message, an answered one, a bad id) gets `done` only.
    pub async fn stream_reply(
        State(state): State<AppState>,
        jar: CookieJar,
        Path(msg): Path<String>,
    ) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
        tokio::spawn(async move {
            let last = match run_stream(&state, &jar, &msg, &tx).await {
                Ok(last) => last,
                Err(err) => {
                    eprintln!("skillpath: internal error: {err}");
                    let _ = tx.send(event(
                        "error",
                        "Something went wrong on the server. Your message is kept. Try again.",
                    ));
                    None
                }
            };
            let done = serde_json::json!({ "item": last }).to_string();
            let _ = tx.send(event("done", &done));
        });
        let body = stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|e| (Ok::<_, Infallible>(e), rx))
        });
        Sse::new(body).keep_alive(KeepAlive::default())
    }

    async fn run_stream(
        state: &AppState,
        jar: &CookieJar,
        msg: &str,
        tx: &tokio::sync::mpsc::UnboundedSender<Event>,
    ) -> Result<Option<i64>, AppError> {
        let Ok(msg) = msg.trim().parse::<i64>() else {
            return Ok(None);
        };
        let sel = selected_from(state, jar).await?;
        let Some(_claim) = Claim::take(&state.running, msg) else {
            return Ok(None);
        };
        let items = load(state, &sel).await?;
        if !needs_answer(&items, msg) {
            return Ok(None);
        }
        let Some((ctx, turn)) = prepare(state, &sel, &items, msg).await? else {
            return Ok(None);
        };
        let (events, mut rows) = tokio::sync::mpsc::unbounded_channel::<ChatEvent>();
        let tutor = state.tutor.clone();
        let run = async move {
            let reply = tutor.chat(&ctx, &turn, Some(&events)).await;
            drop(events);
            (reply, ctx)
        };
        let forward = async {
            while let Some(ChatEvent::Tool(row)) = rows.recv().await {
                let data = serde_json::to_string::<ToolRow>(&row).unwrap_or_default();
                let _ = tx.send(event("tool", &data));
            }
        };
        let ((reply, ctx), ()) = tokio::join!(run, forward);
        for chunk in chunks(&reply.text) {
            let _ = tx.send(event("token", &chunk));
            tokio::time::sleep(TOKEN_PAUSE).await;
        }
        if let Some(notice) = reply.notice {
            let _ = tx.send(event("error", &notice.message()));
        }
        let last = store_reply(state, &ctx, msg, &reply).await?;
        Ok(Some(last))
    }
}

/// Ends a chat post: redirect to `next` with the outcome's flash parameter.
#[cfg(feature = "ssr")]
fn finish_chat(
    result: Result<server::Decided, super::server::AppError>,
    next: &str,
) -> Result<(), ServerFnError> {
    let extra = match result {
        Ok(server::Decided::Created(n)) => vec![("created", n.to_string())],
        Ok(server::Decided::Done) => Vec::new(),
        Ok(server::Decided::Code(code)) => vec![("chat", code.to_string())],
        Err(err) => {
            eprintln!("skillpath: internal error: {err}");
            vec![("chat", "server".to_string())]
        }
    };
    leptos_axum::redirect(&back_to(next, &extra));
    Ok(())
}

/// The Tutor panel's data for the selected profile.
#[leptos::server(prefix = "/api", endpoint = "chat_thread")]
pub async fn chat_thread(
    #[server(default)] step: Option<String>,
    #[server(default)] tutor: Option<String>,
    #[server(default)] say: Option<String>,
) -> Result<ThreadView, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::thread_view(&state, &sel, step, tutor, say).await
    }
    .await
    .map_err(internal)
}

/// Sends a message. A slash command is answered at once. A question runs one Tutor turn in
/// this request (`stream=0`, the plain-form path) or is left for `/chat/stream/{id}`
/// (`stream=1`, set by the hydrated composer), returning the message id.
#[leptos::server(prefix = "/api", endpoint = "send_message")]
pub async fn send_message(
    #[server(default)] text: String,
    #[server(default)] context: String,
    #[server(default)] next: String,
    #[server(default)] stream: String,
) -> Result<Option<i64>, ServerFnError> {
    use super::server::{selected, state};
    let streaming = stream == "1";
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::send(&state, &sel, &text, &context, streaming).await
    }
    .await;
    let decided = match result {
        Ok(server::Sent::Stream(id)) => return Ok(Some(id)),
        Ok(server::Sent::Done) if streaming => return Ok(None),
        Ok(server::Sent::Done) => Ok(server::Decided::Done),
        Ok(server::Sent::Code(code)) => Ok(server::Decided::Code(code)),
        Err(err) => Err(err),
    };
    finish_chat(decided, &next)?;
    Ok(None)
}

/// Accepts a pending proposal: one new path version (INV-1, INV-7).
#[leptos::server(prefix = "/api", endpoint = "accept_proposal")]
pub async fn accept_proposal(
    #[server(default)] id: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::accept(&state, sel, &id).await
    }
    .await;
    finish_chat(result, &next)
}

/// Rejects a pending proposal; the path is unchanged.
#[leptos::server(prefix = "/api", endpoint = "reject_proposal")]
pub async fn reject_proposal(
    #[server(default)] id: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::reject(&state, &sel, &id).await
    }
    .await;
    finish_chat(result, &next)
}

/// Re-checks an out-of-date proposal against the current path version.
#[leptos::server(prefix = "/api", endpoint = "recheck_proposal")]
pub async fn recheck_proposal(
    #[server(default)] id: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::recheck(&state, &sel, &id).await
    }
    .await;
    finish_chat(result, &next)
}

/// Answers a quiz item, graded from the transfer table.
#[leptos::server(prefix = "/api", endpoint = "answer_quiz")]
pub async fn answer_quiz(
    #[server(default)] item: String,
    #[server(default)] choice: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::answer_quiz(&state, &sel, &item, &choice).await
    }
    .await;
    finish_chat(result, &next)
}

/// Runs a failed turn again.
#[leptos::server(prefix = "/api", endpoint = "retry_message")]
pub async fn retry_message(
    #[server(default)] msg: String,
    #[server(default)] next: String,
) -> Result<(), ServerFnError> {
    use super::server::{selected, state};
    let result = async {
        let state = state()?;
        let sel = selected(&state).await?;
        server::retry(&state, &sel, &msg).await
    }
    .await;
    finish_chat(result, &next)
}

/// The command palette's rows for `q`.
#[leptos::server(prefix = "/api", endpoint = "palette_results")]
pub async fn palette_results(#[server(default)] q: String) -> Result<PaletteData, ServerFnError> {
    use super::server::{internal, selected, state};
    async {
        let state = state()?;
        let sel = selected(&state).await?;
        let ctx = server::tutor_ctx(&state, &sel).await?;
        Ok(crate::chat::palette(&ctx, &q, state.agent_on))
    }
    .await
    .map_err(internal)
}

/// The reply being streamed: tool rows and text so far, and the failure notice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Live {
    pub tools: Vec<ToolRow>,
    pub text: String,
    pub error: Option<String>,
}

/// Shared by both Tutor panels on a page: the reply in flight and a counter that refetches
/// the thread when a stream ends. One stream at a time.
#[derive(Clone, Copy)]
pub struct ChatStream {
    pub live: RwSignal<Option<Live>>,
    pub bump: RwSignal<usize>,
}

impl ChatStream {
    pub fn new() -> ChatStream {
        ChatStream {
            live: RwSignal::new(None),
            bump: RwSignal::new(0),
        }
    }

    /// Refetches the thread and clears the reply in flight.
    pub fn finish(&self) {
        self.live.set(None);
        self.bump.update(|n| *n += 1);
    }
}

impl Default for ChatStream {
    fn default() -> ChatStream {
        ChatStream::new()
    }
}

/// Opens `EventSource("/chat/stream/{id}")` and feeds `live` until `done`.
#[cfg(feature = "hydrate")]
pub fn open_stream(id: i64, stream: ChatStream) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    let Ok(source) = web_sys::EventSource::new(&format!("/chat/stream/{id}")) else {
        stream.finish();
        return;
    };
    stream.live.set(Some(Live::default()));
    let data = |e: &web_sys::Event| {
        e.dyn_ref::<web_sys::MessageEvent>()
            .and_then(|m| m.data().as_string())
    };
    let on_tool = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Some(row) = data(&e).and_then(|d| serde_json::from_str::<ToolRow>(&d).ok()) {
            stream.live.update(|l| {
                if let Some(l) = l {
                    l.tools.push(row);
                }
            });
        }
    });
    let on_token = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Some(chunk) = data(&e) {
            stream.live.update(|l| {
                if let Some(l) = l {
                    l.text.push_str(&chunk);
                }
            });
        }
    });
    let closer = source.clone();
    let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        match data(&e) {
            // The server's `error` event: the fixed notice copy.
            Some(message) => stream.live.update(|l| {
                if let Some(l) = l {
                    l.error = Some(message);
                }
            }),
            // The connection failed: stop, and show what was stored.
            None => {
                closer.close();
                stream.finish();
            }
        }
    });
    let closer = source.clone();
    let on_done = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
        closer.close();
        stream.finish();
    });
    for (name, callback) in [
        ("tool", &on_tool),
        ("token", &on_token),
        ("error", &on_error),
        ("done", &on_done),
    ] {
        let _ = source.add_event_listener_with_callback(name, callback.as_ref().unchecked_ref());
    }
    // The listeners live as long as the page; one small leak per message.
    on_tool.forget();
    on_token.forget();
    on_error.forget();
    on_done.forget();
}

/// The current location as a `next` value.
fn here() -> impl Fn() -> String + Copy {
    let location = use_location();
    move || {
        let search = location.search.get();
        let search = search.trim_start_matches('?');
        if search.is_empty() {
            location.pathname.get()
        } else {
            format!("{}?{search}", location.pathname.get())
        }
    }
}

const LINK: &str = "inline-flex max-lg:min-h-11 items-center rounded-sm font-medium text-primary underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
const CHIP_LINK: &str = "inline-flex max-lg:min-h-11 items-center rounded-full border px-2.5 py-0.5 text-xs hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// The Tutor panel: header, thread, the reply in flight and the composer. `docked` is the
/// right column at `xl`; the other instance lives in the Sheet below `xl`.
#[component]
pub fn TutorPanel(thread: ThreadView, flash: Option<Flash>, docked: bool) -> impl IntoView {
    let ThreadView {
        items,
        agent_on,
        agent_offline,
        agent_backend,
        context,
        prefill,
        open: _,
        starters,
    } = thread;
    let stream = expect_context::<ChatStream>();
    let empty = items.is_empty();
    let title = context.as_ref().map(|c| c.title.clone());
    let items = items
        .into_iter()
        .map(|i| view! { <ItemRow item=i/> })
        .collect_view();
    let mode = if agent_offline {
        "Agent offline".to_string()
    } else if agent_on {
        super::agent_online(agent_backend.as_deref())
    } else {
        "Offline mode".to_string()
    };
    view! {
        <div class="flex h-full min-h-0 flex-col" data-slot="tutor-panel">
            <div class="flex h-14 shrink-0 items-center gap-2 border-b px-4">
                <Icon name="chat"/>
                <h2 class="text-sm font-semibold">"Tutor"</h2>
                <span class="ml-auto text-xs text-muted-foreground">{mode}</span>
            </div>
            <div class="flex min-h-0 flex-1 flex-col-reverse overflow-y-auto">
                <div class="space-y-3 p-4">
                    {flash.map(|f| view! { <Alert variant=f.variant>{f.message}</Alert> })}
                    {(!agent_on)
                        .then(|| {
                            view! {
                                <Alert variant="info">
                                    <p class="font-medium">"Offline mode"</p>
                                    <p class="mt-1 text-xs">
                                        "Answers, quizzes and proposals come from the skill graph. Slash commands all work."
                                    </p>
                                </Alert>
                            }
                        })}
                    {empty
                        .then(|| {
                            let starters = starters
                                .into_iter()
                                .map(|s| view! { <a href=s.href class=CHIP_LINK>{s.label}</a> })
                                .collect_view();
                            view! {
                                <div class="space-y-2 rounded-lg border border-dashed p-3 text-sm" data-slot="tutor-empty">
                                    <p class="font-medium">
                                        {match title {
                                            Some(t) => format!("Ask about {t}"),
                                            None => "Ask about your path".to_string(),
                                        }}
                                    </p>
                                    <p class="text-xs text-muted-foreground">"Changes only apply when you accept them."</p>
                                    <div class="flex flex-wrap gap-1.5">{starters}</div>
                                </div>
                            }
                        })}
                    <ol class="space-y-3" aria-label="Tutor thread">{items}</ol>
                    {move || stream.live.get().map(|live| view! { <LiveReply live=live/> })}
                </div>
            </div>
            <Composer context=context prefill=prefill agent_on=agent_on docked=docked/>
        </div>
    }
    .into_any()
}

/// The reply in flight: tool rows and text so far.
#[component]
fn LiveReply(live: Live) -> impl IntoView {
    let Live { tools, text, error } = live;
    view! {
        <div class="space-y-2" aria-live="polite" data-slot="tutor-live">
            {(!tools.is_empty()).then(|| view! { <ToolList rows=tools/> })}
            <p class="text-sm">
                {if text.is_empty() { "Thinking...".to_string() } else { text }}
            </p>
            {error.map(|e| view! { <Alert variant="warning">{e}</Alert> })}
        </div>
    }
    .into_any()
}

fn source_name(source: Source) -> &'static str {
    source.as_str()
}

/// One thread item.
#[component]
fn ItemRow(item: ThreadItem) -> impl IntoView {
    let ThreadItem { id, time, item } = item;
    let body = match item {
        ItemView::User {
            text,
            context,
            command,
            waiting,
        } => view! {
            <div class="ml-8 space-y-1">
                <div class="flex min-w-0 flex-wrap items-center justify-end gap-1.5 text-[11px] text-muted-foreground">
                    {context.map(|c| view! { <ContextTag chip=c/> })}
                    {command.map(|c| view! { <span class="font-mono">{c}</span> })}
                    <span>{time}</span>
                </div>
                <p class="whitespace-pre-wrap break-words rounded-lg bg-primary px-3 py-2 text-sm text-primary-foreground">
                    {text}
                </p>
                {waiting.then(|| view! { <NoReply msg=id/> })}
            </div>
        }
        .into_any(),
        ItemView::Agent {
            source,
            notice,
            follow_ups,
            declined: true,
            ..
        } => view! {
            <div class="space-y-1.5" data-slot="out-of-scope">
                <div class="flex items-center gap-2 text-[11px] text-muted-foreground">
                    <span class="font-medium text-foreground">"Tutor"</span>
                    <SourceBadge name=source_name(source)/>
                    <span>{time}</span>
                </div>
                <Alert variant="info">
                    <p class="font-medium">{super::SCOPE_NOTICE}</p>
                    <p class="mt-1 text-xs">"Try one of these instead:"</p>
                </Alert>
                {notice.map(|n| view! { <Alert variant="warning">{n.message()}</Alert> })}
                <FollowUps links=follow_ups/>
            </div>
        }
        .into_any(),
        ItemView::Agent {
            text,
            cites,
            source,
            notice,
            follow_ups,
            ..
        } => view! {
            <div class="space-y-1.5">
                <div class="flex items-center gap-2 text-[11px] text-muted-foreground">
                    <span class="font-medium text-foreground">"Tutor"</span>
                    <SourceBadge name=source_name(source)/>
                    <span>{time}</span>
                </div>
                <p class="whitespace-pre-wrap break-words text-sm">{crate::ui::inline_code(text)}</p>
                <Cites cites=cites/>
                {notice.map(|n| view! { <Alert variant="warning">{n.message()}</Alert> })}
                <FollowUps links=follow_ups/>
            </div>
        }
        .into_any(),
        ItemView::ToolRows { rows, source, ms, .. } => view! {
            <div class="space-y-1">
                <p class="text-[11px] text-muted-foreground">
                    {format!("{} tool calls, {ms} ms, ", rows.len())}
                    <SourceBadge name=source_name(source)/>
                </p>
                <ToolList rows=rows/>
            </div>
        }
        .into_any(),
        ItemView::Proposal(p) => view! { <ProposalCard p=p/> }.into_any(),
        ItemView::Quiz {
            n,
            title,
            intro,
            question,
            options,
            answered,
            ..
        } => view! { <QuizCard id=id n=n title=title intro=intro question=question options=options answered=answered/> }
            .into_any(),
        ItemView::QuizResult {
            correct,
            choice,
            feedback,
            ..
        } => view! {
            <div class="space-y-1 rounded-lg border p-3 text-sm" data-slot="quiz-result">
                <div class="flex items-center gap-2">
                    <span class=if correct { "font-medium text-success" } else { "font-medium text-warning" }>
                        {if correct { "Right" } else { "Not quite" }}
                    </span>
                    <SourceBadge name="graph"/>
                </div>
                <p class="text-xs text-muted-foreground">{format!("Your answer: {choice}")}</p>
                <p>{crate::ui::inline_code(feedback)}</p>
            </div>
        }
        .into_any(),
        ItemView::Explain {
            n,
            title,
            difference,
            anchor,
            ts,
            rust,
        } => view! {
            <div class="space-y-2 rounded-lg border p-3" data-slot="explain">
                <div class="flex flex-wrap items-center gap-2">
                    <span class="text-sm font-medium">{format!("Step {n}: {title}")}</span>
                    <SourceBadge name="graph"/>
                </div>
                <p class="text-sm">{crate::ui::inline_code(difference)}</p>
                {anchor.map(|a| view! { <p class="text-xs text-muted-foreground">{format!("Like {a} in TypeScript.")}</p> })}
                <div class="grid gap-2">
                    {ts.map(|code| view! { <CodeBlock label="TypeScript".to_string() code=code/> })}
                    {rust.map(|code| view! { <CodeBlock label="Rust".to_string() code=code/> })}
                </div>
            </div>
        }
        .into_any(),
        ItemView::VersionEvent {
            from,
            to,
            kept,
            inserted,
            dropped,
            carried,
        } => view! {
            <div class="flex flex-wrap items-center gap-2 rounded-md bg-muted px-3 py-2 text-xs" data-slot="version-event">
                <Icon name="versions" class="size-3.5"/>
                <a href=format!("/path/versions?from={from}&to={to}") class=LINK>
                    {format!(
                        "Path v{to} created · {kept} kept, {inserted} inserted, {dropped} dropped · {carried} done carried over",
                    )}
                </a>
            </div>
        }
        .into_any(),
        ItemView::Failure {
            text,
            cites,
            notice,
            msg,
            answered,
        } => view! { <FailureCard text=text cites=cites notice=notice msg=msg answered=answered time=time/> }
            .into_any(),
    };
    view! { <li class="list-none">{body}</li> }
}

/// A step context chip that truncates in the narrow panel instead of widening it.
#[component]
fn ContextTag(chip: ContextChip) -> impl IntoView {
    let text = format!("{} {}", chip.label, chip.title);
    let title = text.clone();
    view! {
        <span
            class="min-w-0 truncate rounded-sm border border-dashed px-1.5 font-mono text-[11px] leading-[18px] text-muted-foreground"
            title=title
        >
            {text}
        </span>
    }
}

#[component]
fn Cites(cites: Vec<CiteChip>) -> impl IntoView {
    (!cites.is_empty()).then(|| {
        let chips = cites
            .into_iter()
            .map(|c| view! { <NodeChip text=c.text/> })
            .collect_view();
        view! { <div class="flex flex-wrap gap-1">{chips}</div> }
    })
}

#[component]
fn FollowUps(links: Vec<FollowUp>) -> impl IntoView {
    (!links.is_empty()).then(|| {
        let links = links
            .into_iter()
            .map(|f| view! { <a href=f.href class=CHIP_LINK><span class="font-mono">{f.label}</span></a> })
            .collect_view();
        view! { <div class="flex flex-wrap gap-1.5">{links}</div> }
    })
}

/// Tool rows: name, short arguments, result and time.
#[component]
fn ToolList(rows: Vec<ToolRow>) -> impl IntoView {
    let rows = rows
        .into_iter()
        .map(|r| {
            let (mark, tone) = if r.ok {
                ("ok", "text-success")
            } else {
                ("failed", "text-destructive")
            };
            view! {
                <li class="flex min-w-0 items-baseline gap-2 font-mono text-[11px]">
                    <span class=format!("shrink-0 {tone}")>{mark}</span>
                    <span class="shrink-0 text-foreground">{format!("{}{}", r.name, r.args)}</span>
                    <span class="min-w-0 flex-1 truncate text-muted-foreground">{r.result}</span>
                    <span class="shrink-0 text-muted-foreground tabular-nums">{format!("{} ms", r.ms)}</span>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="space-y-0.5 rounded-md border bg-muted/40 px-2 py-1.5" data-slot="tool-rows">{rows}</ul> }
}

/// A proposal card: the dry-run diff, the note with its source, and the decision forms.
#[component]
fn ProposalCard(p: ProposalView) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = here();
    let ProposalView {
        id,
        title,
        scope,
        rows,
        kept,
        inserted,
        dropped,
        carried,
        base,
        note,
        source,
        status,
    } = p;
    let footer = match status {
        ProposalStatus::Pending => view! {
            <div class="flex flex-wrap gap-2">
                <ActionForm action=actions.accept_proposal>
                    <input type="hidden" name="id" value=id.to_string()/>
                    <input type="hidden" name="next" value=next/>
                    <Button size=ButtonSize::Sm>"Accept"</Button>
                </ActionForm>
                <ActionForm action=actions.reject_proposal>
                    <input type="hidden" name="id" value=id.to_string()/>
                    <input type="hidden" name="next" value=next/>
                    <Button variant=ButtonVariant::Outline size=ButtonSize::Sm>"Reject"</Button>
                </ActionForm>
            </div>
        }
        .into_any(),
        ProposalStatus::OutOfDate(current) => view! {
            <div class="space-y-2">
                <p class="text-xs text-warning">
                    {format!("Out of date: proposed on v{base}, your path is now v{current}.")}
                </p>
                <ActionForm action=actions.recheck_proposal>
                    <input type="hidden" name="id" value=id.to_string()/>
                    <input type="hidden" name="next" value=next/>
                    <Button variant=ButtonVariant::Outline size=ButtonSize::Sm>"Re-check"</Button>
                </ActionForm>
            </div>
        }
        .into_any(),
        ProposalStatus::Accepted(n) => view! {
            <p class="text-xs font-medium text-success">{format!("Accepted, created path v{n}.")}</p>
        }
        .into_any(),
        ProposalStatus::Rejected => {
            view! { <p class="text-xs text-muted-foreground">"Rejected. Your path is unchanged."</p> }.into_any()
        }
        ProposalStatus::Rechecked => view! {
            <p class="text-xs text-muted-foreground">"Re-checked. See the newer proposal below."</p>
        }
        .into_any(),
    };
    let badge = match status {
        ProposalStatus::Pending => "Proposal",
        ProposalStatus::OutOfDate(_) => "Out of date",
        ProposalStatus::Accepted(_) => "Accepted",
        ProposalStatus::Rejected => "Rejected",
        ProposalStatus::Rechecked => "Re-checked",
    };
    view! {
        <div class="space-y-2 rounded-lg border bg-card p-3 shadow-sm" data-slot="proposal" data-status=badge>
            <div class="flex flex-wrap items-center gap-2">
                <span class="rounded-md border px-1.5 text-[11px] font-semibold">{badge}</span>
                <span class="text-[11px] text-muted-foreground">{scope}</span>
                <SourceBadge name=source_name(source)/>
            </div>
            <p class="text-sm font-medium">{title}</p>
            <p class="text-sm">{crate::ui::inline_code(note)}</p>
            <DiffRows rows=rows compact=true/>
            <p class="text-[11px] text-muted-foreground">
                {format!(
                    "Dry run on v{base}: {kept} kept, {inserted} inserted, {dropped} dropped, {carried} done carried over.",
                )}
            </p>
            {footer}
        </div>
    }
    .into_any()
}

/// A quiz: one question with radio options, answered once.
#[component]
fn QuizCard(
    id: i64,
    n: usize,
    title: String,
    intro: String,
    question: String,
    options: Vec<String>,
    answered: bool,
) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = here();
    let legend = question.clone();
    let body = if answered {
        let options = options
            .into_iter()
            .map(|o| view! { <li>{crate::ui::inline_code(o)}</li> })
            .collect_view();
        view! {
            <ul class="list-disc space-y-1 pl-5 text-sm text-muted-foreground">{options}</ul>
            <p class="text-xs text-muted-foreground">"Answered."</p>
        }
        .into_any()
    } else {
        let options = options
            .into_iter()
            .enumerate()
            .map(|(i, o)| {
                view! {
                    <label class="flex max-lg:min-h-11 cursor-pointer items-start gap-2 rounded-md border px-2 py-1.5 text-sm hover:bg-accent">
                        <input type="radio" name="choice" value=i.to_string() class="mt-1" required=true/>
                        <span>{crate::ui::inline_code(o)}</span>
                    </label>
                }
            })
            .collect_view();
        view! {
            <ActionForm action=actions.answer_quiz attr:class="space-y-2">
                <input type="hidden" name="item" value=id.to_string()/>
                <input type="hidden" name="next" value=next/>
                <fieldset class="space-y-1.5">
                    <legend class="sr-only">{legend}</legend>
                    {options}
                </fieldset>
                <Button size=ButtonSize::Sm>"Answer"</Button>
            </ActionForm>
        }
        .into_any()
    };
    view! {
        <div class="space-y-2 rounded-lg border p-3" data-slot="quiz">
            <div class="flex flex-wrap items-center gap-2">
                <span class="text-sm font-medium">{format!("Quiz: step {n}, {title}")}</span>
                <SourceBadge name="graph"/>
            </div>
            <p class="text-xs text-muted-foreground">{intro}</p>
            <p class="text-sm">{crate::ui::inline_code(question)}</p>
            {body}
        </div>
    }
    .into_any()
}

/// A failed turn: the graph answer, the notice and Retry.
#[component]
fn FailureCard(
    text: String,
    cites: Vec<CiteChip>,
    notice: Notice,
    msg: i64,
    answered: bool,
    time: String,
) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = here();
    view! {
        <div class="space-y-1.5" data-slot="failure">
            <div class="flex items-center gap-2 text-[11px] text-muted-foreground">
                <span class="font-medium text-foreground">"Tutor"</span>
                <SourceBadge name="graph"/>
                <span>{time}</span>
            </div>
            <p class="whitespace-pre-wrap break-words text-sm">{crate::ui::inline_code(text)}</p>
            <Cites cites=cites/>
            <Alert variant="warning">{notice.message()}</Alert>
            {(!answered)
                .then(|| {
                    view! {
                        <ActionForm action=actions.retry_message>
                            <input type="hidden" name="msg" value=msg.to_string()/>
                            <input type="hidden" name="next" value=next/>
                            <Button variant=ButtonVariant::Outline size=ButtonSize::Sm>"Retry"</Button>
                        </ActionForm>
                    }
                })}
        </div>
    }
    .into_any()
}

/// A question whose reply never arrived (its stream did not run): Retry runs the turn.
#[component]
fn NoReply(msg: i64) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = here();
    view! {
        <div class="flex items-center justify-end gap-2" data-slot="no-reply">
            <span class="text-[11px] text-muted-foreground">"No reply yet."</span>
            <ActionForm action=actions.retry_message>
                <input type="hidden" name="msg" value=msg.to_string()/>
                <input type="hidden" name="next" value=next/>
                <Button variant=ButtonVariant::Outline size=ButtonSize::Xs>"Retry"</Button>
            </ActionForm>
        </div>
    }
    .into_any()
}

/// The composer: context chip, text, Send. Posts as a plain form (`stream=0`) until the
/// page hydrates, then asks for the streamed reply (`stream=1`).
#[component]
fn Composer(
    context: Option<ContextChip>,
    prefill: String,
    agent_on: bool,
    docked: bool,
) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let next = here();
    let stream = RwSignal::new("0");
    Effect::new(move |_| stream.set("1"));
    let id = if docked {
        "tutor-text-docked"
    } else {
        "tutor-text-sheet"
    };
    let placeholder = if agent_on {
        "Ask about this step, or type / for commands"
    } else {
        "Type / for commands, or search your path"
    };
    let value = context
        .as_ref()
        .map(|c| c.value.clone())
        .unwrap_or_default();
    let value_now = prefill.clone();
    view! {
        <ActionForm action=actions.send_message attr:class="shrink-0 space-y-2 border-t p-3">
            <input type="hidden" name="context" value=value/>
            <input type="hidden" name="next" value=next/>
            <input type="hidden" name="stream" value=move || stream.get()/>
            {context.map(|c| {
                view! {
                    <div class="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground" data-slot="context-chip">
                        "About"
                        <ContextTag chip=c/>
                    </div>
                }
            })}
            <label for=id class="sr-only">"Message the Tutor"</label>
            <textarea
                id=id
                name="text"
                rows="2"
                maxlength=MESSAGE_MAX.to_string()
                placeholder=placeholder
                class="flex w-full resize-none rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                prop:value=value_now
            >
                // The server render carries the text; the client sets the live value, which
                // also clears the box once a sent message comes back in the thread.
                {prefill}
            </textarea>
            <div class="flex items-center gap-2">
                <span class="text-[11px] text-muted-foreground">"/explain, /quiz, /skip, /goal, /add-gap ..."</span>
                <span class="ml-auto">
                    <Button size=ButtonSize::Sm>"Send"</Button>
                </span>
            </div>
        </ActionForm>
    }
    .into_any()
}

/// The Tutor for the shell: the docked right column from `xl`, and the same panel in a
/// Sheet below it, whose toggle sits fixed in the top bar's right corner. One `Transition`
/// reads the thread once for both, and keeps the old thread on screen while it refetches.
#[component]
pub fn TutorSlot(thread: Resource<Result<ThreadView, ServerFnError>>) -> impl IntoView {
    let query = use_query_map();
    let flash = move || {
        query.with_untracked(|q| {
            q.get("chat")
                .and_then(|code| chat_alert(&code))
                .or_else(|| super::created_alert(q.get("created").as_deref()))
        })
    };
    view! {
        <Transition fallback=|| ()>
            {move || Suspend::new(async move {
                match thread.await {
                    Ok(t) => {
                        let sheet = t.clone();
                        // From this request's `?tutor=`, so an entry link opens the Sheet after
                        // a client-side navigation too.
                        let open = t.open;
                        view! {
                            <aside
                                class="hidden border-l bg-background xl:sticky xl:top-0 xl:flex xl:h-screen xl:flex-col"
                                aria-label="Tutor"
                            >
                                <TutorPanel thread=t flash=flash() docked=true/>
                            </aside>
                            <Sheet label="Tutor" side=SheetSide::Right open=open>
                                <TutorPanel thread=sheet flash=flash() docked=false/>
                            </Sheet>
                        }
                        .into_any()
                    }
                    Err(_) => view! {
                        <aside class="hidden border-l p-4 xl:block" aria-label="Tutor">
                            <p class="text-sm text-destructive">"The Tutor could not load. Reload the page."</p>
                        </aside>
                    }
                    .into_any(),
                }
            })}
        </Transition>
    }
    .into_any()
}

/// `/palette`: the command palette as a server page (works with JavaScript off).
#[component]
pub fn PalettePage() -> impl IntoView {
    let query = use_query_map();
    let q = move || query.with(|q| q.get("q").unwrap_or_default());
    let data = Resource::new(q, palette_results);
    view! {
        <crate::app::Shell nav=crate::app::Nav::Palette title="Search">
            <div class="space-y-4">
                <h1 class="text-2xl font-semibold tracking-tight">"Search and commands"</h1>
                <form method="get" action="/palette" class="flex gap-2" role="search">
                    <label for="palette-q" class="sr-only">"Search your path or type a command"</label>
                    <input
                        id="palette-q"
                        name="q"
                        value=q
                        placeholder="Search your path, or type / for commands"
                        class=crate::ui::input_classes(false)
                    />
                    <Button>"Search"</Button>
                </form>
                <Suspense fallback=|| view! { <p class="text-sm text-muted-foreground">"Loading..."</p> }>
                    {move || Suspend::new(async move {
                        match data.await {
                            Ok(d) => view! { <PaletteList data=d/> }.into_any(),
                            Err(_) => view! { <super::profile::ServerError/> }.into_any(),
                        }
                    })}
                </Suspense>
            </div>
        </crate::app::Shell>
    }
    .into_any()
}

/// The Ask row, then commands, then go-to rows.
fn palette_rows(data: &PaletteData) -> Vec<(String, PaletteRow, bool)> {
    let mut rows = Vec::new();
    if !data.q.is_empty() && !data.q.starts_with('/') {
        let ask = PaletteRow {
            label: format!("Ask the Tutor: \"{}\"", data.q),
            hint: if data.agent_on {
                "Opens the Tutor with this question".to_string()
            } else {
                "Agent off. Graph answer below instead.".to_string()
            },
            href: format!("/?tutor=open&say={}", encode(&data.q)),
        };
        rows.push(("Ask".to_string(), ask, !data.agent_on));
    }
    rows.extend(
        data.commands
            .iter()
            .map(|r| ("Commands".to_string(), r.clone(), false)),
    );
    rows.extend(
        data.goto
            .iter()
            .map(|r| ("Go to".to_string(), r.clone(), false)),
    );
    rows
}

/// Percent-encodes a query value.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

const ROW: &str = "flex max-lg:min-h-11 w-full items-center gap-3 rounded-md px-2 py-1.5 text-sm hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
const ROW_SELECTED: &str = "flex max-lg:min-h-11 w-full items-center gap-3 rounded-md px-2 py-1.5 text-sm bg-accent text-accent-foreground";
const ROW_DISABLED: &str =
    "flex max-lg:min-h-11 w-full items-center gap-3 rounded-md px-2 py-1.5 text-sm opacity-60";

#[component]
fn PaletteList(data: PaletteData) -> impl IntoView {
    let rows = palette_rows(&data);
    let empty = rows.is_empty();
    let rows = rows
        .into_iter()
        .map(|(group, row, disabled)| {
            let inner = view! {
                <span class="w-20 shrink-0 text-[11px] text-muted-foreground">{group}</span>
                <span class="font-medium">{row.label}</span>
                <span class="ml-auto truncate text-xs text-muted-foreground">{row.hint}</span>
            };
            if disabled {
                view! { <li><span class=ROW_DISABLED aria-disabled="true" data-slot="palette-ask">{inner}</span></li> }.into_any()
            } else {
                view! { <li><a href=row.href class=ROW>{inner}</a></li> }.into_any()
            }
        })
        .collect_view();
    view! {
        <ul class="space-y-0.5 rounded-xl border bg-card p-2" data-slot="palette">
            {rows}
            {empty.then(|| view! { <li class="px-2 py-1.5 text-sm text-muted-foreground">"Nothing matches."</li> })}
        </ul>
    }
    .into_any()
}

/// The Cmd+K command dialog (JavaScript on). Esc closes; arrows move; Enter runs the row.
#[component]
pub fn CommandDialog(open: RwSignal<bool>) -> impl IntoView {
    view! {
        <Show when=move || open.get()>
            <DialogBody open=open/>
        </Show>
    }
    .into_any()
}

#[component]
fn DialogBody(open: RwSignal<bool>) -> impl IntoView {
    let q = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);
    let results = LocalResource::new(move || palette_results(q.get()));
    let rows = move || {
        results
            .get()
            .and_then(|r| r.ok())
            .map(|d| palette_rows(&d))
            .unwrap_or_default()
    };
    // The selected row, or the next enabled one when it is disabled (the offline Ask row).
    let current = move || {
        let list = rows();
        let i = selected.get();
        (i..list.len()).chain(0..i).find(|&j| !list[j].2)
    };
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(el) = input.get() {
            let _ = el.focus();
        }
    });
    let navigate = leptos_router::hooks::use_navigate();
    let run = move |href: String| {
        open.set(false);
        navigate(&href, Default::default());
    };
    let run_key = run.clone();
    let on_key = move |e: leptos::ev::KeyboardEvent| {
        let count = rows().len();
        match e.key().as_str() {
            "Escape" => open.set(false),
            "ArrowDown" if count > 0 => {
                e.prevent_default();
                selected.update(|i| *i = (*i + 1) % count);
            }
            "ArrowUp" if count > 0 => {
                e.prevent_default();
                selected.update(|i| *i = (*i + count - 1) % count);
            }
            "Enter" => {
                e.prevent_default();
                let list = rows();
                if let Some((_, row, _)) = untrack(current).and_then(|i| list.get(i)) {
                    run_key(row.href.clone());
                }
            }
            _ => {}
        }
    };
    view! {
        <div class="fixed inset-0 z-50 bg-black/50" on:click=move |_| open.set(false)></div>
        <div
            role="dialog"
            aria-modal="true"
            aria-label="Command menu"
            class="fixed inset-x-3 top-[12vh] z-50 mx-auto max-w-lg overflow-hidden rounded-xl border bg-popover text-popover-foreground shadow-lg"
        >
            <div class="flex items-center gap-2 border-b px-3">
                <Icon name="search" class="size-4 text-muted-foreground"/>
                <input
                    node_ref=input
                    role="combobox"
                    aria-expanded="true"
                    aria-controls="command-list"
                    aria-label="Search your path or type a command"
                    placeholder="Search your path, or type / for commands"
                    class="h-11 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground"
                    prop:value=move || q.get()
                    on:input=move |e| {
                        q.set(event_target_value(&e));
                        selected.set(0);
                    }
                    on:keydown=on_key
                />
                <kbd class="rounded border px-1 font-mono text-[10px] text-muted-foreground">"Esc"</kbd>
            </div>
            <ul id="command-list" role="listbox" class="max-h-80 space-y-0.5 overflow-y-auto p-2">
                {move || {
                    rows()
                        .into_iter()
                        .enumerate()
                        .map(|(i, (group, row, disabled))| {
                            let run = run.clone();
                            let href = row.href.clone();
                            let is = move || current() == Some(i);
                            view! {
                                <li
                                    role="option"
                                    aria-selected=move || if is() { "true" } else { "false" }
                                    aria-disabled=disabled.then_some("true")
                                    class=move || {
                                        if disabled {
                                            ROW_DISABLED
                                        } else if is() {
                                            ROW_SELECTED
                                        } else {
                                            ROW
                                        }
                                    }
                                    on:mousemove=move |_| selected.set(i)
                                    on:click=move |_| {
                                        if !disabled {
                                            run(href.clone());
                                        }
                                    }
                                >
                                    <span class="w-20 shrink-0 text-[11px] text-muted-foreground">{group}</span>
                                    <span class="font-medium">{row.label}</span>
                                    <span class="ml-auto truncate text-xs text-muted-foreground">{row.hint}</span>
                                </li>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </ul>
        </div>
    }
    .into_any()
}
