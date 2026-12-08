//! The Claude Messages API as plain serde types, behind a small [`Model`] trait.
//!
//! [`HttpModel`] sends `POST /v1/messages` over reqwest and maps every failure to an
//! [`AgentError`]. [`ScriptedModel`] answers from a queue of canned results and records each
//! request, so the tool loop is tested with no network. Request and response content blocks
//! stay raw JSON: the assistant content (thinking blocks included) is sent back unchanged in
//! the next request, and [`Block`] is only a typed view for reading it.
//!
//! INV-3: the key lives in an [`ApiKey`], which never prints its value. Errors carry status
//! codes and error kinds, never request headers.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

/// The Messages API endpoint.
pub const API_URL: &str = "https://api.anthropic.com/v1/messages";
/// The `anthropic-version` header value (checked against the API reference on 2026-12-09).
pub const API_VERSION: &str = "2026-10-21";
/// The model the Tutor runs on.
pub const MODEL_ID: &str = "claude-opus-5-5";
/// The most output tokens per call, thinking included.
pub const MAX_TOKENS: u32 = 2000;
/// Thinking is always on for this model; `low` effort keeps a turn inside the 20 s budget.
pub const EFFORT: &str = "low";

/// The Anthropic API key, read once at startup. Its `Debug` and `Display` never show it.
#[derive(Clone)]
pub struct ApiKey(String);

impl ApiKey {
    /// `None` for an empty or blank value.
    pub fn new(value: String) -> Option<ApiKey> {
        (!value.trim().is_empty()).then_some(ApiKey(value))
    }

    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(redacted)")
    }
}

impl fmt::Display for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("redacted")
    }
}

/// Why an agent call failed. Every variant maps to a labelled degraded state in the pages.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AgentError {
    /// A call or the whole turn ran out of time.
    #[error("the agent did not answer in time")]
    Timeout,
    /// HTTP 429.
    #[error("the agent is rate limited")]
    RateLimited,
    /// Overloaded (529), other 5xx or 4xx, a network error, an unreadable body or a refusal.
    /// The text is a status code or an error kind, never a header or the request.
    #[error("upstream error: {0}")]
    Upstream(String),
    /// The final reply is not a `TutorReply`, even after one repair call.
    #[error("the agent reply could not be read")]
    BadJson,
}

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// One message of the conversation. Content blocks stay raw JSON so assistant content goes
/// back unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: Vec<Value>,
}

impl Message {
    /// A user message with one text block.
    pub fn user_text(text: impl Into<String>) -> Message {
        Message {
            role: Role::User,
            content: vec![json!({ "type": "text", "text": text.into() })],
        }
    }

    /// A user message with every tool result of one round.
    pub fn tool_results(results: Vec<ToolResult>) -> Message {
        let content = results
            .into_iter()
            .map(|r| {
                let mut block = json!({
                    "type": "tool_result",
                    "tool_use_id": r.tool_use_id,
                    "content": r.content,
                });
                if r.is_error {
                    block["is_error"] = Value::Bool(true);
                }
                block
            })
            .collect();
        Message {
            role: Role::User,
            content,
        }
    }

    /// The assistant's content, sent back as it came.
    pub fn assistant(content: Vec<Value>) -> Message {
        Message {
            role: Role::Assistant,
            content,
        }
    }

    /// The text of every text block, joined.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The result of one tool call, sent back as a `tool_result` block.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub tool_use_id: String,
    pub content: String,
    pub is_error: bool,
}

/// A tool the model may call: name, description and JSON schema of its input.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

/// `auto` lets the model choose; `none` asks for the final answer. Forced `any`/`tool` is not
/// accepted by this model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ToolChoice {
    Auto,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputConfig {
    pub effort: &'static str,
}

/// The `POST /v1/messages` body.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub model: &'static str,
    pub max_tokens: u32,
    pub system: String,
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolDef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,
    pub output_config: OutputConfig,
}

impl Request {
    pub fn new(system: String, messages: Vec<Message>) -> Request {
        Request {
            model: MODEL_ID,
            max_tokens: MAX_TOKENS,
            system,
            messages,
            tools: Vec::new(),
            tool_choice: None,
            output_config: OutputConfig { effort: EFFORT },
        }
    }

    /// Offers `tools` with the given choice.
    pub fn with_tools(mut self, tools: Vec<ToolDef>, choice: ToolChoice) -> Request {
        self.tools = tools;
        self.tool_choice = Some(choice);
        self
    }
}

/// The parts of a Messages API response the loop reads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Response {
    #[serde(default)]
    pub content: Vec<Value>,
    #[serde(default)]
    pub stop_reason: Option<String>,
}

/// A typed view of one content block. Blocks the loop does not use read as `Other`.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    Thinking,
    Other,
}

impl Block {
    pub fn read(block: &Value) -> Block {
        let text = |key: &str| block.get(key).and_then(Value::as_str).map(str::to_string);
        match block.get("type").and_then(Value::as_str) {
            Some("text") => Block::Text(text("text").unwrap_or_default()),
            Some("tool_use") => match (text("id"), text("name")) {
                (Some(id), Some(name)) => Block::ToolUse {
                    id,
                    name,
                    input: block.get("input").cloned().unwrap_or_else(|| json!({})),
                },
                _ => Block::Other,
            },
            Some("thinking" | "redacted_thinking") => Block::Thinking,
            _ => Block::Other,
        }
    }
}

impl Response {
    /// A response with one text block that ends the turn.
    pub fn text(text: &str) -> Response {
        Response {
            content: vec![json!({ "type": "text", "text": text })],
            stop_reason: Some("end_turn".to_string()),
        }
    }

    /// A response asking for one tool call.
    pub fn tool_use(id: &str, name: &str, input: Value) -> Response {
        Response {
            content: vec![
                json!({ "type": "thinking", "thinking": "", "signature": "sig" }),
                json!({ "type": "tool_use", "id": id, "name": name, "input": input }),
            ],
            stop_reason: Some("tool_use".to_string()),
        }
    }

    pub fn blocks(&self) -> Vec<Block> {
        self.content.iter().map(Block::read).collect()
    }

    /// The text of every text block, joined.
    pub fn text_out(&self) -> String {
        self.blocks()
            .into_iter()
            .filter_map(|b| match b {
                Block::Text(t) => Some(t),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A boxed `Send` future returned by [`Model::send`].
pub type ModelFuture<'a> = Pin<Box<dyn Future<Output = Result<Response, AgentError>> + Send + 'a>>;

/// Sends one Messages API request. Object-safe, so the tutor holds an `Arc<dyn Model>`.
pub trait Model: Send + Sync {
    fn send<'a>(&'a self, request: &'a Request) -> ModelFuture<'a>;
}

/// The real model: `POST /v1/messages` over reqwest with rustls.
#[derive(Debug, Clone)]
pub struct HttpModel {
    client: reqwest::Client,
    key: ApiKey,
}

impl HttpModel {
    /// `timeout` is a hard cap per HTTP call; the tutor applies its own tighter timeouts.
    pub fn new(key: ApiKey, timeout: Duration) -> Result<HttpModel, reqwest::Error> {
        let client = reqwest::Client::builder().timeout(timeout).build()?;
        Ok(HttpModel { client, key })
    }

    async fn post(&self, request: &Request) -> Result<Response, AgentError> {
        let reply = self
            .client
            .post(API_URL)
            .header("x-api-key", self.key.expose())
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .json(request)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    AgentError::Timeout
                } else if e.is_connect() {
                    AgentError::Upstream("connect error".to_string())
                } else {
                    AgentError::Upstream("network error".to_string())
                }
            })?;
        if let Some(error) = status_error(reply.status().as_u16()) {
            return Err(error);
        }
        reply.json::<Response>().await.map_err(|e| {
            if e.is_timeout() {
                AgentError::Timeout
            } else {
                AgentError::Upstream("unreadable body".to_string())
            }
        })
    }
}

/// The error an HTTP status maps to: 429 is `RateLimited`, any other non-2xx is `Upstream`.
fn status_error(status: u16) -> Option<AgentError> {
    match status {
        200..=299 => None,
        429 => Some(AgentError::RateLimited),
        _ => Some(AgentError::Upstream(format!("status {status}"))),
    }
}

impl Model for HttpModel {
    fn send<'a>(&'a self, request: &'a Request) -> ModelFuture<'a> {
        Box::pin(self.post(request))
    }
}

/// A model with nothing behind it: every call fails upstream. Used when a fault is injected
/// with no key, so no call can reach the network.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoModel;

impl Model for NoModel {
    fn send<'a>(&'a self, _request: &'a Request) -> ModelFuture<'a> {
        Box::pin(async { Err(AgentError::Upstream("no API key".to_string())) })
    }
}

/// A model that always answers malformed text (`AGENT_FAULT=badjson`).
#[derive(Debug, Clone, Copy, Default)]
pub struct GarbledModel;

impl Model for GarbledModel {
    fn send<'a>(&'a self, _request: &'a Request) -> ModelFuture<'a> {
        Box::pin(async {
            Ok(Response::text(
                "{ \"kind\": \"answer\", \"text\": unterminated",
            ))
        })
    }
}

/// A test model: answers from a queue of canned results and records every request. An empty
/// queue answers `Upstream("script empty")`.
#[derive(Debug, Default)]
pub struct ScriptedModel {
    script: Mutex<VecDeque<Result<Response, AgentError>>>,
    requests: Mutex<Vec<Request>>,
}

impl ScriptedModel {
    pub fn new(script: Vec<Result<Response, AgentError>>) -> ScriptedModel {
        ScriptedModel {
            script: Mutex::new(script.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// Queues one more result.
    pub fn push(&self, result: Result<Response, AgentError>) {
        self.script
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(result);
    }

    /// Every request sent so far, oldest first.
    pub fn requests(&self) -> Vec<Request> {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// How many results are still queued.
    pub fn remaining(&self) -> usize {
        self.script.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl Model for ScriptedModel {
    fn send<'a>(&'a self, request: &'a Request) -> ModelFuture<'a> {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(request.clone());
        let next = self
            .script
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front();
        Box::pin(async move {
            next.unwrap_or_else(|| Err(AgentError::Upstream("script empty".to_string())))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_statuses_map_to_their_errors() {
        assert!(status_error(200).is_none());
        assert!(matches!(status_error(429), Some(AgentError::RateLimited)));
        for status in [400, 401, 500, 529] {
            assert!(matches!(
                status_error(status),
                Some(AgentError::Upstream(_))
            ));
        }
    }

    #[test]
    fn the_key_never_prints() {
        let key = ApiKey::new("sk-canary-not-real".to_string()).expect("key");
        assert!(!format!("{key:?}").contains("canary"));
        assert!(!format!("{key}").contains("canary"));
        let model = HttpModel::new(key, Duration::from_secs(1)).expect("client");
        assert!(!format!("{model:?}").contains("canary"));
        assert!(ApiKey::new("  ".to_string()).is_none());
    }

    #[test]
    fn request_shape_matches_the_api() {
        let request = Request::new("sys".into(), vec![Message::user_text("hi")]);
        let body = serde_json::to_value(&request).expect("json");
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["output_config"]["effort"], "low");
        assert!(body.get("tools").is_none());
        assert!(body.get("tool_choice").is_none());
        assert!(body.get("thinking").is_none());
        let with = request.with_tools(
            vec![ToolDef {
                name: "read_profile",
                description: "d",
                input_schema: json!({"type": "object"}),
            }],
            ToolChoice::None,
        );
        let body = serde_json::to_value(&with).expect("json");
        assert_eq!(body["tool_choice"], json!({"type": "none"}));
        assert_eq!(body["messages"][0]["role"], "user");
    }

    #[test]
    fn blocks_read_with_unknown_kinds_kept() {
        let response: Response = serde_json::from_value(json!({
            "content": [
                {"type": "thinking", "thinking": "", "signature": "abc"},
                {"type": "tool_use", "id": "t1", "name": "read_step", "input": {"n": 2}},
                {"type": "server_thing", "x": 1},
                {"type": "text", "text": "ok"}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 1}
        }))
        .expect("parses");
        let blocks = response.blocks();
        assert_eq!(blocks[0], Block::Thinking);
        assert!(matches!(&blocks[1], Block::ToolUse { name, .. } if name == "read_step"));
        assert_eq!(blocks[2], Block::Other);
        assert_eq!(response.text_out(), "ok");
        // Assistant content goes back unchanged, signature included.
        let back = Message::assistant(response.content.clone());
        assert_eq!(back.content[0]["signature"], "abc");
    }
}
