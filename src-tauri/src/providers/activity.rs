use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::Value;
use walkdir::WalkDir;

use crate::models::{ProviderActivity, SessionActivity, TaskCompletedEvent};
use crate::providers::home_dir;

const WORKING_IDLE_SECS: u64 = 180;
const ANTIGRAVITY_FALLBACK_WORKING_SECS: u64 = 90;
const GEMINI_WORKING_IDLE_SECS: u64 = 120;
const RECENT_WINDOW_SECS: u64 = 15 * 60;
const FRESH_COMPLETION_NOTIFY_SECS: i64 = 60;
const TAIL_BYTES: u64 = 36 * 1024;
const HEAD_BYTES: usize = 24 * 1024;
const INDEX_TAIL_BYTES: u64 = 64 * 1024;

pub fn provider_display_name(provider_id: &str) -> &'static str {
    match provider_id {
        "claude" => "Claude Code",
        "codex" => "OpenAI Codex",
        "antigravity" => "Antigravity",
        "gemini" => "Gemini",
        "grok" => "Grok",
        "copilot" => "GitHub Copilot",
        _ => "AI 조교",
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let cleaned: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = cleaned.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn path_basename(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn looks_like_hash(s: &str) -> bool {
    s.len() >= 24 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn read_file_tail(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes);
    if start > 0 {
        file.seek(SeekFrom::Start(start)).ok()?;
    }
    let mut buf = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut buf).ok()?;
    let mut text = String::from_utf8_lossy(&buf).to_string();
    if start > 0 {
        if let Some(idx) = text.find('\n') {
            text = text[idx + 1..].to_string();
        }
    }
    Some(text)
}

fn read_file_head(path: &Path, max_bytes: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; max_bytes];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);
    Some(String::from_utf8_lossy(&buf).to_string())
}

fn elapsed_secs(modified: SystemTime) -> u64 {
    SystemTime::now()
        .duration_since(modified)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

fn to_rfc3339(t: SystemTime) -> String {
    let dt: DateTime<Utc> = t.into();
    dt.to_rfc3339()
}

fn sanitize_session_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("<local-command")
        || lower.starts_with("<command-name")
        || lower.starts_with("<task-notification")
        || lower.starts_with("<system-reminder")
        || lower.starts_with("<environment_context")
        || lower.starts_with("<instructions")
        || lower.starts_with("# agents.md")
        || lower.starts_with("[request interrupted")
        || trimmed.starts_with('{')
    {
        return None;
    }

    let first_line = trimmed.lines().map(str::trim).find(|l| {
        !l.is_empty() && !l.starts_with('<') && !l.starts_with("```") && !l.starts_with("---")
    })?;
    let cleaned = first_line
        .trim_start_matches('#')
        .trim()
        .trim_matches('"')
        .trim();
    if cleaned.is_empty() || cleaned == "." {
        return None;
    }
    Some(truncate_chars(cleaned, 44))
}

fn top_recent_files<F>(
    roots: &[PathBuf],
    max_depth: usize,
    predicate: F,
) -> Vec<(PathBuf, SystemTime)>
where
    F: Fn(&Path) -> bool,
{
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(RECENT_WINDOW_SECS))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut found: Vec<(PathBuf, SystemTime)> = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .max_depth(max_depth)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !predicate(path) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if modified < cutoff {
                continue;
            }
            found.push((path.to_path_buf(), modified));
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1));
    found
}

fn build_provider_activity(
    provider_id: &str,
    mut sessions: Vec<SessionActivity>,
) -> Option<ProviderActivity> {
    if sessions.is_empty() {
        return None;
    }
    // Working sessions always appear first, then newest updated_at first
    sessions.sort_by(|a, b| {
        let a_work = a.state == "working";
        let b_work = b.state == "working";
        b_work
            .cmp(&a_work)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });

    let any_working = sessions.iter().any(|s| s.state == "working");
    let newest_updated = sessions
        .iter()
        .map(|s| s.updated_at.as_str())
        .max()
        .unwrap_or_default()
        .to_string();

    Some(ProviderActivity {
        provider_id: provider_id.to_string(),
        state: if !any_working && sessions.iter().any(|s| s.state == "waiting") {
            "waiting".into()
        } else if any_working {
            "working".to_string()
        } else {
            "done".to_string()
        },
        sessions,
        updated_at: newest_updated,
    })
}

// ---------------------------------------------------------------------------
// Claude Code (~/.claude/projects/<project>/<session-id>.jsonl)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct ClaudeSessionInfo {
    pub session_id: Option<String>,
    pub project: Option<String>,
    pub session_name: Option<String>,
    pub turn_done: Option<bool>,
    pub completion_token: Option<String>,
}

fn extract_claude_user_text(v: &Value) -> Option<String> {
    if v.get("isMeta").and_then(Value::as_bool) == Some(true)
        || v.get("isSidechain").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let content = v.get("message").and_then(|m| m.get("content"))?;
    if let Some(s) = content.as_str() {
        return sanitize_session_name(s);
    }
    if let Some(arr) = content.as_array() {
        for block in arr {
            if block.get("type").and_then(Value::as_str) == Some("text") {
                if let Some(text) = block.get("text").and_then(Value::as_str) {
                    if let Some(clean) = sanitize_session_name(text) {
                        return Some(clean);
                    }
                }
            }
        }
    }
    None
}

fn is_claude_request_interrupted(v: &Value) -> bool {
    let Some(content) = v.get("message").and_then(|m| m.get("content")) else {
        return false;
    };
    if let Some(s) = content.as_str() {
        return s.trim_start().starts_with("[Request interrupted");
    }
    if let Some(arr) = content.as_array() {
        for block in arr {
            if let Some(t) = block.get("text").and_then(Value::as_str) {
                if t.trim_start().starts_with("[Request interrupted") {
                    return true;
                }
            }
        }
    }
    false
}

fn load_claude_sessions_index(
    project_dir: &Path,
) -> HashMap<String, (Option<String>, Option<String>, Option<String>)> {
    let mut map = HashMap::new();
    let idx_path = project_dir.join("sessions-index.json");
    let Ok(raw) = fs::read_to_string(idx_path) else {
        return map;
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return map;
    };
    let entries = json
        .get("entries")
        .and_then(Value::as_array)
        .or_else(|| json.as_array());
    let Some(entries) = entries else {
        return map;
    };
    for e in entries {
        let Some(id) = e.get("sessionId").and_then(Value::as_str) else {
            continue;
        };
        let custom = e
            .get("customTitle")
            .and_then(Value::as_str)
            .and_then(sanitize_session_name);
        let summary = e
            .get("summary")
            .and_then(Value::as_str)
            .and_then(sanitize_session_name);
        let first_prompt = e
            .get("firstPrompt")
            .and_then(Value::as_str)
            .and_then(sanitize_session_name);
        map.insert(id.to_string(), (custom, summary, first_prompt));
    }
    map
}

pub fn parse_claude_session(
    head: &str,
    tail: &str,
    index_titles: Option<&(Option<String>, Option<String>, Option<String>)>,
) -> ClaudeSessionInfo {
    let mut info = ClaudeSessionInfo::default();
    let mut custom_title: Option<String> = None;
    let mut ai_title: Option<String> = None;
    let mut first_prompt: Option<String> = None;
    let mut slug: Option<String> = None;

    // 1) Scan head forward for sessionId, cwd, slug, first real user prompt, and early titles
    for line in head.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if info.session_id.is_none() {
            if let Some(sid) = v.get("sessionId").and_then(Value::as_str) {
                info.session_id = Some(sid.to_string());
            }
        }
        if info.project.is_none() {
            if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
                info.project = path_basename(cwd);
            }
        }
        if slug.is_none() {
            if let Some(s) = v
                .get("slug")
                .and_then(Value::as_str)
                .and_then(sanitize_session_name)
            {
                slug = Some(s);
            }
        }
        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        match typ {
            "custom-title" => {
                if let Some(t) = v
                    .get("customTitle")
                    .or_else(|| v.get("title"))
                    .and_then(Value::as_str)
                    .and_then(sanitize_session_name)
                {
                    custom_title = Some(t);
                }
            }
            "ai-title" | "summary" => {
                if let Some(t) = v
                    .get("aiTitle")
                    .or_else(|| v.get("summary"))
                    .or_else(|| v.get("title"))
                    .and_then(Value::as_str)
                    .and_then(sanitize_session_name)
                {
                    ai_title = Some(t);
                }
            }
            "user" if first_prompt.is_none() => {
                first_prompt = extract_claude_user_text(&v);
            }
            _ => {}
        }
    }

    // 2) Scan tail backward for newest titles (/rename or auto ai-title) AND exact turn completion state
    let mut tail_custom: Option<String> = None;
    let mut tail_ai: Option<String> = None;

    for line in tail.lines().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if info.session_id.is_none() {
            if let Some(sid) = v.get("sessionId").and_then(Value::as_str) {
                info.session_id = Some(sid.to_string());
            }
        }
        if info.project.is_none() {
            if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
                info.project = path_basename(cwd);
            }
        }
        if slug.is_none() {
            if let Some(s) = v
                .get("slug")
                .and_then(Value::as_str)
                .and_then(sanitize_session_name)
            {
                slug = Some(s);
            }
        }

        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        let subtype = v.get("subtype").and_then(Value::as_str).unwrap_or("");

        match typ {
            "custom-title" => {
                if tail_custom.is_none() {
                    tail_custom = v
                        .get("customTitle")
                        .or_else(|| v.get("title"))
                        .and_then(Value::as_str)
                        .and_then(sanitize_session_name);
                }
                continue;
            }
            "ai-title" | "summary" => {
                if tail_ai.is_none() {
                    tail_ai = v
                        .get("aiTitle")
                        .or_else(|| v.get("summary"))
                        .or_else(|| v.get("title"))
                        .and_then(Value::as_str)
                        .and_then(sanitize_session_name);
                }
                continue;
            }
            // Ignore non-turn metadata lines when deciding turn state
            "file-history-snapshot" | "last-prompt" | "permission-mode" | "queue-operation" => {
                continue;
            }
            _ => {}
        }

        if info.turn_done.is_none() {
            let line_marker = v
                .get("timestamp")
                .or_else(|| v.get("uuid"))
                .and_then(Value::as_str)
                .map(ToString::to_string);

            if typ == "system" && subtype == "turn_duration" {
                info.turn_done = Some(true);
                info.completion_token = line_marker.or_else(|| {
                    v.get("durationMs")
                        .and_then(Value::as_u64)
                        .map(|ms| format!("turn:{ms}"))
                });
            } else if typ == "assistant" {
                let msg = v.get("message");
                let stop_reason = msg
                    .and_then(|m| m.get("stop_reason"))
                    .and_then(Value::as_str);
                let has_tool_use = msg
                    .and_then(|m| m.get("content"))
                    .and_then(Value::as_array)
                    .is_some_and(|arr| {
                        arr.iter()
                            .any(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
                    });
                if stop_reason == Some("end_turn") && !has_tool_use {
                    info.turn_done = Some(true);
                    info.completion_token = line_marker;
                } else {
                    info.turn_done = Some(false);
                }
            } else if typ == "user" {
                if is_claude_request_interrupted(&v) {
                    info.turn_done = Some(true);
                    info.completion_token = None;
                } else if v.get("isMeta").and_then(Value::as_bool) != Some(true) {
                    info.turn_done = Some(false);
                }
            } else if matches!(typ, "progress" | "api-request") {
                info.turn_done = Some(false);
            }
        }
    }

    let idx_custom = index_titles.and_then(|t| t.0.clone());
    let idx_summary = index_titles.and_then(|t| t.1.clone());
    let idx_first = index_titles.and_then(|t| t.2.clone());

    info.session_name = tail_custom
        .or(custom_title)
        .or(idx_custom)
        .or(tail_ai)
        .or(ai_title)
        .or(idx_summary)
        .or(first_prompt)
        .or(idx_first)
        .or(slug);

    info
}

// Children update their parent in place. They never generate receipts or completion events.
fn apply_collaboration(
    sessions: &mut Vec<SessionActivity>,
    provider: &str,
    children: HashMap<String, (usize, String)>,
    titles: &HashMap<String, String>,
) {
    for (parent, (count, at)) in children {
        let id = format!("{provider}:{parent}");
        if !sessions.iter().any(|s| s.id == id) {
            sessions.push(SessionActivity {
                id: id.clone(),
                session_name: titles
                    .get(&parent)
                    .cloned()
                    .unwrap_or_else(|| format!("{} 작업", provider_display_name(provider))),
                project: None,
                state: "working".into(),
                updated_at: at.clone(),
                completion_token: None,
            });
        }
        if let Some(row) = sessions.iter_mut().find(|s| s.id == id) {
            row.session_name = format!("협업 {count}명 · {}", row.session_name);
            row.state = "working".into();
            row.completion_token = None;
            if row.updated_at < at {
                row.updated_at = at;
            }
        }
    }
}

fn record_child(out: &mut HashMap<String, (usize, String)>, parent: &str, at: String) {
    if parent.is_empty()
        || !parent
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return;
    }
    let row = out.entry(parent.to_string()).or_default();
    row.0 += 1;
    if row.1 < at {
        row.1 = at;
    }
}

fn detect_claude_activity(batch: &mut crate::desk::Batch) -> Option<ProviderActivity> {
    let mut roots = Vec::new();
    if let Ok(custom) = std::env::var("CLAUDE_CONFIG_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            roots.push(PathBuf::from(trimmed).join("projects"));
        }
    }
    if let Some(home) = home_dir() {
        roots.push(home.join(".claude").join("projects"));
        roots.push(home.join(".config").join("claude").join("projects"));
    }

    roots.sort();
    roots.dedup();
    let candidates = top_recent_files(&roots, 4, |p| {
        p.extension().and_then(|e| e.to_str()) == Some("jsonl")
    });
    let mut children = HashMap::new();
    let mut index_cache: HashMap<
        PathBuf,
        HashMap<String, (Option<String>, Option<String>, Option<String>)>,
    > = HashMap::new();
    let mut sessions = Vec::new();

    for (path, modified) in candidates {
        let elapsed = elapsed_secs(modified);
        let updated_at = to_rfc3339(modified);
        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();

        let parent_dir = path.parent();
        if parent_dir
            .and_then(Path::file_name)
            .is_some_and(|n| n == "subagents")
            || file_stem.starts_with("agent-")
        {
            if elapsed <= WORKING_IDLE_SECS {
                let tail = read_file_tail(&path, 128 * 1024).unwrap_or_default();
                let parsed = parse_claude_session("", &tail, None);
                let parent = parent_dir
                    .filter(|p| p.ends_with("subagents"))
                    .and_then(Path::parent)
                    .and_then(Path::file_name)
                    .and_then(|s| s.to_str())
                    .or(parsed.session_id.as_deref());
                if let Some(parent) = parent.filter(|_| parsed.turn_done == Some(false)) {
                    record_child(&mut children, parent, updated_at);
                }
            }
            continue;
        }
        let index_entry = path.parent().and_then(|parent| {
            let entry_map = index_cache
                .entry(parent.to_path_buf())
                .or_insert_with(|| load_claude_sessions_index(parent));
            entry_map.get(&file_stem)
        });

        let head = read_file_head(&path, HEAD_BYTES).unwrap_or_default();
        let tail = read_file_tail(&path, TAIL_BYTES).unwrap_or_default();
        let parsed = parse_claude_session(&head, &tail, index_entry);

        let sid = parsed.session_id.unwrap_or(file_stem);
        let is_working = match parsed.turn_done {
            Some(true) => false,
            Some(false) => elapsed <= WORKING_IDLE_SECS,
            None => elapsed <= 60,
        };

        let session_name = parsed
            .session_name
            .or_else(|| parsed.project.clone())
            .unwrap_or_else(|| "Claude 세션".to_string());

        batch.collect("claude", &sid, &session_name, &parsed.project, &tail, &head);
        // Silence is not success. Only a marked, completed turn may celebrate.
        let completion_token = parsed.completion_token;
        if !is_working && completion_token.is_none() {
            continue;
        }

        sessions.push(SessionActivity {
            id: format!("claude:{sid}"),
            state: if is_working {
                "working".to_string()
            } else {
                "done".to_string()
            },
            project: parsed.project,
            session_name,
            updated_at,
            completion_token,
        });
    }

    apply_collaboration(&mut sessions, "claude", children, &HashMap::new());
    build_provider_activity("claude", sessions)
}

// ---------------------------------------------------------------------------
// OpenAI Codex (~/.codex/sessions/**/rollout-*.jsonl + session_index.jsonl)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct CodexSessionInfo {
    pub session_id: Option<String>,
    pub project: Option<String>,
    pub session_name: Option<String>,
    pub is_subagent: bool,
    pub parent_id: Option<String>,
    pub turn_done: Option<bool>,
    pub completion_token: Option<String>,
}

fn load_codex_session_index(codex_root: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let idx_path = codex_root.join("session_index.jsonl");
    let Some(tail) = read_file_tail(&idx_path, INDEX_TAIL_BYTES) else {
        return map;
    };
    for line in tail.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(id) = v.get("id").and_then(Value::as_str) else {
            continue;
        };
        if let Some(name) = v
            .get("thread_name")
            .or_else(|| v.get("title"))
            .and_then(Value::as_str)
            .and_then(sanitize_session_name)
        {
            // Later lines overwrite earlier lines (newest rename wins)
            map.insert(id.to_string(), name);
        }
    }
    map
}

fn extract_codex_user_prompt(v: &Value) -> Option<String> {
    let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
    let payload = v.get("payload").unwrap_or(v);
    let ptype = payload.get("type").and_then(Value::as_str).unwrap_or("");

    if typ == "event_msg" && ptype == "user_message" {
        if let Some(msg) = payload
            .get("message")
            .or_else(|| payload.get("text"))
            .and_then(Value::as_str)
        {
            return sanitize_session_name(msg);
        }
    } else if typ == "response_item" && payload.get("role").and_then(Value::as_str) == Some("user")
    {
        if let Some(arr) = payload.get("content").and_then(Value::as_array) {
            for item in arr {
                if let Some(text) = item.get("text").and_then(Value::as_str) {
                    if let Some(clean) = sanitize_session_name(text) {
                        return Some(clean);
                    }
                }
            }
        }
    }
    None
}

pub fn parse_codex_session(
    head: &str,
    tail: &str,
    index_titles: &HashMap<String, String>,
) -> CodexSessionInfo {
    let mut info = CodexSessionInfo::default();
    let mut first_prompt: Option<String> = None;

    for line in head.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = v.get("payload").unwrap_or(&v);

        if typ == "session_meta" {
            if info.session_id.is_none() {
                info.session_id = payload
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
            }
            if info.project.is_none() {
                info.project = payload
                    .get("cwd")
                    .and_then(Value::as_str)
                    .and_then(path_basename);
            }
            if crate::desk::noninteractive(payload)
                || payload.pointer("/source/subagent").is_some()
                || payload.get("source").and_then(Value::as_str) == Some("subagent")
                || payload
                    .get("parent_thread_id")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            {
                info.is_subagent = true;
                if !crate::desk::noninteractive(payload) {
                    info.parent_id = payload
                        .get("parent_thread_id")
                        .and_then(Value::as_str)
                        .or_else(|| {
                            payload
                                .pointer("/source/subagent/thread_spawn/parent_thread_id")
                                .and_then(Value::as_str)
                        })
                        .map(str::to_owned);
                }
            }
        }

        if first_prompt.is_none() {
            first_prompt = extract_codex_user_prompt(&v);
        }
    }

    // Reverse-scan tail for exact turn completion marker (`task_complete` / `turn_aborted`)
    for line in tail.lines().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = v.get("payload").unwrap_or(&v);
        let ptype = payload.get("type").and_then(Value::as_str).unwrap_or("");

        // Skip passive usage/metadata events that can appear after task_complete
        if typ == "session_meta"
            || (typ == "event_msg" && matches!(ptype, "token_count" | "rate_limits"))
        {
            continue;
        }

        let marker = v
            .get("timestamp")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        if typ == "event_msg" {
            if matches!(
                ptype,
                "turn_aborted" | "task_aborted" | "turn_failed" | "task_failed"
            ) {
                info.turn_done = Some(true);
                break;
            }
            if matches!(ptype, "task_complete" | "turn_complete") {
                info.turn_done = Some(true);
                info.completion_token = marker.or_else(|| {
                    payload
                        .get("turn_id")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                });
                break;
            } else if matches!(
                ptype,
                "task_started" | "user_message" | "agent_reasoning" | "agent_message"
            ) {
                info.turn_done = Some(false);
                break;
            }
        } else if typ == "response_item" {
            info.turn_done = Some(false);
            break;
        }
    }

    let indexed_title = info
        .session_id
        .as_deref()
        .and_then(|id| index_titles.get(id))
        .cloned();

    info.session_name = indexed_title.or(first_prompt);
    info
}

// Only tag an outstanding, explicit request from the current turn.
fn awaiting_reply(tail: &str) -> bool {
    if !tail.contains("request_user_input") {
        return false;
    }
    let mut pending = None;
    for line in tail.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let p = &v["payload"];
        match p["type"].as_str().unwrap_or_default() {
            "task_started" | "user_message" | "task_complete" | "turn_complete"
            | "turn_aborted" | "turn_failed" | "task_failed" => pending = None,
            "function_call"
                if p["name"].as_str().is_some_and(|n| {
                    n.ends_with("request_user_input") || n.ends_with("request_user_input_async")
                }) =>
            {
                pending = Some((
                    p["call_id"].as_str().unwrap_or_default().to_owned(),
                    p["name"].as_str().unwrap_or_default().ends_with("_async"),
                ));
            }
            "function_call_output"
                if pending
                    .as_ref()
                    .is_some_and(|(id, is_async)| !is_async && p["call_id"] == id.as_str()) =>
            {
                pending = None
            }
            "message" if p["role"] == "user" => pending = None,
            _ => {}
        }
    }
    pending.is_some()
}
#[test]
fn reply_wait_ends_when_answered() {
    let q =
        r#"{"payload":{"type":"function_call","name":"request_user_input_async","call_id":"a"}}"#;
    assert!(awaiting_reply(q));
    assert!(!awaiting_reply(&format!(
        "{}\n{}",
        q, r#"{"payload":{"type":"user_message"}}"#
    )));
}
fn detect_codex_activity(batch: &mut crate::desk::Batch) -> Option<ProviderActivity> {
    let mut codex_roots = Vec::new();
    if let Ok(custom) = std::env::var("CODEX_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            codex_roots.push(PathBuf::from(trimmed));
        }
    }
    if let Some(home) = home_dir() {
        codex_roots.push(home.join(".codex"));
    }

    let mut index_titles: HashMap<String, String> = HashMap::new();
    let mut session_roots = Vec::new();
    for root in &codex_roots {
        if root.exists() {
            index_titles.extend(load_codex_session_index(root));
            session_roots.push(root.join("sessions"));
        }
    }

    session_roots.sort();
    session_roots.dedup();
    let candidates = top_recent_files(&session_roots, 5, |p| {
        p.extension().and_then(|e| e.to_str()) == Some("jsonl")
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("rollout-"))
    });

    let mut children = HashMap::new();
    let mut sessions = Vec::new();
    for (path, modified) in candidates {
        let elapsed = elapsed_secs(modified);
        let updated_at = to_rfc3339(modified);
        // The desktop app may put long project instructions in the first JSONL row.
        let mut head = read_file_head(&path, HEAD_BYTES).unwrap_or_default();
        if !head.contains('\n') && head.len() >= HEAD_BYTES {
            head = read_file_head(&path, 256 * 1024).unwrap_or(head);
        }
        let mut tail = read_file_tail(&path, TAIL_BYTES).unwrap_or_default();
        let mut parsed = parse_codex_session(&head, &tail, &index_titles);
        if parsed.turn_done.is_none() && elapsed <= WORKING_IDLE_SECS {
            if let Some(more) = read_file_tail(&path, 256 * 1024) {
                tail = more;
                parsed = parse_codex_session(&head, &tail, &index_titles);
            }
        }
        if parsed.is_subagent {
            if let Some(parent) = parsed.parent_id.filter(|_| {
                elapsed <= WORKING_IDLE_SECS
                    && parsed.turn_done == Some(false)
                    && !awaiting_reply(&tail)
            }) {
                record_child(&mut children, &parent, updated_at);
            }
            continue;
        }

        let sid = parsed
            .session_id
            .or_else(|| {
                let stem = path.file_stem()?.to_str()?;
                let id = stem.get(stem.len().checked_sub(36)?..)?;
                looks_like_hash(id).then(|| id.to_string())
            })
            .unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("codex")
                    .to_string()
            });
        let is_working = match parsed.turn_done {
            Some(true) => false,
            Some(false) => elapsed <= WORKING_IDLE_SECS,
            None => elapsed <= 60,
        };
        let session_name = index_titles
            .get(&sid)
            .cloned()
            .or(parsed.session_name)
            .or_else(|| parsed.project.clone())
            .unwrap_or_else(|| "Codex 세션".to_string());
        let waiting = parsed.turn_done != Some(true) && awaiting_reply(&tail);
        batch.collect("codex", &sid, &session_name, &parsed.project, &tail, &head);
        // Silence is not success. Only a marked, completed turn may celebrate.
        let completion_token = parsed.completion_token;
        if !is_working && !waiting && completion_token.is_none() {
            continue;
        }

        sessions.push(SessionActivity {
            id: format!("codex:{sid}"),
            state: if waiting {
                "waiting".into()
            } else if is_working {
                "working".to_string()
            } else {
                "done".to_string()
            },
            project: parsed.project,
            session_name,
            updated_at,
            completion_token,
        });
    }

    apply_collaboration(&mut sessions, "codex", children, &index_titles);
    build_provider_activity("codex", sessions)
}

// ---------------------------------------------------------------------------
// Antigravity (~/.gemini/antigravity/brain/<id>/ & antigravity-cli/brain/<id>/)
// ---------------------------------------------------------------------------

pub fn parse_antigravity_task_md_status(content: &str) -> (Option<String>, Option<bool>) {
    let mut title: Option<String> = None;
    let mut has_in_progress = false;
    let mut has_todo = false;
    let mut has_done = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if title.is_none() {
            if let Some(rest) = trimmed.strip_prefix("# ") {
                title = sanitize_session_name(rest);
            }
        }
        if trimmed.starts_with("- [/]") || trimmed.starts_with("* [/]") {
            has_in_progress = true;
        } else if trimmed.starts_with("- [ ]") || trimmed.starts_with("* [ ]") {
            has_todo = true;
        } else if trimmed.starts_with("- [x]")
            || trimmed.starts_with("- [X]")
            || trimmed.starts_with("* [x]")
            || trimmed.starts_with("* [X]")
        {
            has_done = true;
        }
    }

    let turn_done = if has_in_progress {
        Some(false)
    } else if has_done && !has_todo {
        Some(true)
    } else {
        None
    };

    (title, turn_done)
}

fn load_antigravity_history_titles(cli_root: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let history = cli_root.join("history.jsonl");
    let Some(tail) = read_file_tail(&history, INDEX_TAIL_BYTES) else {
        return map;
    };
    for line in tail.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(id) = v
            .get("conversationId")
            .or_else(|| v.get("conversation_id"))
            .or_else(|| v.get("id"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if let Some(title) = v
            .get("title")
            .or_else(|| v.get("name"))
            .or_else(|| v.get("summary"))
            .and_then(Value::as_str)
            .and_then(sanitize_session_name)
        {
            map.insert(id.to_string(), title);
        }
    }
    map
}

fn detect_antigravity_activity() -> Option<ProviderActivity> {
    let home = home_dir()?;
    let brain_roots = [
        home.join(".gemini").join("antigravity").join("brain"),
        home.join(".gemini").join("antigravity-cli").join("brain"),
    ];
    let history_titles =
        load_antigravity_history_titles(&home.join(".gemini").join("antigravity-cli"));

    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(RECENT_WINDOW_SECS))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut conv_dirs: Vec<(PathBuf, SystemTime)> = Vec::new();
    for root in &brain_roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            // Check newest mtime among key session files inside this conversation dir
            let watch_files = [
                dir.join("task.md"),
                dir.join("implementation_plan.md"),
                dir.join("walkthrough.md"),
                dir.join(".system_generated")
                    .join("logs")
                    .join("transcript.jsonl"),
            ];
            let mut newest: Option<SystemTime> = None;
            for f in &watch_files {
                if let Ok(m) = f.metadata().and_then(|md| md.modified()) {
                    if newest.is_none_or(|prev| m > prev) {
                        newest = Some(m);
                    }
                }
            }
            if let Some(m) = newest {
                if m >= cutoff {
                    conv_dirs.push((dir, m));
                }
            }
        }
    }

    conv_dirs.sort_by(|a, b| b.1.cmp(&a.1));

    let mut sessions = Vec::new();
    for (dir, modified) in conv_dirs {
        let elapsed = elapsed_secs(modified);
        let updated_at = to_rfc3339(modified);
        let conv_id = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("antigravity")
            .to_string();

        let task_md = fs::read_to_string(dir.join("task.md")).ok();
        let (task_title, task_done) = task_md
            .as_deref()
            .map(parse_antigravity_task_md_status)
            .unwrap_or((None, None));

        let plan_title = if task_title.is_none() {
            fs::read_to_string(dir.join("implementation_plan.md"))
                .ok()
                .and_then(|c| parse_antigravity_task_md_status(&c).0)
        } else {
            None
        };

        let transcript_prompt = if task_title.is_none() && plan_title.is_none() {
            let tp = dir
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            read_file_head(&tp, HEAD_BYTES)
                .and_then(|h| parse_claude_session(&h, "", None).session_name)
        } else {
            None
        };

        let session_name = history_titles
            .get(&conv_id)
            .cloned()
            .or(task_title)
            .or(plan_title)
            .or(transcript_prompt)
            .unwrap_or_else(|| "Antigravity 세션".to_string());

        let is_working = match task_done {
            Some(true) => false,
            Some(false) => elapsed <= WORKING_IDLE_SECS,
            None => elapsed <= ANTIGRAVITY_FALLBACK_WORKING_SECS,
        };

        if !is_working && task_done != Some(true) {
            continue;
        }
        let completion_token = (!is_working).then(|| updated_at.clone());

        sessions.push(SessionActivity {
            id: format!("antigravity:{conv_id}"),
            state: if is_working {
                "working".to_string()
            } else {
                "done".to_string()
            },
            project: None,
            session_name,
            updated_at,
            completion_token,
        });
    }

    build_provider_activity("antigravity", sessions)
}

// ---------------------------------------------------------------------------
// Gemini CLI (~/.gemini/tmp/<project>/chats/session-*.json)
// ---------------------------------------------------------------------------

pub fn parse_gemini_chat_session(raw: &str) -> (Option<String>, Option<String>, Option<bool>) {
    let Some(json) = super::gemini::gemini_chat(raw) else {
        return (None, None, None);
    };
    let sid = json
        .get("sessionId")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let title = json
        .get("summary")
        .or_else(|| json.get("title"))
        .and_then(Value::as_str)
        .and_then(sanitize_session_name);

    let msgs = json.get("messages").and_then(Value::as_array);
    let first_user = msgs.and_then(|arr| {
        for m in arr {
            if m.get("type").and_then(Value::as_str) != Some("user") {
                continue;
            }
            if let Some(s) = m.get("content").and_then(Value::as_str) {
                if let Some(clean) = sanitize_session_name(s) {
                    return Some(clean);
                }
            } else if let Some(parts) = m.get("content").and_then(Value::as_array) {
                for p in parts {
                    if let Some(t) = p.get("text").and_then(Value::as_str) {
                        if let Some(clean) = sanitize_session_name(t) {
                            return Some(clean);
                        }
                    }
                }
            }
        }
        None
    });

    let turn_done = msgs.and_then(|arr| arr.last()).map(|last| {
        let typ = last.get("type").and_then(Value::as_str).unwrap_or("");
        if typ == "gemini" || typ == "model" {
            let has_running_tool =
                last.get("toolCalls")
                    .and_then(Value::as_array)
                    .is_some_and(|calls| {
                        calls.iter().any(|c| {
                            matches!(
                                c.get("status").and_then(Value::as_str),
                                Some(
                                    "executing" | "scheduled" | "validating" | "awaiting_approval"
                                )
                            )
                        })
                    });
            !has_running_tool
        } else {
            false
        }
    });

    (sid, title.or(first_user), turn_done)
}

fn detect_gemini_activity() -> Option<ProviderActivity> {
    let home = home_dir()?;
    let tmp_root = home.join(".gemini").join("tmp");
    let candidates = top_recent_files(&[tmp_root], 4, |p| {
        matches!(
            p.extension().and_then(|e| e.to_str()),
            Some("json" | "jsonl")
        ) && p
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            == Some("chats")
    });

    let mut sessions = Vec::new();
    for (path, modified) in candidates {
        let elapsed = elapsed_secs(modified);
        let updated_at = to_rfc3339(modified);
        let project = path
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .filter(|n| !looks_like_hash(n))
            .map(ToString::to_string);

        let raw = fs::read_to_string(&path).unwrap_or_default();
        let (sid, name, turn_done) = parse_gemini_chat_session(&raw);
        let sid = sid.unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("gemini")
                .to_string()
        });
        let is_working = match turn_done {
            Some(true) => false,
            Some(false) => elapsed <= GEMINI_WORKING_IDLE_SECS,
            None => elapsed <= 60,
        };
        let session_name = name
            .or_else(|| project.clone())
            .unwrap_or_else(|| "Gemini 세션".to_string());
        if !is_working && turn_done != Some(true) {
            continue;
        }
        let completion_token = (!is_working).then(|| updated_at.clone());

        sessions.push(SessionActivity {
            id: format!("gemini:{sid}"),
            state: if is_working {
                "working".to_string()
            } else {
                "done".to_string()
            },
            project,
            session_name,
            updated_at,
            completion_token,
        });
    }

    build_provider_activity("gemini", sessions)
}

// ---------------------------------------------------------------------------
// Grok Build CLI (~/.grok/sessions/<encoded-cwd>/<session-id>/)
// ---------------------------------------------------------------------------

pub fn parse_grok_session(
    summary_json: Option<&str>,
    updates_head: &str,
    updates_tail: &str,
) -> (Option<String>, Option<bool>, Option<String>) {
    let mut title = summary_json
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .and_then(|v| {
            v.get("generated_title")
                .or_else(|| v.get("generatedTitle"))
                .or_else(|| v.get("title"))
                .or_else(|| v.get("session_summary"))
                .or_else(|| v.get("sessionSummary"))
                .and_then(Value::as_str)
                .and_then(sanitize_session_name)
        });

    if title.is_none() {
        for line in updates_head.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let upd = v
                .get("sessionUpdate")
                .or_else(|| v.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if upd.contains("user") || upd.contains("prompt") {
                if let Some(text) = v
                    .get("prompt")
                    .or_else(|| v.get("text"))
                    .or_else(|| v.get("message"))
                    .or_else(|| v.get("content").and_then(|c| c.get("text")))
                    .and_then(Value::as_str)
                    .and_then(sanitize_session_name)
                {
                    title = Some(text);
                    break;
                }
            }
        }
    }

    let mut turn_done: Option<bool> = None;
    let mut completion_token: Option<String> = None;

    for line in updates_tail.lines().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let upd = v
            .get("sessionUpdate")
            .or_else(|| v.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if upd.is_empty() {
            continue;
        }
        if matches!(upd, "turn_aborted" | "turn_failed") {
            turn_done = Some(true);
            break;
        } else if upd == "turn_completed" {
            turn_done = Some(true);
            completion_token = v
                .get("timestamp")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| {
                    v.get("_meta")
                        .and_then(|m| m.get("agentTimestampMs"))
                        .and_then(Value::as_i64)
                        .map(|ms| ms.to_string())
                });
            break;
        } else {
            turn_done = Some(false);
            break;
        }
    }

    (title, turn_done, completion_token)
}

fn detect_grok_activity() -> Option<ProviderActivity> {
    let mut roots = Vec::new();
    if let Ok(custom) = std::env::var("GROK_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            roots.push(PathBuf::from(trimmed).join("sessions"));
        }
    }
    if let Some(home) = home_dir() {
        roots.push(home.join(".grok").join("sessions"));
    }

    let candidates = top_recent_files(&roots, 4, |p| {
        p.file_name().and_then(|n| n.to_str()) == Some("updates.jsonl")
    });

    let mut sessions = Vec::new();
    for (updates_path, modified) in candidates {
        let Some(session_dir) = updates_path.parent() else {
            continue;
        };
        let elapsed = elapsed_secs(modified);
        let updated_at = to_rfc3339(modified);
        let sid = session_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("grok")
            .to_string();

        let project = session_dir.parent().and_then(|group_dir| {
            if let Ok(raw_cwd) = fs::read_to_string(group_dir.join(".cwd")) {
                if let Some(name) = path_basename(&raw_cwd) {
                    return Some(name);
                }
            }
            group_dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| {
                    s.replace("%2F", "/")
                        .replace("%5C", "\\")
                        .replace("%3A", ":")
                })
                .and_then(|decoded| path_basename(&decoded))
        });

        let summary_json = fs::read_to_string(session_dir.join("summary.json")).ok();
        let head = read_file_head(&updates_path, HEAD_BYTES).unwrap_or_default();
        let tail = read_file_tail(&updates_path, TAIL_BYTES).unwrap_or_default();
        let (title, turn_done, token) = parse_grok_session(summary_json.as_deref(), &head, &tail);

        let is_working = match turn_done {
            Some(true) => false,
            Some(false) => elapsed <= WORKING_IDLE_SECS,
            None => elapsed <= 60,
        };
        let session_name = title
            .or_else(|| project.clone())
            .unwrap_or_else(|| "Grok 세션".to_string());
        if !is_working && token.is_none() {
            continue;
        }
        let completion_token = token;

        sessions.push(SessionActivity {
            id: format!("grok:{sid}"),
            state: if is_working {
                "working".to_string()
            } else {
                "done".to_string()
            },
            project,
            session_name,
            updated_at,
            completion_token,
        });
    }

    build_provider_activity("grok", sessions)
}

/// Keep the complete recent list for counting and completion tracking. Only the UI
/// limits the number of rows on the board. Never open disabled providers' logs.
pub fn scan_all_live_activities(
    enabled: &crate::models::EnabledProviders,
    batch: &mut crate::desk::Batch,
) -> HashMap<String, ProviderActivity> {
    let mut map = HashMap::new();
    for act in [
        enabled
            .claude
            .then(|| detect_claude_activity(batch))
            .flatten(),
        enabled
            .codex
            .then(|| detect_codex_activity(batch))
            .flatten(),
        enabled
            .antigravity
            .then(detect_antigravity_activity)
            .flatten(),
        enabled.gemini.then(detect_gemini_activity).flatten(),
        enabled.grok.then(detect_grok_activity).flatten(),
    ]
    .into_iter()
    .flatten()
    {
        map.insert(act.provider_id.clone(), act);
    }
    map
}

// ---------------------------------------------------------------------------
// Completion Tracker (emits exactly-once TaskCompletedEvent on turn finish)
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct ActivityTracker {
    initialized: bool,
    last_state: HashMap<String, String>,
    notified_tokens: HashMap<String, String>,
}

impl ActivityTracker {
    pub fn process_snapshot(
        &mut self,
        snapshot: &HashMap<String, ProviderActivity>,
        now: DateTime<Utc>,
    ) -> Vec<TaskCompletedEvent> {
        let mut completed = Vec::new();

        if !self.initialized {
            for act in snapshot.values() {
                for s in &act.sessions {
                    self.last_state.insert(s.id.clone(), s.state.clone());
                    if s.state == "done" {
                        let tok = s
                            .completion_token
                            .clone()
                            .unwrap_or_else(|| s.updated_at.clone());
                        self.notified_tokens.insert(s.id.clone(), tok);
                    }
                }
            }
            self.initialized = true;
            return completed;
        }

        for act in snapshot.values() {
            for s in &act.sessions {
                let prev_state = self.last_state.get(&s.id).map(String::as_str);

                if s.state == "done" {
                    let Some(tok) = s.completion_token.clone() else {
                        self.last_state.insert(s.id.clone(), s.state.clone());
                        continue;
                    };
                    let already_notified =
                        self.notified_tokens.get(&s.id).map(String::as_str) == Some(tok.as_str());

                    let transitioned_from_working = prev_state == Some("working");
                    // Two turns can finish between watcher ticks. Only sources with
                    // real turn markers can distinguish a new completion from a file touch.
                    let explicit = matches!(act.provider_id.as_str(), "claude" | "codex" | "grok");
                    let finished_at = DateTime::parse_from_rfc3339(&tok)
                        .or_else(|_| DateTime::parse_from_rfc3339(&s.updated_at))
                        .ok();
                    let fresh = finished_at.is_some_and(|dt| {
                        let age = (now - dt.with_timezone(&Utc)).num_seconds();
                        (0..=FRESH_COMPLETION_NOTIFY_SECS).contains(&age)
                    });
                    let quick_finish = fresh && (explicit || prev_state != Some("done"));
                    if !already_notified && (transitioned_from_working || quick_finish) {
                        self.notified_tokens.insert(s.id.clone(), tok);
                        completed.push(TaskCompletedEvent {
                            provider_id: act.provider_id.clone(),
                            provider_name: provider_display_name(&act.provider_id).to_string(),
                            project: s.project.clone(),
                            session_name: s.session_name.clone(),
                            completed_at: s.updated_at.clone(),
                        });
                    }
                }

                self.last_state.insert(s.id.clone(), s.state.clone());
            }
        }

        if self.last_state.len() > 256 {
            let active_ids: std::collections::HashSet<&str> = snapshot
                .values()
                .flat_map(|a| a.sessions.iter().map(|s| s.id.as_str()))
                .collect();
            self.last_state
                .retain(|k, _| active_ids.contains(k.as_str()));
            self.notified_tokens
                .retain(|k, _| active_ids.contains(k.as_str()));
        }

        completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_prefers_custom_and_ai_title_and_detects_turn_duration() {
        let head = json!({
            "type": "user",
            "sessionId": "sess-1",
            "cwd": "C:\\Users\\kare1\\projects\\academy-manager",
            "message": { "content": "로그인 버그 고쳐줘" }
        })
        .to_string();

        let tail = format!(
            "{}\n{}\n{}\n{}",
            json!({
                "type": "assistant",
                "message": {
                    "content": [{ "type": "tool_use", "name": "Edit", "input": { "file_path": "Login.tsx" } }]
                }
            }),
            json!({
                "type": "system",
                "subtype": "turn_duration",
                "durationMs": 4200,
                "timestamp": "2026-12-04T08:00:00Z"
            }),
            json!({
                "type": "ai-title",
                "aiTitle": "로그인 화면 버그 수정"
            }),
            json!({
                "type": "file-history-snapshot"
            })
        );

        let info = parse_claude_session(&head, &tail, None);
        assert_eq!(info.project.as_deref(), Some("academy-manager"));
        assert_eq!(info.session_name.as_deref(), Some("로그인 화면 버그 수정"));
        assert_eq!(info.turn_done, Some(true));
        assert_eq!(
            info.completion_token.as_deref(),
            Some("2026-12-04T08:00:00Z")
        );
    }

    #[test]
    fn codex_uses_session_index_thread_name_and_task_complete() {
        let mut idx = HashMap::new();
        idx.insert(
            "thread-99".to_string(),
            "예약 충돌 검사 리팩터링".to_string(),
        );
        let head = json!({
            "type": "session_meta",
            "payload": { "id": "thread-99", "cwd": "/home/user/space-scheduler" }
        })
        .to_string();
        let tail = format!(
            "{}\n{}",
            json!({
                "type": "event_msg",
                "timestamp": "2026-12-04T08:10:00Z",
                "payload": { "type": "task_complete", "turn_id": "t-7" }
            }),
            json!({
                "type": "event_msg",
                "payload": { "type": "token_count" }
            })
        );

        let info = parse_codex_session(&head, &tail, &idx);
        assert_eq!(info.project.as_deref(), Some("space-scheduler"));
        assert_eq!(
            info.session_name.as_deref(),
            Some("예약 충돌 검사 리팩터링")
        );
        assert_eq!(info.turn_done, Some(true));
        assert!(!info.is_subagent);
    }

    #[test]
    fn antigravity_extracts_session_heading_and_completion() {
        let working_md = "# AI Usage Popup v0.3.2\n- [x] Init\n- [/] 세션명 표시 구현\n- [ ] 배포";
        let (title, done) = parse_antigravity_task_md_status(working_md);
        assert_eq!(title.as_deref(), Some("AI Usage Popup v0.3.2"));
        assert_eq!(done, Some(false));

        let done_md = "# AI Usage Popup v0.3.2\n- [x] Init\n- [x] 배포";
        let (title2, done2) = parse_antigravity_task_md_status(done_md);
        assert_eq!(title2.as_deref(), Some("AI Usage Popup v0.3.2"));
        assert_eq!(done2, Some(true));
    }

    #[test]
    fn grok_uses_summary_generated_title_and_turn_completed() {
        let summary = json!({
            "generated_title": "수퍼그록 빌링 파서 추가",
            "session_summary": "fallback"
        })
        .to_string();
        let tail = json!({
            "sessionUpdate": "turn_completed",
            "timestamp": "2026-12-04T08:15:00Z"
        })
        .to_string();

        let (title, done, tok) = parse_grok_session(Some(&summary), "", &tail);
        assert_eq!(title.as_deref(), Some("수퍼그록 빌링 파서 추가"));
        assert_eq!(done, Some(true));
        assert_eq!(tok.as_deref(), Some("2026-12-04T08:15:00Z"));
    }

    #[test]
    fn tracker_seeds_silently_and_notifies_once_on_working_to_done() {
        let mut tracker = ActivityTracker::default();
        let now = Utc::now();
        let ts1 = now.to_rfc3339();

        let make_snap = |state: &str, tok: Option<&str>| {
            let mut m = HashMap::new();
            m.insert(
                "claude".to_string(),
                ProviderActivity {
                    provider_id: "claude".to_string(),
                    state: state.to_string(),
                    sessions: vec![SessionActivity {
                        id: "claude:s1".to_string(),
                        state: state.to_string(),
                        project: Some("academy-manager".to_string()),
                        session_name: "로그인 화면 개선".to_string(),
                        updated_at: ts1.clone(),
                        completion_token: tok.map(ToString::to_string),
                    }],
                    updated_at: ts1.clone(),
                },
            );
            m
        };

        // 1) Startup seed with working session -> zero notifications
        assert!(tracker
            .process_snapshot(&make_snap("working", None), now)
            .is_empty());

        // 2) Transitions to done -> fires 1 notification
        let evs = tracker.process_snapshot(&make_snap("done", Some("turn-1")), now);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].provider_name, "Claude Code");
        assert_eq!(evs[0].session_name, "로그인 화면 개선");

        // 3) Same completed turn polled again -> deduplicated, zero notifications
        assert!(tracker
            .process_snapshot(&make_snap("done", Some("turn-1")), now)
            .is_empty());

        // 4) New turn starts and finishes -> fires 1 new notification
        assert!(tracker
            .process_snapshot(&make_snap("working", None), now)
            .is_empty());
        let evs2 = tracker.process_snapshot(&make_snap("done", Some("turn-2")), now);
        assert_eq!(evs2.len(), 1);
    }
}

#[cfg(test)]
mod office_session_tests {
    use super::*;
    #[test]
    fn skip_child_agents_and_honor_the_latest_name() {
        let index = HashMap::from([("a".to_string(), "학생 보고서".to_string())]);
        let head = r#"{"type":"session_meta","payload":{"id":"a","source":{"subagent":{"thread_spawn":{}}}}}"#;
        let got = parse_codex_session(head, "", &index);
        assert!(got.is_subagent);
        assert_eq!(got.session_name.as_deref(), Some("학생 보고서"));
        let root = r#"{"type":"session_meta","payload":{"id":"a","source":"vscode"}}"#;
        let work = parse_codex_session(
            root,
            r#"{"type":"event_msg","payload":{"type":"task_started"}}"#,
            &index,
        );
        assert!(!work.is_subagent);
        assert_eq!(work.turn_done, Some(false));
    }
}

#[cfg(test)]
mod reaction_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn aborted_turns_do_not_have_a_success_marker() {
        let codex = json!({"type":"event_msg","timestamp":"2026-12-12T00:00:00Z",
            "payload":{"type":"turn_aborted","turn_id":"a"}})
        .to_string();
        let c = parse_codex_session("", &codex, &HashMap::new());
        assert_eq!(c.turn_done, Some(true));
        assert_eq!(c.completion_token, None);
        let claude = json!({"type":"user","timestamp":"2026-12-12T00:00:00Z",
            "message":{"content":"[Request interrupted by user]"}})
        .to_string();
        let cl = parse_claude_session("", &claude, None);
        assert_eq!(cl.completion_token, None);
        let grok =
            json!({"sessionUpdate":"turn_aborted","timestamp":"2026-12-12T00:00:00Z"}).to_string();
        assert_eq!(parse_grok_session(None, "", &grok).2, None);
    }

    #[test]
    fn celebrate_once_even_when_a_sibling_is_still_working() {
        let now = Utc::now();
        let ts = now.to_rfc3339();
        let job = |id: &str, status: &str, token: Option<&str>| SessionActivity {
            id: id.into(),
            state: status.into(),
            updated_at: ts.clone(),
            session_name: id.into(),
            project: None,
            completion_token: token.map(str::to_owned),
        };
        let snap = |first: SessionActivity| {
            let act =
                build_provider_activity("codex", vec![first, job("b", "working", None)]).unwrap();
            HashMap::from([("codex".into(), act)])
        };
        let mut t = ActivityTracker::default();
        let working = snap(job("a", "working", None));
        assert!(t.process_snapshot(&working, now).is_empty());
        assert!(t
            .process_snapshot(&snap(job("a", "done", None)), now)
            .is_empty());
        t.process_snapshot(&working, now);
        let done = snap(job("a", "done", Some("a-done")));
        let events = t.process_snapshot(&done, now);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].provider_id, "codex");
        assert_eq!(events[0].session_name, "a");
        assert_eq!(done["codex"].state, "working");
        assert!(t.process_snapshot(&done, now).is_empty());
        assert!(ActivityTracker::default()
            .process_snapshot(&done, now)
            .is_empty());
    }
}

#[cfg(test)]
mod completion_regressions {
    use super::*;
    fn snapshot(
        now: DateTime<Utc>,
        token: Option<&str>,
        count: usize,
    ) -> HashMap<String, ProviderActivity> {
        let jobs = (0..count)
            .map(|i| SessionActivity {
                id: format!("codex:{i}"),
                state: if i == 0 && token.is_some() {
                    "done".into()
                } else {
                    "working".into()
                },
                updated_at: now.to_rfc3339(),
                project: None,
                session_name: format!("job {i}"),
                completion_token: if i == 0 {
                    token.map(str::to_owned)
                } else {
                    None
                },
            })
            .collect();
        HashMap::from([(
            "codex".into(),
            build_provider_activity("codex", jobs).unwrap(),
        )])
    }
    #[test]
    fn consecutive_turns_without_an_intermediate_working_tick() {
        let mut tracker = ActivityTracker::default();
        let now = Utc::now();
        tracker.process_snapshot(&snapshot(now, None, 1), now);
        for (id, want) in [("one", 1), ("one", 0), ("two", 1), ("two", 0)] {
            assert_eq!(
                tracker
                    .process_snapshot(&snapshot(now, Some(id), 1), now)
                    .len(),
                want
            );
        }
        let old = now - chrono::Duration::seconds(90);
        assert!(tracker
            .process_snapshot(&snapshot(old, Some("old"), 1), now)
            .is_empty());
    }
    #[test]
    fn one_finished_three_still_working() {
        let mut tracker = ActivityTracker::default();
        let now = Utc::now();
        let first = snapshot(now, None, 4);
        assert_eq!(first["codex"].sessions.len(), 4);
        tracker.process_snapshot(&first, now);
        let after = snapshot(now, Some("new"), 4);
        assert_eq!(tracker.process_snapshot(&after, now).len(), 1);
        assert_eq!(after["codex"].state, "working");
    }
}

#[test]
fn collaborators_count_as_one_working_parent() {
    let mut sessions = vec![];
    let mut children = HashMap::new();
    let parsed = parse_codex_session(
        r#"{"type":"session_meta","payload":{"source":{"subagent":{"thread_spawn":{"parent_thread_id":"main"}}}}}"#,
        r#"{"type":"event_msg","payload":{"type":"task_started"}}"#,
        &HashMap::new(),
    );
    let parent = parsed.parent_id.unwrap();
    assert_eq!(parent, "main");
    record_child(&mut children, &parent, "01".into());
    record_child(&mut children, &parent, "02".into());
    apply_collaboration(&mut sessions, "codex", children, &HashMap::new());
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "codex:main");
    assert!(sessions[0].session_name.starts_with("협업 2명"));
    assert_eq!(sessions[0].updated_at, "02");
    assert!(sessions[0].completion_token.is_none());
    assert_eq!(sessions[0].state, "working");
}
