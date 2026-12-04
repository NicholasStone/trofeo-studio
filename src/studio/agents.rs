//! Local session adapters and passive opt-in hooks. No credentials or network access.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const TAIL: u64 = 768 * 1024;
const MAX_LINE: usize = 512 * 1024;
const MAX_READ: u64 = 32 * 1024 * 1024;
const PROVIDERS: [(&str, &str); 5] = [
    ("kimi", "Kimi"),
    ("codex", "Codex"),
    ("claude", "Claude Code"),
    ("cursor", "Cursor"),
    ("dsh", "DSH"),
];

#[derive(Clone, Default)]
pub struct Processes {
    pub names: Vec<String>,
    pub pids: HashSet<u32>,
}
impl Processes {
    fn alive(&self, provider: &str) -> bool {
        self.names.iter().any(|n| match provider {
            "dsh" => n == "dsh" || n.contains("deepseek harness") || n.contains("deepseekharness"),
            "claude" => n.contains("claude"),
            _ => n.contains(provider),
        })
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub provider: String,
    pub name: String,
    pub state: String,
    pub status: String,
    pub project: String,
    pub activity: String,
    pub tool: String,
    pub model: String,
    pub detail: String,
    pub stats: String,
    pub source: String,
    pub needs_attention: bool,
    pub updated_at: u64,
    pub session_count: usize,
    pub session_id: String,
    pub client_running: bool,
    pub hook_status: String,
    pub hook_message: String,
}
fn now_ms() -> u64 {
    epoch_ms(SystemTime::now())
}
fn epoch_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
fn text(v: &Value, key: &str) -> String {
    clean(v.get(key).and_then(Value::as_str).unwrap_or(""))
}
fn clean(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect()
}
fn project(s: &str) -> String {
    Path::new(s)
        .file_name()
        .map(|v| clean(&v.to_string_lossy()))
        .unwrap_or_default()
}
fn visible_text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return clean(s);
    }
    // Deliberately exclude thinking/reasoning/encrypted content and tool results.
    v.as_array()
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| match p.get("type").and_then(Value::as_str) {
                    Some("text" | "output_text" | "input_text") => {
                        p.get("text").and_then(Value::as_str)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .map(|s| clean(&s))
        .unwrap_or_default()
}
fn timestamp(v: &Value, fallback: u64) -> u64 {
    for key in ["time", "timestamp", "created_at"] {
        if let Some(n) = v.get(key).and_then(Value::as_u64) {
            return if n < 10_000_000_000 { n * 1000 } else { n };
        }
        if let Some(s) = v.get(key).and_then(Value::as_str) {
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
                return t.timestamp_millis().max(0) as u64;
            }
        }
    }
    fallback
}
fn arguments(v: &Value) -> Value {
    if let Some(s) = v.as_str() {
        serde_json::from_str(s).unwrap_or(Value::Null)
    } else {
        v.clone()
    }
}
fn tool_description(name: &str, args: &Value) -> String {
    // Shell arguments can contain credentials. Display only a supplied description or filename.
    let description = text(args, "description");
    if !description.is_empty() {
        return description;
    }
    for k in ["file_path", "path", "filePath"] {
        if let Some(s) = args.get(k).and_then(Value::as_str) {
            return format!("{} · {}", clean(name), project(s));
        }
    }
    format!("工具：{}", clean(name))
}
#[derive(Clone, Serialize, Deserialize)]
struct Tool {
    name: String,
    description: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Wait {
    state: String,
    description: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Session {
    id: String,
    project: String,
    activity: String,
    model: String,
    phase: String,
    updated: u64,
    source: String,
    skip: bool,
    tools: BTreeMap<String, Tool>,
    waits: BTreeMap<String, Wait>,
}
impl Session {
    fn start(&mut self) {
        self.tools.clear();
        self.waits.clear();
        self.activity.clear();
        self.phase = "thinking".into();
    }
    fn end(&mut self, state: &str) {
        self.tools.clear();
        self.waits.clear();
        self.phase = state.into();
    }
    fn call(&mut self, id: String, name: String, args: Value) {
        self.phase = "running".into();
        if matches!(
            name.as_str(),
            "AskUserQuestion"
                | "request_user_input"
                | "functions.request_user_input"
                | "request_user_input_async"
                | "functions.request_user_input_async"
                | "ask_user_question"
                | "ask_user"
        ) {
            self.waits.insert(
                id.clone(),
                Wait {
                    state: "waiting_input".into(),
                    description: "需要回答问题".into(),
                },
            );
        }
        self.tools.insert(
            id,
            Tool {
                description: tool_description(&name, &args),
                name,
            },
        );
    }
    fn result(&mut self, id: &str) {
        self.tools.remove(id);
        self.waits.remove(id);
        self.phase = "thinking".into();
    }
    fn wait(&mut self, id: String, state: &'static str, description: String) {
        self.waits.insert(
            id,
            Wait {
                state: state.into(),
                description,
            },
        );
    }
    fn line(&mut self, provider: &str, v: &Value, modified: u64) {
        let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
        self.updated = self.updated.max(timestamp(v, modified));
        if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
            self.project = project(cwd);
        }
        match provider {
            "kimi" => self.kimi(kind, v),
            "codex" => self.codex(kind, v),
            "claude" | "cursor" => self.claude(kind, v, provider == "cursor"),
            "dsh" => self.dsh(kind, v),
            _ => {}
        }
    }
    fn kimi(&mut self, kind: &str, v: &Value) {
        if v.get("agentId")
            .and_then(Value::as_str)
            .is_some_and(|s| s != "main")
        {
            return;
        }
        match kind {
            "turn.prompt" => {
                self.start();
                self.activity = visible_text(&v["input"]);
            }
            "agent.turn.started" => {
                if self.phase != "thinking" {
                    self.start();
                }
            }
            "turn.ended" | "agent.turn.ended" => {
                let outcome = v.get("outcome").and_then(Value::as_str).unwrap_or("");
                self.end(if matches!(outcome, "error" | "failed") {
                    "error"
                } else if matches!(outcome, "cancelled" | "aborted") {
                    "interrupted"
                } else {
                    "completed"
                });
            }
            "interaction.request" => {
                let request = &v["request"];
                match v.get("kind").and_then(Value::as_str) {
                    Some("approval") => self.wait(text(v, "id"), "waiting_approval", {
                        let d = text(&request["display"], "description");
                        if d.is_empty() {
                            format!("授权工具：{}", text(request, "toolName"))
                        } else {
                            d
                        }
                    }),
                    Some("question") => {
                        self.wait(text(v, "id"), "waiting_input", "需要回答问题".into())
                    }
                    _ => {} // user_tool is host execution, not a user approval.
                }
            }
            "interaction.resolved" => {
                self.waits.remove(&text(v, "id"));
            }
            "agent.message.appended" => {
                let m = &v["message"]["message"];
                if m["role"] == "assistant" {
                    let t = visible_text(&m["content"]);
                    if !t.is_empty() {
                        self.activity = t;
                    }
                }
            }
            "usage.record" => {
                self.model = text(v, "model");
            }
            "context.append_loop_event" => {
                let e = &v["event"];
                match e.get("type").and_then(Value::as_str) {
                    Some("tool.call") => {
                        self.call(text(e, "toolCallId"), text(e, "name"), e["args"].clone())
                    }
                    Some("tool.result") => self.result(&text(e, "toolCallId")),
                    Some("content.part") if e["part"]["type"] == "text" => {
                        let t = text(&e["part"], "text");
                        if !t.is_empty() {
                            self.activity = t;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn codex(&mut self, kind: &str, v: &Value) {
        let p = &v["payload"];
        if matches!(kind, "session_meta" | "turn_context") {
            if let Some(cwd) = p.get("cwd").and_then(Value::as_str) {
                self.project = project(cwd);
            }
            if let Some(id) = p
                .get("id")
                .or_else(|| p.get("session_id"))
                .and_then(Value::as_str)
            {
                self.id = clean(id);
            }
            if let Some(model) = p.get("model").and_then(Value::as_str) {
                self.model = clean(model);
            }
            if p["source"].get("subagent").is_some() || p["thread_source"] == "subagent" {
                self.skip = true;
            }
        }
        if kind == "event_msg" {
            match p.get("type").and_then(Value::as_str) {
                Some("task_started" | "user_message") => self.start(),
                Some("task_complete") => {
                    let t = text(p, "last_agent_message");
                    if !t.is_empty() {
                        self.activity = t;
                    }
                    self.end("completed");
                }
                Some("turn_aborted") => self.end("interrupted"),
                Some("agent_message") => {
                    self.activity = text(p, "message");
                }
                Some(
                    "exec_approval_request"
                    | "apply_patch_approval_request"
                    | "approval_request"
                    | "exec_command_approval_request",
                ) => {
                    let id = p
                        .get("call_id")
                        .or_else(|| p.get("id"))
                        .and_then(Value::as_str)
                        .unwrap_or("approval");
                    self.wait(id.into(), "waiting_approval", "等待执行授权".into());
                }
                Some("approval_resolved" | "approval_response") => {
                    self.waits.remove(&text(p, "id"));
                    self.waits.remove(&text(p, "call_id"));
                }
                Some("request_user_input") => {
                    self.wait(text(p, "call_id"), "waiting_input", "需要回答问题".into())
                }
                _ => {}
            }
        }
        if kind != "response_item" {
            return;
        }
        match p.get("type").and_then(Value::as_str) {
            Some("function_call" | "custom_tool_call") => self.call(
                text(p, "call_id"),
                text(p, "name"),
                arguments(
                    p.get("arguments")
                        .or_else(|| p.get("input"))
                        .unwrap_or(&Value::Null),
                ),
            ),
            Some("function_call_output" | "custom_tool_call_output") => {
                self.result(&text(p, "call_id"))
            }
            Some("message") if p["role"] == "assistant" => {
                let t = visible_text(&p["content"]);
                if !t.is_empty() {
                    self.activity = t;
                }
                if p["phase"] == "final_answer" {
                    self.end("completed");
                }
            }
            // Reasoning records are a working signal only; their text is never displayed.
            Some("reasoning") if self.phase.is_empty() => {
                self.phase = "thinking".into();
            }
            _ => {}
        }
    }
    fn claude(&mut self, kind: &str, v: &Value, cursor: bool) {
        if v["isSidechain"] == true {
            return;
        }
        if cursor && kind == "turn_ended" {
            self.end(if v["status"] == "error" {
                "error"
            } else {
                "completed"
            });
            return;
        }
        if kind == "system" && v["subtype"] == "turn_duration" {
            self.end("completed");
            return;
        }
        let role = if cursor {
            v.get("role").and_then(Value::as_str).unwrap_or(kind)
        } else {
            kind
        };
        let m = &v["message"];
        let content = &m["content"];
        if role == "assistant" {
            let model = text(m, "model");
            if !model.is_empty() {
                self.model = model;
            }
            let t = visible_text(content);
            if !t.is_empty() {
                self.activity = t;
            }
            if let Some(parts) = content.as_array() {
                for block in parts {
                    if block["type"] == "tool_use" {
                        self.call(
                            text(block, "id"),
                            text(block, "name"),
                            block["input"].clone(),
                        );
                    }
                }
            }
            if m["stop_reason"] == "end_turn" {
                self.end("completed");
            } else if self.tools.is_empty() {
                self.phase = "thinking".into();
            }
        } else if role == "user" {
            let results = content
                .as_array()
                .map(|p| {
                    p.iter()
                        .filter(|b| b["type"] == "tool_result")
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if results.is_empty() {
                self.start();
            } else {
                for result in results {
                    self.result(&text(result, "tool_use_id"));
                }
            }
        }
    }
    fn dsh(&mut self, kind: &str, v: &Value) {
        let d = &v["data"];
        match kind {
            "session" => {
                self.id = text(v, "id");
                self.skip = v["delegationDepth"].as_u64().unwrap_or(0) > 0;
            }
            "turn/start" => self.start(),
            "turn/end" => self.end(match d["reason"]["kind"].as_str().unwrap_or("") {
                "cancelled" | "aborted" => "interrupted",
                "error" | "failed" => "error",
                _ => "completed",
            }),
            "tool/call" => self.call(
                text(d, "callId"),
                text(d, "name"),
                arguments(&d["arguments"]),
            ),
            "tool/result" => self.result(&text(&d["message"], "toolCallId")),
            "approval/asked" => self.wait(
                text(d, "id"),
                "waiting_approval",
                format!("授权工具：{}", text(d, "toolName")),
            ),
            "approval/decided" => {
                self.waits.remove(&text(d, "id"));
            }
            "assistant/message" => {
                let m = &d["message"];
                let t = visible_text(&m["content"]);
                if !t.is_empty() {
                    self.activity = t;
                }
                self.model = text(&m["source"], "model");
            }
            _ => {}
        }
    }
    fn snapshot(&self, provider: &str, modified: u64, running: bool, live: bool) -> Snapshot {
        let wait = self.waits.values().max_by_key(|w| match w.state.as_str() {
            "waiting_approval" => 3,
            "waiting_input" => 2,
            _ => 1,
        });
        let age = now_ms().saturating_sub(modified);
        let mut state = wait
            .map(|w| w.state.as_str())
            .unwrap_or_else(|| {
                if !self.tools.is_empty() {
                    "running"
                } else if self.phase.is_empty() {
                    "unknown"
                } else {
                    &self.phase
                }
            })
            .to_string();
        let mut source = if live {
            "客户端实时状态"
        } else {
            "会话事件"
        }
        .to_string();
        if !live
            && ((matches!(state.as_str(), "running" | "thinking" | "reviewing") && age > 120_000)
                || (state.starts_with("waiting_") && age > 900_000))
        {
            state = "unknown".into();
            source = "记录已停止更新，状态未知".into();
        }
        let name = PROVIDERS
            .iter()
            .find(|p| p.0 == provider)
            .map(|p| p.1)
            .unwrap_or(provider)
            .to_string();
        let status = match state.as_str() {
            "waiting_approval" => "等待授权",
            "waiting_input" => "等待回答",
            "reviewing" => "授权审核中",
            "idle" => "等待输入",
            "running" => "执行中",
            "thinking" => "处理中",
            "completed" => "已完成",
            "interrupted" => "已中止",
            "error" => "执行失败",
            "offline" => "未运行",
            _ => "状态未知",
        }
        .to_string();
        let tool = self.tools.values().next_back();
        let detail = wait
            .map(|w| w.description.clone())
            .filter(|s| !s.is_empty())
            .or_else(|| tool.map(|t| t.description.clone()))
            .unwrap_or_else(|| self.activity.clone());
        let updated = self.updated.max(modified);
        let time = chrono::DateTime::from_timestamp_millis(updated.min(i64::MAX as u64) as i64)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let stats = [self.model.clone(), format!("更新 {time}"), source.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        Snapshot {
            provider: provider.into(),
            name,
            state: state.clone(),
            status,
            project: self.project.clone(),
            activity: self.activity.clone(),
            tool: tool.map(|t| t.name.clone()).unwrap_or_default(),
            model: self.model.clone(),
            detail,
            stats,
            source,
            needs_attention: state.starts_with("waiting_"),
            updated_at: updated,
            session_count: 1,
            session_id: self.id.clone(),
            client_running: running,
            hook_status: "unknown".into(),
            hook_message: "正在检查 Hook 接入".into(),
        }
    }
}
fn priority(s: &Snapshot) -> (u8, u64, &str, &str) {
    (
        match s.state.as_str() {
            "running" | "working" | "tool" => 9,
            "reviewing" | "result" | "tool_result" => 8,
            "thinking" => 7,
            "waiting_approval" => 6,
            "waiting_input" => 5,
            "error" => 4,
            "completed" => 3,
            "interrupted" => 2,
            "idle" => 1,
            _ => 0,
        },
        s.updated_at,
        &s.provider,
        &s.session_id,
    )
}
fn missing(provider: &str, running: bool) -> Snapshot {
    let session = Session {
        phase: if running { "unknown" } else { "offline" }.into(),
        ..Default::default()
    };
    let mut s = session.snapshot(provider, 0, running, false);
    s.status = if running {
        "未发现会话"
    } else {
        "未运行"
    }
    .into();
    s.source = "未发现本地会话记录".into();
    s.stats = s.source.clone();
    s.session_count = 0;
    s
}

struct Cached {
    session: Session,
    offset: u64,
    modified: u64,
    size: u64,
    pending: Vec<u8>,
    skip_line: bool,
}
impl Default for Cached {
    fn default() -> Self {
        Self {
            session: Session::default(),
            offset: 0,
            modified: 0,
            size: 0,
            pending: vec![],
            skip_line: false,
        }
    }
}
impl Cached {
    fn bytes(&mut self, provider: &str, bytes: &[u8], modified: u64) {
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            if !self.skip_line {
                if self.pending.len() + part.len() > MAX_LINE {
                    self.pending.clear();
                    self.skip_line = true;
                } else {
                    self.pending.extend_from_slice(part);
                }
            }
            if part.last() == Some(&b'\n') {
                if !self.skip_line {
                    if let Ok(v) = serde_json::from_slice(&self.pending) {
                        self.session.line(provider, &v, modified);
                    }
                }
                self.pending.clear();
                self.skip_line = false;
            }
        }
    }
    fn refresh(&mut self, provider: &str, path: &Path) -> std::io::Result<()> {
        let meta = fs::metadata(path)?;
        let modified = epoch_ms(meta.modified()?);
        let size = meta.len();
        if self.modified == modified && self.size == size && self.offset >= size {
            return Ok(());
        }
        if size < self.offset || (size == self.size && modified != self.modified) {
            *self = Self::default();
        }
        if path.extension().is_some_and(|s| s == "zstd") {
            if size > 8 * 1024 * 1024 {
                return Err(std::io::Error::other("compressed session limit"));
            }
            let mut decoder = zstd::stream::read::Decoder::new(File::open(path)?)?;
            decoder.window_log_max(25)?;
            let mut reader = BufReader::new(decoder.take(MAX_READ + 1));
            let mut candidate = Self::default();
            let mut buf = vec![0; 64 * 1024];
            let mut total = 0;
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        total += n as u64;
                        if total > MAX_READ {
                            return Err(std::io::Error::other("decoded session limit"));
                        }
                        candidate.bytes(provider, &buf[..n], modified);
                    }
                    // A writer may currently be appending the final compressed frame.
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                    Err(e) => return Err(e),
                }
            }
            *self = candidate;
            self.offset = size;
        } else {
            let mut f = File::open(path)?;
            if self.offset == 0 && size > TAIL {
                let mut head = vec![];
                (&mut f).take(MAX_LINE as u64).read_to_end(&mut head)?;
                // Parse only metadata from the head; state comes from the recent tail.
                for line in head.split(|b| *b == b'\n').take(4) {
                    if let Ok(v) = serde_json::from_slice::<Value>(line) {
                        if matches!(v["type"].as_str(), Some("session_meta" | "session")) {
                            self.session.line(provider, &v, modified);
                        }
                    }
                }
                self.offset = size - TAIL;
                self.skip_line = true;
            }
            f.seek(SeekFrom::Start(self.offset))?;
            let mut bytes = vec![];
            (&mut f).take(TAIL).read_to_end(&mut bytes)?;
            self.offset += bytes.len() as u64;
            self.bytes(provider, &bytes, modified);
        }
        self.modified = modified;
        self.size = size;
        if provider == "kimi" && self.session.project.is_empty() {
            if let Some(conv) = path.parent().and_then(Path::parent).and_then(Path::parent) {
                if let Ok(bytes) = fs::read(conv.join("state.json")) {
                    if bytes.len() < 256 * 1024 {
                        if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                            self.session.project = project(v["cwd"].as_str().unwrap_or(""));
                            if let Some(id) = v["id"].as_str() {
                                self.session.id = clean(id);
                            }
                        }
                    }
                }
            }
        }
        if self.session.id.is_empty() {
            self.session.id = if matches!(provider, "claude" | "cursor") {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else if provider == "kimi" {
                path.parent()
                    .and_then(Path::parent)
                    .and_then(Path::parent)
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                path.parent()
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            };
        }
        Ok(())
    }
}
fn discover(
    dir: &Path,
    provider: &str,
    depth: usize,
    budget: &mut usize,
    out: &mut Vec<(u64, PathBuf)>,
) {
    if depth == 0 || *budget == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let p = e.path();
        let Ok(ty) = e.file_type() else {
            continue;
        };
        if ty.is_symlink() {
            continue;
        }
        if ty.is_dir() {
            let name = e.file_name();
            if matches!(
                name.to_str(),
                Some("subagents" | "subagent" | "node_modules" | ".git")
            ) {
                continue;
            }
            discover(&p, provider, depth - 1, budget, out);
        } else {
            let name = e.file_name();
            let n = name.to_string_lossy();
            let valid = match provider {
                "kimi" => {
                    n == "wire.jsonl"
                        && p.parent()
                            .is_some_and(|p| p.file_name().is_some_and(|s| s == "main"))
                }
                "dsh" => matches!(
                    n.as_ref(),
                    "session.v4.jsonl.zstd" | "session.jsonl" | "session.v4.jsonl"
                ),
                "cursor" => {
                    n.ends_with(".jsonl")
                        && p.to_string_lossy().contains("agent-transcripts")
                        && !n.starts_with("agent-")
                }
                _ => n.ends_with(".jsonl"),
            };
            if valid {
                if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                    out.push((epoch_ms(m), p));
                }
            }
        }
    }
}
struct Reader {
    home: PathBuf,
    data_dir: PathBuf,
    cache: HashMap<PathBuf, Cached>,
}
/// Inspect only the hook section of client settings; never expose their contents.
fn hook_connection(
    home: &Path,
    data_dir: &Path,
    provider: &str,
    received: bool,
) -> (&'static str, &'static str) {
    if received {
        return ("connected", "已收到 Hook 事件");
    }
    let path = match provider {
        "codex" => home.join(".codex/hooks.json"),
        "claude" => home.join(".claude/settings.json"),
        _ => return ("not_required", "使用本地会话记录，无需安装 Hook"),
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return ("not_installed", "未接入当前 Studio，请安装 Hook")
        }
        Err(_) => return ("unreadable", "无法读取 Hook 配置，请检查接入设置"),
    };
    #[derive(Deserialize)]
    struct Config {
        #[serde(default)]
        hooks: BTreeMap<String, Vec<Group>>,
    }
    #[derive(Deserialize)]
    struct Group {
        #[serde(default)]
        hooks: Vec<Hook>,
    }
    #[derive(Deserialize)]
    struct Hook {
        command: Option<String>,
    }
    let mut bytes = Vec::new();
    if file.take(1_048_577).read_to_end(&mut bytes).is_err() || bytes.len() > 1_048_576 {
        return ("unreadable", "无法读取 Hook 配置，请检查接入设置");
    }
    let Ok(config) = serde_json::from_slice::<Config>(&bytes) else {
        return ("unreadable", "无法解析 Hook 配置，请检查接入设置");
    };
    let target = format!("--data-dir {}", hook_quote(&data_dir.to_string_lossy()));
    let provider = format!("--provider {provider}");
    let configured = config
        .hooks
        .into_values()
        .flatten()
        .flat_map(|group| group.hooks)
        .filter_map(|hook| hook.command)
        .any(|command| {
            command.contains("trofeo-studio")
                && command.contains("agent-hook")
                && command.contains(&provider)
                && command.contains(&target)
        });
    if configured {
        (
            "configured",
            "Hook 已配置；请在客户端启用并开始新会话，等待事件",
        )
    } else {
        ("not_installed", "未接入当前 Studio，请安装 Hook")
    }
}
impl Reader {
    fn new(home: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            home,
            data_dir,
            cache: HashMap::new(),
        }
    }
    fn roots(&self, provider: &str) -> Vec<PathBuf> {
        if let Some(path) =
            std::env::var_os(format!("TROFEO_{}_SESSIONS", provider.to_ascii_uppercase()))
        {
            return vec![path.into()];
        }
        let h = &self.home;
        match provider {
            "kimi"=>vec![h.join("Library/Application Support/kimi-desktop/daimon-share/daimon/runtime/kimi-code/home/sessions"),h.join(".kimi-code/sessions"),h.join(".kimi/sessions")],
            "codex"=>vec![h.join(".codex/sessions")],"claude"=>vec![h.join(".claude/projects")],"cursor"=>vec![h.join(".cursor/projects")],"dsh"=>vec![h.join(".dsh/sessions")],_=>vec![],
        }
    }
    fn read(&mut self, processes: &Processes) -> Vec<Snapshot> {
        let mut selected = HashSet::new();
        let mut all = vec![];
        for (provider, _) in PROVIDERS {
            let mut paths = vec![];
            let mut budget = 12_000;
            for root in self.roots(provider) {
                discover(&root, provider, 8, &mut budget, &mut paths);
            }
            paths.sort_by(|a, b| b.0.cmp(&a.0));
            paths.dedup_by(|a, b| a.1 == b.1);
            paths.truncate(12);
            let mut sessions = vec![];
            for (modified, path) in paths {
                selected.insert(path.clone());
                let cached = self.cache.entry(path.clone()).or_default();
                let result = cached.refresh(provider, &path);
                if cached.session.skip {
                    continue;
                }
                let mut session = cached.session.clone();
                let mut live = false;
                if provider == "claude" {
                    let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    if let Some(state) = claude_live(&self.home, id, processes) {
                        live = true;
                        session.updated = session
                            .updated
                            .max(state["statusUpdatedAt"].as_u64().unwrap_or(0));
                        session.waits.clear();
                        match state["status"].as_str().unwrap_or("") {
                            "waiting" => {
                                let reason = state["waitingFor"].as_str().unwrap_or("");
                                let authorization =
                                    matches!(reason, "permission prompt" | "sandbox request");
                                session.wait(
                                    "live".into(),
                                    if authorization {
                                        "waiting_approval"
                                    } else {
                                        "waiting_input"
                                    },
                                    if authorization {
                                        "等待工具或沙箱授权"
                                    } else {
                                        "需要回答或确认"
                                    }
                                    .into(),
                                );
                            }
                            "busy" | "shell" => session.phase = "running".into(),
                            "idle" => session.end("completed"),
                            _ => {
                                live = false;
                            }
                        }
                    }
                }
                let mut snapshot =
                    session.snapshot(provider, modified, processes.alive(provider), live);
                if result.is_err() {
                    snapshot.state = "unknown".into();
                    snapshot.status = "日志读取失败".into();
                    snapshot.source = "记录不可读、格式不完整或超过读取上限".into();
                    snapshot.needs_attention = false;
                    snapshot.stats = snapshot.source.clone();
                }
                if snapshot.session_id.is_empty() {
                    snapshot.session_id = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                }
                if snapshot.project.is_empty() {
                    snapshot.project = project(
                        path.parent()
                            .and_then(|p| p.parent())
                            .unwrap_or(Path::new(""))
                            .to_str()
                            .unwrap_or(""),
                    );
                }
                sessions.push(snapshot);
            }
            let hooks = read_hooks(&self.data_dir, provider);
            let received = hooks
                .iter()
                .any(|(_, modified)| now_ms().saturating_sub(*modified) <= 900_000);
            // A recent hook is authoritative for the same session, even after logs update.
            for (record, modified) in hooks {
                let mut hook =
                    record
                        .session
                        .snapshot(provider, modified, processes.alive(provider), false);
                let age = now_ms().saturating_sub(modified);
                if age > 900_000
                    && !matches!(
                        hook.state.as_str(),
                        "completed" | "offline" | "interrupted" | "idle"
                    )
                {
                    continue;
                }
                if let Some(old) = sessions.iter().find(|s| s.session_id == hook.session_id) {
                    if old.source == "客户端实时状态"
                        && old.state != hook.state
                        && old.updated_at > modified.saturating_add(200)
                    {
                        continue;
                    }
                    if old.updated_at > modified.saturating_add(5000) {
                        continue;
                    }
                    if hook.activity.is_empty() {
                        hook.activity = old.activity.clone();
                    }
                    if hook.project.is_empty() {
                        hook.project = old.project.clone();
                    }
                    if hook.model.is_empty() {
                        hook.model = old.model.clone();
                    }
                }
                sessions.retain(|s| s.session_id != hook.session_id);
                hook.source = "Hook".into();
                hook.stats = format!(
                    "{} · Hook · 更新 {}",
                    hook.model,
                    chrono::DateTime::from_timestamp_millis(modified as i64)
                        .map(|t| t
                            .with_timezone(&chrono::Local)
                            .format("%H:%M:%S")
                            .to_string())
                        .unwrap_or_default()
                );
                sessions.push(hook);
            }
            let count = sessions.len();
            let mut best = sessions
                .into_iter()
                .max_by(|a, b| priority(a).cmp(&priority(b)))
                .unwrap_or_else(|| missing(provider, processes.alive(provider)));
            best.session_count = count;
            let (status, message) = hook_connection(&self.home, &self.data_dir, provider, received);
            best.hook_status = status.into();
            best.hook_message = message.into();
            all.push(best);
        }
        self.cache.retain(|p, _| selected.contains(p));
        all
    }
}
fn claude_live(home: &Path, id: &str, processes: &Processes) -> Option<Value> {
    for e in fs::read_dir(home.join(".claude/sessions"))
        .ok()?
        .flatten()
        .take(128)
    {
        if e.path().extension().is_none_or(|s| s != "json") {
            continue;
        }
        let Ok(bytes) = fs::read(e.path()) else {
            continue;
        };
        if bytes.len() > 64 * 1024 {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if v["sessionId"] == id
            && v["pid"]
                .as_u64()
                .is_some_and(|pid| processes.pids.contains(&(pid as u32)))
        {
            return Some(v);
        }
    }
    None
}

pub struct Monitor {
    value: Arc<Mutex<Vec<Snapshot>>>,
    processes: Arc<Mutex<Processes>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Monitor {
    pub fn start(processes: Processes, data_dir: PathBuf) -> Self {
        let home = std::env::var_os("TROFEO_AGENT_HOME")
            .or_else(|| std::env::var_os("HOME"))
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let value = Arc::new(Mutex::new(
            PROVIDERS.iter().map(|(id, _)| missing(id, false)).collect(),
        ));
        let shared = value.clone();
        let processes = Arc::new(Mutex::new(processes));
        let p = processes.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let worker = thread::spawn(move || {
            let mut reader = Reader::new(home, data_dir);
            while !s.load(Ordering::Relaxed) {
                let processes = p.lock().unwrap().clone();
                let next = reader.read(&processes);
                *shared.lock().unwrap() = next;
                for _ in 0..10 {
                    if s.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Self {
            value,
            processes,
            stop,
            worker: Some(worker),
        }
    }
    pub fn set_processes(&self, p: Processes) {
        *self.processes.lock().unwrap() = p;
    }
    pub fn current(&self) -> Vec<Snapshot> {
        self.value.lock().unwrap().clone()
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
pub fn demo() -> Vec<Snapshot> {
    PROVIDERS
        .iter()
        .enumerate()
        .map(|(i, (id, _))| {
            let mut session = Session {
                project: "trofeo-lcd · 示例".into(),
                activity: "正在构建 Agent 状态面板（模拟数据）".into(),
                model: "示例模型".into(),
                updated: now_ms(),
                ..Default::default()
            };
            if i == 1 {
                session.wait(
                    "demo".into(),
                    "waiting_approval",
                    "示例：等待执行构建命令的授权".into(),
                );
            } else if i == 2 {
                session.wait(
                    "demo".into(),
                    "waiting_input",
                    "示例：需要选择一个方案".into(),
                );
            } else {
                session.call(
                    "demo".into(),
                    "Bash".into(),
                    json!({"description":"示例：验证当前修改"}),
                );
            }
            let mut s = session.snapshot(id, now_ms(), true, false);
            s.source = "模拟数据".into();
            s.hook_status = "demo".into();
            s.hook_message = "模拟数据，不检查 Hook 安装".into();
            s
        })
        .collect()
}
pub fn insert(values: &mut BTreeMap<String, Value>, snapshots: &[Snapshot]) {
    insert_at(values, snapshots, now_ms());
}

/// A fresh event is evidence even without a named client process (CLI hooks may
/// outlive their parent). Invalid/expired events never contribute attention.
fn insert_at(values: &mut BTreeMap<String, Value>, snapshots: &[Snapshot], now: u64) {
    values.insert("agents.snapshots".into(), json!(snapshots));
    for s in snapshots {
        for (key, value) in [
            ("state", json!(s.state)),
            ("status", json!(s.status)),
            ("detail", json!(s.detail)),
            ("stats", json!(s.stats)),
            ("project", json!(s.project)),
            ("activity", json!(s.activity)),
            ("tool", json!(s.tool)),
            ("model", json!(s.model)),
            ("source", json!(s.source)),
            ("needs_attention", json!(s.needs_attention)),
            ("hook_status", json!(s.hook_status)),
            ("hook_message", json!(s.hook_message)),
        ] {
            values.insert(format!("agents.{}.{key}", s.provider), value);
        }
    }
    let mut candidates = snapshots.iter().filter(|s| PROVIDERS.iter().any(|p| p.0 == s.provider)).cloned().collect::<Vec<_>>();
    for s in &mut candidates {
        let ttl = match s.state.as_str() {
            "running" | "working" | "tool" | "thinking" | "reviewing" | "result" | "tool_result" => 120_000,
            "waiting_approval" | "waiting_input" => 900_000,
            "completed" | "error" | "interrupted" => 30_000,
            _ => u64::MAX,
        };
        // Live records are checked against a living owner on every collection.
        if s.source != "客户端实时状态" && now.saturating_sub(s.updated_at) > ttl {
            s.state = "stale".into();
        }
        s.needs_attention = matches!(s.state.as_str(), "waiting_approval" | "waiting_input");
    }
    let best = candidates.iter().filter(|s| priority(s).0 > 0).max_by(|a,b| priority(a).cmp(&priority(b)));
    let state = best.map(|s| s.state.as_str()).unwrap_or_else(|| {
        if candidates.iter().any(|s| s.state == "stale") { "stale" }
        else if candidates.iter().any(|s| s.state != "offline") { "unknown" }
        else { "offline" }
    });
    values.insert("agents.any.state".into(), json!(state));
    values.insert("agents.any.needs_attention".into(), json!(best.is_some_and(|s| s.needs_attention)));
    values.insert("agents.any.provider".into(), json!(best.map(|s| s.provider.as_str()).unwrap_or("")));
    values.insert("agents.any.updated_at".into(), json!(best.map(|s| s.updated_at).unwrap_or(0)));
}

#[derive(Serialize, Deserialize)]
struct HookRecord {
    provider: String,
    session: Session,
}
fn hash(value: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    format!("{:016x}", h.finish())
}
fn read_hooks(dir: &Path, provider: &str) -> Vec<(HookRecord, u64)> {
    let mut records = vec![];
    if let Ok(entries) = fs::read_dir(dir.join("agent-hooks").join(provider)) {
        for entry in entries.flatten().take(256) {
            let p = entry.path();
            if p.extension().is_none_or(|s| s != "json") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > 64 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(&p) else {
                continue;
            };
            if let Ok(record) = serde_json::from_slice::<HookRecord>(&bytes) {
                if record.provider == provider {
                    records.push((record, meta.modified().map(epoch_ms).unwrap_or(0)));
                }
            }
        }
    }
    records
}
impl Session {
    fn hook(&mut self, provider: &str, event: &str, v: &Value) {
        if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
            self.project = project(cwd);
        }
        let tool = text(v, "tool_name");
        let id = text(v, "tool_use_id");
        let permission_key = if id.is_empty() {
            format!("permission:{tool}:{}", hash(&v["tool_input"].to_string()))
        } else {
            format!("permission:id:{id}")
        };
        match event {
            "SessionStart" => self.end("idle"),
            "UserPromptSubmit" => {
                self.start();
                self.activity = text(v, "prompt");
            }
            "PreToolUse" => self.call(
                if id.is_empty() {
                    tool.clone()
                } else {
                    id.clone()
                },
                tool.clone(),
                v["tool_input"].clone(),
            ),
            "PermissionRequest" => {
                // Codex fires before auto-review routing. Do not falsely say the user must act.
                let user = provider != "codex"
                    || v["requires_user_input"] == true
                    || v["approval_route"] == "user"
                    || v["approvals_reviewer"] == "user";
                self.wait(
                    permission_key,
                    if user {
                        "waiting_approval"
                    } else {
                        "reviewing"
                    },
                    if user {
                        format!("{tool} · {}", tool_description(&tool, &v["tool_input"]))
                    } else {
                        format!(
                            "请求授权 · {tool} · {}",
                            tool_description(&tool, &v["tool_input"])
                        )
                    },
                );
            }
            "PostToolUse" | "PostToolUseFailure" => {
                self.result(if id.is_empty() { &tool } else { &id });
                self.waits.remove(&permission_key);
                self.waits.remove("notification:permission");
            }
            "Notification" => match v["notification_type"].as_str().unwrap_or("") {
                "permission_prompt" => self.wait(
                    "notification:permission".into(),
                    "waiting_approval",
                    format!("等待授权：{tool}"),
                ),
                "idle_prompt" | "elicitation_dialog" => self.wait(
                    "notification:input".into(),
                    "waiting_input",
                    "需要输入或回答问题".into(),
                ),
                _ => {}
            },
            "Elicitation" => self.wait(
                "elicitation".into(),
                "waiting_input",
                "需要回答外部工具的问题".into(),
            ),
            "ElicitationResult" => {
                self.waits.remove("elicitation");
                self.waits.remove("notification:input");
            }
            "Stop" => {
                let last = text(v, "last_assistant_message");
                if !last.is_empty() {
                    self.activity = last;
                }
                self.end("completed");
            }
            "StopFailure" => self.end("error"),
            "Interrupt" => self.end("interrupted"),
            "SessionEnd" => self.end("offline"),
            _ => {}
        }
        self.updated = now_ms();
        self.source = "Hook".into();
    }
}
/// A passive command hook: writes only bounded state and never emits an approval decision.
pub fn receive_hook(provider: &str, dir: &Path, input: &Value) -> anyhow::Result<()> {
    anyhow::ensure!(
        PROVIDERS.iter().any(|p| p.0 == provider),
        "Unsupported agent provider"
    );
    let event = input
        .get("hook_event_name")
        .or_else(|| input.get("event"))
        .and_then(Value::as_str)
        .unwrap_or("");
    anyhow::ensure!(
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest",
            "PostToolUse",
            "PostToolUseFailure",
            "Notification",
            "Elicitation",
            "ElicitationResult",
            "Stop",
            "StopFailure",
            "Interrupt",
            "SessionEnd"
        ]
        .contains(&event),
        "Unsupported hook event"
    );
    let id = input
        .get("session_id")
        .or_else(|| input.get("sessionId"))
        .or_else(|| input.get("thread_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Hook requires a session_id"))?;
    anyhow::ensure!(id.len() <= 256, "Session ID too long");
    // Isolate subagents from the parent rather than overwriting its lifecycle.
    let id = if let Some(agent) = input
        .get("agent_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        format!("{id}:{}", clean(agent))
    } else {
        id.to_string()
    };
    let folder = dir.join("agent-hooks").join(provider);
    fs::create_dir_all(&folder)?;
    let key = hash(&id);
    let path = folder.join(format!("{key}.json"));
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(format!("{key}.lock")))?;
    let began = std::time::Instant::now();
    while fs2::FileExt::try_lock_exclusive(&lock).is_err() {
        anyhow::ensure!(
            began.elapsed() < Duration::from_millis(150),
            "Agent hook busy"
        );
        thread::sleep(Duration::from_millis(5));
    }
    let mut session = fs::read(&path)
        .ok()
        .filter(|b| b.len() < 64 * 1024)
        .and_then(|b| serde_json::from_slice::<HookRecord>(&b).ok())
        .map(|r| r.session)
        .unwrap_or_default();
    session.id = id;
    session.hook(provider, event, input);
    anyhow::ensure!(
        session.tools.len() < 128 && session.waits.len() < 128,
        "Too many pending tools"
    );
    let bytes = serde_json::to_vec(&HookRecord {
        provider: provider.into(),
        session,
    })?;
    anyhow::ensure!(bytes.len() <= 64 * 1024, "Agent hook record too large");
    let temp = folder.join(format!("{key}-{}.tmp", rand::random::<u64>()));
    fs::write(&temp, bytes)?;
    fs::rename(temp, path)?;
    Ok(())
}
pub fn hook_stdin(provider: &str, dir: &Path) -> anyhow::Result<()> {
    let mut bytes = vec![];
    std::io::stdin()
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() <= 1024 * 1024, "Hook payload too large");
    let value = serde_json::from_slice::<Value>(&bytes)?;
    receive_hook(provider, dir, &value)
}
/// Produces a reviewable config fragment, without altering other clients' configuration.
#[cfg(not(windows))]
fn hook_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
#[cfg(windows)]
fn hook_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\\\""))
}
pub fn hook_config(provider: &str, exe: &Path, dir: &Path, app: bool) -> anyhow::Result<Value> {
    anyhow::ensure!(
        matches!(provider, "codex" | "claude"),
        "Native hook configuration is available for Codex and Claude Code"
    );
    let command = format!(
        "{} {} --provider {} --data-dir {}",
        hook_quote(&exe.to_string_lossy()),
        if app { "--agent-hook" } else { "agent-hook" },
        provider,
        hook_quote(&dir.to_string_lossy())
    );
    let mut events = vec![
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PermissionRequest",
        "PostToolUse",
        "Stop",
        "SessionEnd",
    ];
    if provider == "claude" {
        events.extend([
            "PostToolUseFailure",
            "Notification",
            "Elicitation",
            "ElicitationResult",
            "StopFailure",
        ]);
    } else {
        events.push("Interrupt");
    }
    let hooks = events
        .into_iter()
        .map(|event| {
            (
                event.to_string(),
                json!([{"hooks":[{"type":"command","command":command,"timeout":2}]}]),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    Ok(
        json!({"provider":provider,"target":if provider=="codex"{"~/.codex/hooks.json"}else{"~/.claude/settings.json"},"command":command,"config":{"hooks":hooks}}),
    )
}
/// Merge only this Studio target's command hooks, preserving all unrelated settings.
pub fn install_hooks(
    provider: &str,
    exe: &Path,
    dir: &Path,
    home: &Path,
    app: bool,
) -> anyhow::Result<Value> {
    use anyhow::{ensure, Context};
    #[derive(Default, Serialize, Deserialize)]
    struct Config {
        #[serde(default)]
        hooks: BTreeMap<String, Vec<Group>>,
        #[serde(flatten)]
        other: BTreeMap<String, Value>,
    }
    #[derive(Serialize, Deserialize)]
    struct Group {
        hooks: Vec<Entry>,
        #[serde(flatten)]
        other: BTreeMap<String, Value>,
    }
    #[derive(Serialize, Deserialize)]
    struct Entry {
        #[serde(skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(flatten)]
        other: BTreeMap<String, Value>,
    }
    let generated = hook_config(provider, exe, dir, app)?;
    let configured_path = home.join(if provider == "codex" {
        ".codex/hooks.json"
    } else {
        ".claude/settings.json"
    });
    let path = if configured_path.exists() {
        fs::canonicalize(&configured_path)?
    } else {
        configured_path
    };
    let original = match File::open(&path) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(1_048_577).read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() <= 1_048_576,
                "客户端配置超过大小限制，未修改原文件"
            );
            Some(bytes)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).context("无法读取客户端配置，未修改原文件"),
    };
    let mut config = match &original {
        Some(bytes) => serde_json::from_slice::<Config>(bytes)
            .map_err(|_| anyhow::anyhow!("客户端配置格式不正确，未修改原文件"))?,
        None => Config::default(),
    };
    let before = serde_json::to_value(&config)?;
    let target = format!("--data-dir {}", hook_quote(&dir.to_string_lossy()));
    let provider_flag = format!("--provider {provider}");
    for groups in config.hooks.values_mut() {
        groups.retain_mut(|group| {
            let old_len = group.hooks.len();
            group.hooks.retain(|entry| {
                !entry.command.as_ref().is_some_and(|command| {
                    command.contains("trofeo-studio")
                        && command.contains("agent-hook")
                        && command.contains(&provider_flag)
                        && command.contains(&target)
                })
            });
            old_len == 0 || !group.hooks.is_empty()
        });
    }
    let command = generated["command"].as_str().unwrap();
    for event in generated["config"]["hooks"].as_object().unwrap().keys() {
        config.hooks.entry(event.clone()).or_default().push(Group {
            hooks: vec![Entry {
                command: Some(command.into()),
                other: BTreeMap::from([
                    ("type".into(), json!("command")),
                    ("timeout".into(), json!(2)),
                ]),
            }],
            other: BTreeMap::new(),
        });
    }
    if serde_json::to_value(&config)? == before {
        return Ok(
            json!({"provider":provider,"target":path,"changed":false,"backup":null,"message":"Hook 已安装，无需重复添加；请在客户端启用或信任，并开始新会话。"}),
        );
    }
    let mut bytes = serde_json::to_vec_pretty(&config)?;
    bytes.push(b'\n');
    ensure!(
        bytes.len() <= 1_048_576,
        "合并后的配置超过大小限制，未修改原文件"
    );
    let backup = if let Some(original) = &original {
        let folder = dir.join("backups/hooks");
        fs::create_dir_all(&folder)?;
        let backup = folder.join(format!(
            "{provider}-{}-{:08x}.json",
            chrono::Utc::now().format("%Y%m%d-%H%M%S"),
            rand::random::<u32>()
        ));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&backup)?;
        file.write_all(original)?;
        file.sync_all()?;
        Some(backup)
    } else {
        None
    };
    fs::create_dir_all(path.parent().context("客户端配置缺少父目录")?)?;
    ensure!(
        fs::read(&path).ok() == original,
        "客户端配置刚被其他程序修改，请重试"
    );
    let temporary = path.with_extension(format!("trofeo-{:016x}.tmp", rand::random::<u64>()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    if let Ok(metadata) = fs::metadata(&path) {
        file.set_permissions(metadata.permissions())?;
    }
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, &path)?;
    Ok(
        json!({"provider":provider,"target":path,"changed":true,"backup":backup,"message":"Hook 配置已自动安装；请在客户端启用或信任，并开始新会话。"}),
    )
}
/// Both the GUI executable and CLI can be invoked by client hooks without launching Studio.
/// Fail open with no stdout, so monitoring cannot approve, deny or block the client's action.
pub fn hook_cli(args: &[String]) -> bool {
    let mode = args.first().map(String::as_str).unwrap_or("");
    if !matches!(
        mode,
        "agent-hook" | "--agent-hook" | "agent-hooks-config" | "--agent-hooks-config"
    ) {
        return false;
    }
    let result = (|| -> anyhow::Result<()> {
        let mut provider = "codex".to_string();
        let mut dir = super::server::default_data_dir();
        let mut args = args.iter().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--provider" => {
                    provider = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("Missing provider"))?
                        .clone()
                }
                "--data-dir" => {
                    dir = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("Missing data directory"))?
                        .into()
                }
                _ => anyhow::bail!("Unknown hook argument"),
            }
        }
        if mode.ends_with("config") {
            let exe = std::env::current_exe()?;
            let app = mode.starts_with("--");
            println!(
                "{}",
                serde_json::to_string_pretty(&hook_config(&provider, &exe, &dir, app)?["config"])?
            );
        } else {
            hook_stdin(&provider, &dir)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        eprintln!("Trofeo agent monitor: {e}");
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn any_activity_priority_ties_expiry_and_offline_are_deterministic() {
        use super::*;
        let now = 2_000_000;
        let mut snapshots = Vec::new();
        for (provider, state, age) in [("dsh","waiting_approval",0), ("codex","thinking",20), ("kimi","completed",0), ("claude","error",0), ("cursor","reviewing",30)] {
            let mut s = missing(provider, false);
            s.state=state.into(); s.updated_at=now-age; s.needs_attention=true;
            snapshots.push(s);
        }
        let mut values=BTreeMap::new();
        for _ in 0..5 {
            insert_at(&mut values,&snapshots,now);
            assert_eq!(values["agents.any.state"],"reviewing");
            assert_eq!(values["agents.any.needs_attention"],false);
            assert_eq!(values["agents.any.provider"],"cursor");
            snapshots.rotate_left(1);
        }
        snapshots.retain(|s| !matches!(s.state.as_str(),"thinking"|"reviewing"));
        insert_at(&mut values,&snapshots,now);
        assert_eq!(values["agents.any.state"],"waiting_approval");
        assert_eq!(values["agents.any.needs_attention"],true);
        snapshots.retain(|s| s.state!="waiting_approval");
        insert_at(&mut values,&snapshots,now);
        assert_eq!(values["agents.any.state"],"error");
        insert_at(&mut values,&snapshots,now+30_001);
        assert_eq!(values["agents.any.state"],"stale");
        assert_eq!(values["agents.any.needs_attention"],false);
        for (state, ttl) in [("running",120_000),("thinking",120_000),("reviewing",120_000),("waiting_input",900_000),("completed",30_000)] {
            let mut s=missing("codex",false); s.state=state.into(); s.updated_at=now;
            insert_at(&mut values,&[s.clone()],now+ttl);
            assert_eq!(values["agents.any.state"],state);
            insert_at(&mut values,&[s],now+ttl+1);
            assert_eq!(values["agents.any.state"],"stale");
        }
        let mut a=missing("codex",false); a.state="running".into(); a.updated_at=now;
        let mut b=a.clone(); b.provider="kimi".into();
        for list in [vec![a.clone(),b.clone()],vec![b,a]] {
            insert_at(&mut values,&list,now);
            assert_eq!(values["agents.any.provider"],"kimi");
        }
        insert_at(&mut values,&[missing("codex",false)],now);
        assert_eq!(values["agents.any.state"],"offline");
        insert_at(&mut values,&[missing("codex",true)],now);
        assert_eq!(values["agents.any.state"],"unknown");
        insert_at(&mut values,&[],now);
        assert_eq!(values["agents.any.state"],"offline");
        assert_eq!(values["agents.any.needs_attention"],false);
    }

    #[test]
    fn multiple_sessions_of_one_provider_do_not_hide_activity() {
        use super::*;
        let temp=Temp::new();
        let data=temp.0.join("data");
        receive_hook("codex",&data,&json!({"session_id":"busy","hook_event_name":"PreToolUse","tool_name":"Bash","tool_use_id":"t"})).unwrap();
        receive_hook("codex",&data,&json!({"session_id":"wait","hook_event_name":"PermissionRequest","tool_name":"Bash","requires_user_input":true})).unwrap();
        receive_hook("codex",&data,&json!({"session_id":"done","hook_event_name":"Stop"})).unwrap();
        let all=Reader::new(temp.0.join("empty-home"),data).read(&Processes::default());
        let codex=all.iter().find(|s|s.provider=="codex").unwrap();
        assert_eq!(codex.state,"running"); assert_eq!(codex.session_count,3);
        let mut values=BTreeMap::new(); insert(&mut values,&all);
        assert_eq!(values["agents.any.state"],"running");
        assert_eq!(values["agents.any.needs_attention"],false);
    }
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("trofeo-agents-{}", rand::random::<u64>()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn state(s: &Session, p: &str) -> String {
        s.snapshot(p, now_ms(), true, false).state
    }
    fn event(s: &mut Session, p: &str, v: Value) {
        s.line(p, &v, now_ms());
    }
    #[test]
    fn kimi_uses_real_interaction_requests_and_clears_only_resolved_waits() {
        let mut s = Session::default();
        event(
            &mut s,
            "kimi",
            json!({"type":"turn.prompt","input":[{"type":"text","text":"检查编译结果"}]}),
        );
        event(&mut s, "kimi", json!({"type":"agent.turn.started"}));
        assert_eq!(s.activity, "检查编译结果");
        event(
            &mut s,
            "kimi",
            json!({"type":"context.append_loop_event","event":{"type":"tool.call","toolCallId":"tool1","name":"Bash","args":{"description":"运行测试"}}}),
        );
        event(
            &mut s,
            "kimi",
            json!({"type":"interaction.request","id":"host","kind":"user_tool","request":{"name":"Bash"}}),
        );
        assert_eq!(state(&s, "kimi"), "running");
        event(
            &mut s,
            "kimi",
            json!({"type":"interaction.request","id":"a1","kind":"approval","request":{"toolName":"Bash"}}),
        );
        event(
            &mut s,
            "kimi",
            json!({"type":"interaction.request","id":"q1","kind":"question"}),
        );
        assert_eq!(state(&s, "kimi"), "waiting_approval");
        event(
            &mut s,
            "kimi",
            json!({"type":"interaction.resolved","id":"a1"}),
        );
        assert_eq!(state(&s, "kimi"), "waiting_input");
        event(
            &mut s,
            "kimi",
            json!({"type":"interaction.resolved","id":"q1"}),
        );
        assert_eq!(state(&s, "kimi"), "running");
        event(&mut s, "kimi", json!({"type":"turn.ended"}));
        assert_eq!(state(&s, "kimi"), "completed");
    }
    #[test]
    fn codex_lifecycle_ignores_approval_words_in_messages_and_hidden_reasoning() {
        let mut s = Session::default();
        event(
            &mut s,
            "codex",
            json!({"type":"session_meta","payload":{"id":"session","cwd":"/workspace/demo"}}),
        );
        event(
            &mut s,
            "codex",
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
        );
        event(
            &mut s,
            "codex",
            json!({"type":"response_item","payload":{"type":"reasoning","text":"HIDDEN_REASONING"}}),
        );
        event(
            &mut s,
            "codex",
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"讨论 approval_request 字段"}]}}),
        );
        assert_eq!(state(&s, "codex"), "thinking");
        assert!(!s.activity.contains("HIDDEN"));
        event(
            &mut s,
            "codex",
            json!({"type":"event_msg","payload":{"type":"exec_approval_request","call_id":"a"}}),
        );
        assert_eq!(state(&s, "codex"), "waiting_approval");
        event(
            &mut s,
            "codex",
            json!({"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"检查完成"}}),
        );
        assert_eq!(state(&s, "codex"), "completed");
        assert_eq!(s.project, "demo");
        assert_eq!(s.activity, "检查完成");
    }
    #[test]
    fn dsh_compressed_events_show_approval_and_resume_after_decision() {
        let temp = Temp::new();
        let path = temp.0.join("session.v4.jsonl.zstd");
        let rows = [
            json!({"type":"session","id":"main","cwd":"/workspace/dsh-project","delegationDepth":0}),
            json!({"type":"turn/start","data":{"turn":1}}),
            json!({"type":"tool/call","data":{"callId":"t","name":"bash","arguments":"{\"command\":\"PRIVATE_COMMAND\",\"description\":\"运行验证\"}"}}),
            json!({"type":"approval/asked","data":{"id":"a","toolName":"bash","callId":"t"}}),
        ];
        let lines = rows
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(
            &path,
            zstd::stream::encode_all(lines.as_bytes(), 1).unwrap(),
        )
        .unwrap();
        let mut cached = Cached::default();
        cached.refresh("dsh", &path).unwrap();
        assert_eq!(state(&cached.session, "dsh"), "waiting_approval");
        assert_eq!(cached.session.project, "dsh-project");
        assert!(!serde_json::to_string(&cached.session)
            .unwrap()
            .contains("PRIVATE_COMMAND"));
        event(
            &mut cached.session,
            "dsh",
            json!({"type":"approval/decided","data":{"id":"a","outcome":"approved"}}),
        );
        assert_eq!(state(&cached.session, "dsh"), "running");
        event(
            &mut cached.session,
            "dsh",
            json!({"type":"turn/end","data":{"reason":{"kind":"cancelled"}}}),
        );
        assert_eq!(state(&cached.session, "dsh"), "interrupted");
    }
    #[test]
    fn hooks_persist_passive_state_without_raw_tool_input_and_keep_parallel_waits() {
        let temp = Temp::new();
        let send = |event: &str, extra: Value| {
            let mut v = json!({"session_id":"../session","cwd":"/workspace/demo","hook_event_name":event,"tool_name":"Bash","tool_use_id":"t","tool_input":{"command":"SECRET_TOKEN=private","description":"构建项目"}});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            receive_hook("claude", &temp.0, &v).unwrap();
        };
        send("UserPromptSubmit", json!({"prompt":"实现组件"}));
        send("PreToolUse", json!({}));
        send("PermissionRequest", json!({}));
        send(
            "PreToolUse",
            json!({"tool_use_id":"other","tool_name":"Read","tool_input":{"file_path":"/tmp/one.rs"}}),
        );
        send(
            "PostToolUse",
            json!({"tool_use_id":"other","tool_name":"Read","tool_input":{"file_path":"/tmp/one.rs"}}),
        );
        let records = read_hooks(&temp.0, "claude");
        assert_eq!(records.len(), 1);
        assert_eq!(state(&records[0].0.session, "claude"), "waiting_approval");
        let stored = serde_json::to_string(&records[0].0).unwrap();
        assert!(!stored.contains("SECRET_TOKEN"));
        assert!(!stored.contains("command"));
        send("PostToolUse", json!({}));
        assert_eq!(
            state(&read_hooks(&temp.0, "claude")[0].0.session, "claude"),
            "thinking"
        );
        send("Stop", json!({"last_assistant_message":"构建完成"}));
        assert_eq!(
            state(&read_hooks(&temp.0, "claude")[0].0.session, "claude"),
            "completed"
        );
        assert!(!temp.0.join("session.json").exists());
    }
    #[test]
    fn tool_result_without_input_clears_only_the_matching_permission() {
        let mut s = Session::default();
        for id in ["first", "second"] {
            s.hook(
                "claude",
                "PermissionRequest",
                &json!({"tool_use_id":id,"tool_name":"Bash","tool_input":{"description":"test"}}),
            );
        }
        s.hook(
            "claude",
            "PostToolUse",
            &json!({"tool_use_id":"first","tool_name":"Bash"}),
        );
        assert_eq!(state(&s, "claude"), "waiting_approval");
        assert_eq!(s.waits.len(), 1);
        s.hook(
            "claude",
            "PostToolUseFailure",
            &json!({"tool_use_id":"second","tool_name":"Bash"}),
        );
        assert_eq!(state(&s, "claude"), "thinking");
        s.call(
            "question".into(),
            "functions.request_user_input_async".into(),
            json!({}),
        );
        assert_eq!(state(&s, "codex"), "waiting_input");
        s.result("question");
        assert_eq!(state(&s, "codex"), "thinking");
    }
    #[test]
    fn codex_hook_review_is_not_a_user_prompt_until_the_route_is_known() {
        let mut s = Session::default();
        let payload = json!({"tool_name":"Bash","tool_input":{}});
        s.hook("codex", "PermissionRequest", &payload);
        let snapshot = s.snapshot("codex", now_ms(), true, false);
        assert_eq!(snapshot.state, "reviewing");
        assert!(!snapshot.needs_attention);
        s.hook(
            "codex",
            "PermissionRequest",
            &json!({"tool_name":"Bash","tool_input":{},"requires_user_input":true}),
        );
        assert!(s.snapshot("codex", now_ms(), true, false).needs_attention);
        s.hook("codex", "Interrupt", &json!({}));
        assert!(s.waits.is_empty());
        assert_eq!(state(&s, "codex"), "interrupted");
    }
    #[test]
    fn claude_live_requires_a_living_owner_and_does_not_accept_orphaned_records() {
        let temp = Temp::new();
        let dir = temp.0.join(".claude/sessions");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("42.json"),
            json!({"sessionId":"s","pid":42,"status":"waiting","waitingFor":"permission prompt"})
                .to_string(),
        )
        .unwrap();
        assert!(claude_live(&temp.0, "s", &Processes::default()).is_none());
        let p = Processes {
            pids: [42].into_iter().collect(),
            ..Default::default()
        };
        assert_eq!(claude_live(&temp.0, "s", &p).unwrap()["status"], "waiting");
        let mut s = Session::default();
        event(
            &mut s,
            "claude",
            json!({"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":"PRIVATE"},{"type":"text","text":"完成"}]}}),
        );
        assert_eq!(s.activity, "完成");
        assert_eq!(state(&s, "claude"), "completed");
    }
    #[test]
    fn incremental_logs_handle_partial_lines_truncation_and_oversize_outputs() {
        let mut cached = Cached::default();
        let line = json!({"type":"event_msg","payload":{"type":"task_started"}}).to_string() + "\n";
        cached.bytes("codex", &line.as_bytes()[..7], now_ms());
        assert!(cached.session.phase.is_empty());
        cached.bytes("codex", &line.as_bytes()[7..], now_ms());
        assert_eq!(state(&cached.session, "codex"), "thinking");
        cached.bytes("codex", &vec![b'x'; MAX_LINE + 100], now_ms());
        cached.bytes("codex", b"\n", now_ms());
        cached.bytes(
            "codex",
            (json!({"type":"event_msg","payload":{"type":"task_complete"}}).to_string() + "\n")
                .as_bytes(),
            now_ms(),
        );
        assert_eq!(state(&cached.session, "codex"), "completed");
        let temp = Temp::new();
        let path = temp.0.join("session.jsonl");
        fs::write(&path, line.repeat(5)).unwrap();
        cached = Cached::default();
        cached.refresh("codex", &path).unwrap();
        fs::write(
            &path,
            "{\"type\":\"event_msg\",\"payload\":{\"type\":\"turn_aborted\"}}\n",
        )
        .unwrap();
        cached.refresh("codex", &path).unwrap();
        assert_eq!(state(&cached.session, "codex"), "interrupted");
    }
    #[test]
    fn hook_source_outranks_same_session_log_and_busy_sessions_outrank_waits() {
        let temp = Temp::new();
        let home = temp.0.join("home");
        let data = temp.0.join("data");
        let path = home.join(".codex/sessions/2026/11/30");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("one.jsonl"),"{\"type\":\"session_meta\",\"payload\":{\"id\":\"one\",\"cwd\":\"/test/demo\"}}\n{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_started\"}}\n").unwrap();
        receive_hook("codex",&data,&json!({"session_id":"one","hook_event_name":"PermissionRequest","tool_name":"Bash","requires_user_input":true})).unwrap();
        let mut reader = Reader::new(home, data);
        let snapshots = reader.read(&Processes::default());
        let codex = snapshots.iter().find(|s| s.provider == "codex").unwrap();
        assert_eq!(codex.state, "waiting_approval");
        assert_eq!(codex.source, "Hook");
        assert_eq!(codex.session_count, 1);
        assert_eq!(codex.project, "demo");
        let mut busy = codex.clone();
        busy.state = "running".into();
        busy.updated_at += 1000;
        assert!(priority(codex) < priority(&busy));
    }
    #[test]
    fn hook_connection_distinguishes_configuration_events_and_unreadable_settings() {
        let temp = Temp::new();
        let home = temp.0.join("home");
        let data = temp.0.join("user's studio data");
        assert_eq!(
            hook_connection(&home, &data, "codex", false).0,
            "not_installed"
        );
        assert_eq!(
            hook_connection(&home, &data, "kimi", false).0,
            "not_required"
        );
        for provider in ["codex", "claude"] {
            let path = home.join(if provider == "codex" {
                ".codex/hooks.json"
            } else {
                ".claude/settings.json"
            });
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, r#"{"env":{"EXAMPLE_SECRET":"not-exported"},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"other-monitor"}]}]}}"#).unwrap();
            assert_eq!(
                hook_connection(&home, &data, provider, false).0,
                "not_installed"
            );
            let config = hook_config(
                provider,
                Path::new("/tmp/Trofeo Studio/trofeo-studio-app"),
                &data,
                true,
            )
            .unwrap();
            let bytes = serde_json::to_vec(&config["config"]).unwrap();
            fs::write(&path, &bytes).unwrap();
            assert_eq!(
                hook_connection(&home, &data, provider, false).0,
                "configured"
            );
            assert_eq!(
                hook_connection(&home, &temp.0.join("other"), provider, false).0,
                "not_installed"
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
            fs::write(&path, "invalid JSON").unwrap();
            assert_eq!(
                hook_connection(&home, &data, provider, false).0,
                "unreadable"
            );
            assert_eq!(hook_connection(&home, &data, provider, true).0, "connected");
            fs::write(&path, &bytes).unwrap();
        }
        let snapshots = Reader::new(home, data).read(&Processes::default());
        assert_eq!(
            snapshots
                .iter()
                .find(|s| s.provider == "codex")
                .unwrap()
                .hook_status,
            "configured"
        );
        assert!(!serde_json::to_string(&snapshots)
            .unwrap()
            .contains("not-exported"));
        assert!(demo().iter().all(|s| s.hook_status == "demo"));
    }
    #[test]
    fn hook_config_quotes_paths_and_contains_only_passive_commands() {
        let config = hook_config(
            "claude",
            Path::new("/tmp/it's Studio.app/bin"),
            Path::new("/tmp/user data"),
            true,
        )
        .unwrap();
        let command = config["command"].as_str().unwrap();
        assert!(command.contains("'\\''"));
        assert!(command.contains("--agent-hook"));
        assert!(config["config"]["hooks"]["PermissionRequest"].is_array());
        assert!(!config.to_string().contains("permissionDecision"));
        assert!(!config.to_string().contains("behavior"));
        assert!(hook_config("unsupported", Path::new("x"), Path::new("y"), false).is_err());
    }
    #[test]
    fn hook_install_preserves_settings_and_other_hooks_with_exact_backup() {
        for provider in ["codex", "claude"] {
            let temp = Temp::new();
            let home = temp.0.join("home");
            let data = temp.0.join("Studio data");
            let old_exe = Path::new("/old/trofeo-studio");
            let exe = Path::new("/new/trofeo-studio-app");
            let generated = hook_config(provider, old_exe, &data, false).unwrap();
            let foreign = hook_config(provider, old_exe, &temp.0.join("other"), false).unwrap();
            let path = home.join(if provider == "codex" {
                ".codex/hooks.json"
            } else {
                ".claude/settings.json"
            });
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let original = json!({
                "model":"keep-model", "permissions":{"allow":["Read"],"deny":["Bash"]},
                "hooks":{
                    "Stop":[{"matcher":"*","custom":"keep-group","hooks":[
                        {"type":"command","command":"printf custom","async":true},
                        {"type":"prompt","prompt":"keep-prompt"},
                        {"type":"command","command":generated["command"]},
                        {"type":"command","command":foreign["command"]}
                    ]}],
                    "CustomEvent":[{"hooks":[],"description":"keep-empty"}]
                }
            });
            let original_bytes = serde_json::to_vec(&original).unwrap();
            fs::write(&path, &original_bytes).unwrap();
            let result = install_hooks(provider, exe, &data, &home, true).unwrap();
            assert_eq!(result["changed"], true);
            assert_eq!(
                fs::read(result["backup"].as_str().unwrap()).unwrap(),
                original_bytes
            );
            let bytes = fs::read(&path).unwrap();
            let installed: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(installed["model"], original["model"]);
            assert_eq!(installed["permissions"], original["permissions"]);
            assert_eq!(
                installed["hooks"]["CustomEvent"],
                original["hooks"]["CustomEvent"]
            );
            let group = &installed["hooks"]["Stop"][0];
            assert_eq!(group["matcher"], "*");
            assert_eq!(group["custom"], "keep-group");
            assert_eq!(
                group["hooks"],
                json!([
                    {"type":"command","command":"printf custom","async":true},
                    {"type":"prompt","prompt":"keep-prompt"},
                    {"type":"command","command":foreign["command"]}
                ])
            );
            let expected = hook_config(provider, exe, &data, true).unwrap();
            for (event, groups) in expected["config"]["hooks"].as_object().unwrap() {
                let own: Vec<_> = installed["hooks"][event]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|group| group["hooks"][0]["command"] == expected["command"])
                    .collect();
                assert_eq!(own.len(), 1);
                assert_eq!(*own[0], groups[0]);
            }
            assert!(
                !String::from_utf8_lossy(&bytes).contains(generated["command"].as_str().unwrap())
            );
            assert_eq!(
                hook_connection(&home, &data, provider, false).0,
                "configured"
            );
            let again = install_hooks(provider, exe, &data, &home, true).unwrap();
            assert_eq!(again["changed"], false);
            assert!(again["backup"].is_null());
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(fs::read_dir(data.join("backups/hooks")).unwrap().count(), 1);
        }
    }
    #[test]
    fn hook_install_creates_missing_config_and_rejects_invalid_without_writes() {
        let temp = Temp::new();
        let home = temp.0.join("home");
        let data = temp.0.join("data");
        let exe = Path::new("/fixture/trofeo-studio");
        for (provider, target) in [
            ("codex", ".codex/hooks.json"),
            ("claude", ".claude/settings.json"),
        ] {
            let result = install_hooks(provider, exe, &data, &home, false).unwrap();
            assert_eq!(result["changed"], true);
            assert!(result["backup"].is_null());
            let path = home.join(target);
            let config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(
                config,
                hook_config(provider, exe, &data, false).unwrap()["config"]
            );
            for invalid in [
                b"not json".to_vec(),
                br#"{"hooks":[]}"#.to_vec(),
                br#"{"hooks":{"Stop":[{"hooks":"invalid"}]}}"#.to_vec(),
                vec![b' '; 1_048_577],
            ] {
                fs::write(&path, &invalid).unwrap();
                assert!(install_hooks(provider, exe, &data, &home, false).is_err());
                assert_eq!(fs::read(&path).unwrap(), invalid);
                assert!(!data.join("backups").exists());
            }
        }
        assert!(install_hooks("kimi", exe, &data, &home, false).is_err());
    }
    #[test]
    fn old_unresolved_logs_become_unknown_and_demo_events_are_explicit() {
        let mut s = Session::default();
        s.wait("a".into(), "waiting_approval", "old".into());
        let snapshot = s.snapshot("kimi", now_ms() - 901_000, true, false);
        assert_eq!(snapshot.state, "unknown");
        assert!(!snapshot.needs_attention);
        let demo = demo();
        assert_eq!(demo.len(), 5);
        assert!(demo.iter().all(|s| s.source == "模拟数据"));
        assert!(demo.iter().any(|s| s.state == "waiting_approval"));
    }
}
