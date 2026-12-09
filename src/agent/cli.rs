//! `CliModel`: the [`Model`] trait over the Claude Code CLI in headless mode (decision D7).
//!
//! Each call spawns `claude -p` with no shell, writes the rendered transcript on stdin and
//! reads one JSON envelope from stdout. The CLI runs with no built-in tools (`--tools ""`), no
//! MCP servers, no settings files and no saved session, in the system temp directory, so tool
//! calls are emulated: the system prompt lists every tool with its input schema, and
//! `--json-schema` forces a reply of content blocks, `text` or `tool_use`, which map back to a
//! Messages API [`Response`]. The `ClaudeTutor` loop, its fallbacks and its labels apply
//! unchanged.
//!
//! The child is killed when the call is dropped, so the tutor's round timeout ends it.
//! INV-3: the envelope carries credential metadata, so it is never logged; errors carry an
//! exit code or an error kind only. INV-4: every failure is an [`AgentError`].

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::model::{AgentError, Block, Model, ModelFuture, Request, Response, Role, ToolChoice};

/// The whole turn through the CLI: each call starts a process, so it is slower than HTTP.
pub const CLI_TURN_BUDGET: Duration = Duration::from_secs(75);
/// The most one CLI call may take.
pub const CLI_ROUND_TIMEOUT: Duration = Duration::from_secs(30);
/// The backend name the pages show.
pub const CLI_BACKEND: &str = "Claude Code CLI";
/// The binary looked up on `PATH`.
const PROGRAM: &str = "claude";
/// The model alias passed to `--model` unless `SKILLPATH_CLI_MODEL` names another.
pub const CLI_MODEL: &str = "sonnet";

/// Generated ids for `tool_use` blocks that came back without one.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The model behind the Claude Code CLI, run as `claude -p`.
#[derive(Debug, Clone)]
pub struct CliModel {
    program: PathBuf,
    model: String,
}

impl Default for CliModel {
    fn default() -> CliModel {
        CliModel::new()
    }
}

impl CliModel {
    /// The `claude` binary on `PATH`.
    pub fn new() -> CliModel {
        CliModel::with_program(PROGRAM)
    }

    /// Another binary with the same interface, for tests.
    pub fn with_program(program: impl Into<PathBuf>) -> CliModel {
        CliModel {
            program: program.into(),
            model: CLI_MODEL.to_string(),
        }
    }

    /// The binary from `SKILLPATH_CLAUDE_BIN` (default `claude` on `PATH`) and the model from
    /// `SKILLPATH_CLI_MODEL` (default `sonnet`).
    pub fn from_env() -> CliModel {
        let var = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let mut model = CliModel::with_program(
            var("SKILLPATH_CLAUDE_BIN").unwrap_or_else(|| PROGRAM.to_string()),
        );
        if let Some(name) = var("SKILLPATH_CLI_MODEL") {
            model.model = name;
        }
        model
    }

    /// The model alias or id this backend asks the CLI for.
    pub fn model(&self) -> &str {
        &self.model
    }

    async fn call(&self, request: &Request) -> Result<Response, AgentError> {
        let tools = tools_allowed(request);
        let schema = reply_schema(request, tools);
        let mut child = Command::new(&self.program)
            .args([
                "-p",
                "--output-format",
                "json",
                "--model",
                &self.model,
                "--json-schema",
                &schema.to_string(),
                "--system-prompt",
                &render_system(request, tools),
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--no-session-persistence",
            ])
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    AgentError::Upstream("cli not found".to_string())
                } else {
                    AgentError::Upstream("cli spawn failed".to_string())
                }
            })?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(render_prompt(request).as_bytes())
                .await
                .map_err(|_| AgentError::Upstream("cli stdin failed".to_string()))?;
            // Dropping stdin closes it, so the CLI sees the end of the prompt.
        }
        let output = child
            .wait_with_output()
            .await
            .map_err(|_| AgentError::Upstream("cli wait failed".to_string()))?;
        match parse_envelope(&output.stdout) {
            // An error envelope says more than the exit code.
            Err(AgentError::Upstream(kind)) if kind == "unreadable cli reply" => {
                match output.status.code() {
                    Some(0) => Err(AgentError::Upstream(kind)),
                    Some(code) => Err(AgentError::Upstream(format!("cli exit {code}"))),
                    None => Err(AgentError::Upstream("cli killed".to_string())),
                }
            }
            other => other,
        }
    }
}

impl Model for CliModel {
    fn send<'a>(&'a self, request: &'a Request) -> ModelFuture<'a> {
        Box::pin(self.call(request))
    }
}

/// Whether this request lets the model call tools.
fn tools_allowed(request: &Request) -> bool {
    !request.tools.is_empty() && request.tool_choice != Some(ToolChoice::None)
}

/// The `--json-schema` reply shape: a list of content blocks, `tool_use` only when tools are
/// allowed, with the tool name limited to the offered tools.
pub fn reply_schema(request: &Request, tools: bool) -> Value {
    let text = json!({
        "type": "object",
        "properties": {
            "type": { "const": "text" },
            "text": { "type": "string" }
        },
        "required": ["type", "text"]
    });
    let items = if tools {
        let names: Vec<&str> = request.tools.iter().map(|t| t.name).collect();
        json!({ "anyOf": [text, {
            "type": "object",
            "properties": {
                "type": { "const": "tool_use" },
                "id": { "type": "string" },
                "name": { "type": "string", "enum": names },
                "input": { "type": "object" }
            },
            "required": ["type", "name", "input"]
        }]})
    } else {
        text
    };
    json!({
        "type": "object",
        "properties": {
            "content": { "type": "array", "minItems": 1, "items": items }
        },
        "required": ["content"]
    })
}

/// The system prompt: the tutor's own, then the emulated tools or the no-tools rule.
pub fn render_system(request: &Request, tools: bool) -> String {
    let mut out = request.system.clone();
    out.push_str("\n\n# Reply format\n");
    out.push_str(
        "Reply with a JSON object {\"content\": [blocks]}, as the output schema describes. \
         Your final answer is one block {\"type\": \"text\", \"text\": \"...\"} whose text is \
         exactly what the instructions above ask for.",
    );
    if tools {
        out.push_str(
            "\n\n# Tools\nTo call a tool, reply with one block per call: {\"type\": \
             \"tool_use\", \"id\": \"call_1\", \"name\": \"<tool>\", \"input\": {...}}. The \
             results come back in the next user turn, labelled with the call id. Available \
             tools:\n",
        );
        for tool in &request.tools {
            out.push_str(&format!(
                "- {}: {}\n  input schema: {}\n",
                tool.name, tool.description, tool.input_schema
            ));
        }
    } else {
        out.push_str("\n\nDo not call tools; reply with exactly one text block.");
    }
    out
}

/// The transcript as labelled sections, oldest first. Thinking blocks are dropped.
pub fn render_prompt(request: &Request) -> String {
    let mut out = String::new();
    for message in &request.messages {
        for block in &message.content {
            match (message.role, block.get("type").and_then(Value::as_str)) {
                (Role::User, Some("tool_result")) => {
                    let id = block
                        .get("tool_use_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let error = if block.get("is_error").and_then(Value::as_bool) == Some(true) {
                        ", error"
                    } else {
                        ""
                    };
                    let content = match block.get("content") {
                        Some(Value::String(s)) => s.clone(),
                        Some(other) => other.to_string(),
                        None => String::new(),
                    };
                    out.push_str(&format!("## Tool result ({id}{error})\n{content}\n\n"));
                }
                (role, _) => match Block::read(block) {
                    Block::Text(text) => {
                        let who = match role {
                            Role::User => "User",
                            Role::Assistant => "Assistant",
                        };
                        out.push_str(&format!("## {who}\n{text}\n\n"));
                    }
                    Block::ToolUse { id, name, input } => {
                        out.push_str(&format!(
                            "## Assistant tool call ({id})\n{name} {input}\n\n"
                        ));
                    }
                    Block::Thinking | Block::Other => {}
                },
            }
        }
    }
    out.push_str("Reply now as the assistant, as the output schema describes.\n");
    out
}

/// Reads the CLI's JSON envelope into a [`Response`]. Never logs it (INV-3).
pub fn parse_envelope(stdout: &[u8]) -> Result<Response, AgentError> {
    let unreadable = || AgentError::Upstream("unreadable cli reply".to_string());
    let envelope: Value = serde_json::from_slice(stdout).map_err(|_| unreadable())?;
    if envelope.get("is_error").and_then(Value::as_bool) == Some(true) {
        return Err(
            if envelope.get("api_error_status").and_then(Value::as_u64) == Some(429) {
                AgentError::RateLimited
            } else {
                AgentError::Upstream("cli error".to_string())
            },
        );
    }
    let reply = match envelope.get("structured_output") {
        Some(value) if value.get("content").is_some() => value.clone(),
        _ => envelope
            .get("result")
            .and_then(Value::as_str)
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .ok_or_else(unreadable)?,
    };
    let content: Vec<Value> = reply
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(unreadable)?
        .iter()
        .filter_map(block)
        .collect();
    if content.is_empty() {
        return Err(unreadable());
    }
    let calls = content
        .iter()
        .any(|b| matches!(Block::read(b), Block::ToolUse { .. }));
    Ok(Response {
        content,
        stop_reason: Some(if calls { "tool_use" } else { "end_turn" }.to_string()),
    })
}

/// One reply item as a Messages API block; unknown or malformed items are dropped.
fn block(item: &Value) -> Option<Value> {
    match item.get("type").and_then(Value::as_str)? {
        "text" => {
            let text = item.get("text").and_then(Value::as_str)?;
            Some(json!({ "type": "text", "text": text }))
        }
        "tool_use" => {
            let name = item.get("name").and_then(Value::as_str)?;
            let id = match item.get("id").and_then(Value::as_str) {
                Some(id) if !id.trim().is_empty() => id.to_string(),
                _ => format!("cli_{}", NEXT_ID.fetch_add(1, Ordering::Relaxed)),
            };
            let input = match item.get("input") {
                Some(input @ Value::Object(_)) => input.clone(),
                _ => json!({}),
            };
            Some(json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::model::{Message, ToolDef, ToolResult};

    fn tool() -> ToolDef {
        ToolDef {
            name: "read_step",
            description: "One step.",
            input_schema: json!({"type": "object", "properties": {"n": {"type": "integer"}}}),
        }
    }

    fn envelope(value: Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    // CLI-1
    #[test]
    fn text_reply_ends_the_turn() {
        let out = parse_envelope(&envelope(json!({
            "type": "result", "is_error": false,
            "structured_output": {"content": [{"type": "text", "text": "{\"kind\": \"answer\"}"}]}
        })))
        .expect("parses");
        assert_eq!(out.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(out.text_out(), "{\"kind\": \"answer\"}");
        assert_eq!(out.content.len(), 1);
    }

    // CLI-2
    #[test]
    fn tool_use_maps_and_missing_ids_are_generated() {
        let out = parse_envelope(&envelope(json!({
            "is_error": false,
            "structured_output": {"content": [
                {"type": "tool_use", "id": "a1", "name": "read_step", "input": {"n": 2}},
                {"type": "tool_use", "name": "read_profile", "input": {}},
                {"type": "mystery"}
            ]}
        })))
        .expect("parses");
        assert_eq!(out.stop_reason.as_deref(), Some("tool_use"));
        let blocks = out.blocks();
        assert_eq!(blocks.len(), 2);
        assert!(
            matches!(&blocks[0], Block::ToolUse { id, name, input } if id == "a1" && name == "read_step" && input["n"] == 2)
        );
        assert!(
            matches!(&blocks[1], Block::ToolUse { id, name, .. } if id.starts_with("cli_") && name == "read_profile")
        );
    }

    #[test]
    fn result_string_is_the_fallback() {
        let out = parse_envelope(&envelope(json!({
            "is_error": false,
            "result": "{\"content\": [{\"type\": \"text\", \"text\": \"hi\"}]}"
        })))
        .expect("parses");
        assert_eq!(out.text_out(), "hi");
    }

    // CLI-3
    #[test]
    fn error_envelopes_map_to_errors() {
        let err = parse_envelope(&envelope(json!({"is_error": true, "result": "boom"})));
        assert_eq!(err, Err(AgentError::Upstream("cli error".to_string())));
        let limited = parse_envelope(&envelope(
            json!({"is_error": true, "api_error_status": 429}),
        ));
        assert_eq!(limited, Err(AgentError::RateLimited));
    }

    // CLI-4
    #[test]
    fn garbage_is_unreadable() {
        for bad in [
            b"not json".to_vec(),
            envelope(json!({"is_error": false})),
            envelope(json!({"is_error": false, "result": "plain words"})),
            envelope(json!({"is_error": false, "structured_output": {"content": []}})),
            envelope(json!({"is_error": false, "structured_output": {"content": [{"type": "x"}]}})),
        ] {
            assert_eq!(
                parse_envelope(&bad),
                Err(AgentError::Upstream("unreadable cli reply".to_string()))
            );
        }
    }

    #[test]
    fn prompt_renders_the_transcript_without_thinking() {
        let request = Request::new(
            "sys".into(),
            vec![
                Message::user_text("why?"),
                Message::assistant(vec![
                    json!({"type": "thinking", "thinking": "secret", "signature": "s"}),
                    json!({"type": "tool_use", "id": "t1", "name": "read_step", "input": {"n": 1}}),
                ]),
                Message::tool_results(vec![ToolResult {
                    tool_use_id: "t1".into(),
                    content: "{\"title\":\"x\"}".into(),
                    is_error: true,
                }]),
            ],
        );
        let prompt = render_prompt(&request);
        assert!(prompt.contains("## User\nwhy?"));
        assert!(prompt.contains("## Assistant tool call (t1)\nread_step {\"n\":1}"));
        assert!(prompt.contains("## Tool result (t1, error)\n{\"title\":\"x\"}"));
        assert!(!prompt.contains("secret"));
    }

    #[test]
    fn tools_appear_only_when_allowed() {
        let base = Request::new("sys".into(), vec![Message::user_text("hi")]);
        assert!(!tools_allowed(&base));
        let auto = base.clone().with_tools(vec![tool()], ToolChoice::Auto);
        assert!(tools_allowed(&auto));
        let system = render_system(&auto, true);
        assert!(system.starts_with("sys"));
        assert!(system.contains("- read_step: One step."));
        let schema = reply_schema(&auto, true);
        assert_eq!(
            schema["properties"]["content"]["items"]["anyOf"][1]["properties"]["name"]["enum"],
            json!(["read_step"])
        );
        let none = base.with_tools(vec![tool()], ToolChoice::None);
        assert!(!tools_allowed(&none));
        assert!(render_system(&none, false).contains("Do not call tools"));
        let schema = reply_schema(&none, false);
        assert_eq!(
            schema["properties"]["content"]["items"]["properties"]["type"]["const"],
            "text"
        );
    }

    /// A script standing in for the CLI, in its own temp dir.
    fn script(body: &str) -> (tempfile::TempDir, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::TempDir::new().expect("dir");
        let path = dir.path().join("fake");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        (dir, path)
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
    }

    fn request() -> Request {
        Request::new("sys".into(), vec![Message::user_text("hi")])
    }

    // CLI-5
    #[test]
    fn missing_binary_and_bad_exit_are_upstream() {
        runtime().block_on(async {
            let missing = CliModel::with_program("/nonexistent/claude-fake");
            assert_eq!(
                missing.send(&request()).await,
                Err(AgentError::Upstream("cli not found".to_string()))
            );
            let (_dir, path) = script("cat >/dev/null; echo oops; exit 3");
            assert_eq!(
                CliModel::with_program(path).send(&request()).await,
                Err(AgentError::Upstream("cli exit 3".to_string()))
            );
        });
    }

    #[test]
    fn a_fake_cli_answers_through_stdin_and_stdout() {
        runtime().block_on(async {
            let (_dir, path) = script(
                r#"[ "$1" = "-p" ] || exit 9
input=$(cat)
case "$input" in *User*) ;; *) exit 8 ;; esac
echo '{"is_error":false,"structured_output":{"content":[{"type":"text","text":"ok"}]}}'"#,
            );
            let out = CliModel::with_program(path)
                .send(&request())
                .await
                .expect("answers");
            assert_eq!(out.text_out(), "ok");
        });
    }

    // CLI-6
    #[test]
    fn a_slow_cli_times_out_and_is_killed() {
        runtime().block_on(async {
            let (_dir, path) = script("cat >/dev/null; sleep 30");
            let model = CliModel::with_program(path);
            let started = std::time::Instant::now();
            let out = tokio::time::timeout(Duration::from_millis(300), model.send(&request()))
                .await
                .unwrap_or(Err(AgentError::Timeout));
            assert_eq!(out, Err(AgentError::Timeout));
            assert!(started.elapsed() < Duration::from_secs(5));
        });
    }
}
