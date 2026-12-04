use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::Value;
use walkdir::WalkDir;

use crate::models::ProviderActivity;
use crate::providers::home_dir;

const WORKING_WINDOW_SECS: u64 = 90;
const RECENT_WINDOW_SECS: u64 = 15 * 60;
const TAIL_BYTES: u64 = 32 * 1024;
const HEAD_BYTES: usize = 4 * 1024;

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
    // Drop partial first line if we seeked into the middle of a line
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

fn classify_state(modified: SystemTime) -> Option<(&'static str, String)> {
    let elapsed = SystemTime::now().duration_since(modified).unwrap_or(Duration::ZERO);
    let secs = elapsed.as_secs();
    if secs > RECENT_WINDOW_SECS {
        return None;
    }
    let dt: DateTime<Utc> = modified.into();
    let state = if secs <= WORKING_WINDOW_SECS {
        "working"
    } else {
        "recent"
    };
    Some((state, dt.to_rfc3339()))
}

fn format_tool_action(tool_name: &str, input: Option<&Value>) -> String {
    let lower = tool_name.to_lowercase();
    let file_hint = input
        .and_then(|v| {
            v.get("file_path")
                .or_else(|| v.get("path"))
                .or_else(|| v.get("TargetFile"))
                .or_else(|| v.get("AbsolutePath"))
                .and_then(Value::as_str)
        })
        .and_then(path_basename);

    let cmd_hint = input
        .and_then(|v| {
            v.get("command")
                .or_else(|| v.get("cmd"))
                .or_else(|| v.get("CommandLine"))
                .and_then(Value::as_str)
        })
        .map(|c| truncate_chars(c, 22));

    if lower.contains("edit") || lower.contains("write") || lower.contains("patch") {
        match file_hint {
            Some(f) => format!("파일 수정 · {f}"),
            None => "코드 수정 중".to_string(),
        }
    } else if lower.contains("bash") || lower.contains("shell") || lower.contains("exec") {
        match cmd_hint {
            Some(c) if !c.is_empty() => format!("명령 실행 · {c}"),
            _ => "터미널 명령 실행".to_string(),
        }
    } else if lower.contains("read") || lower.contains("view") {
        match file_hint {
            Some(f) => format!("파일 분석 · {f}"),
            None => "코드 읽는 중".to_string(),
        }
    } else if lower.contains("grep") || lower.contains("glob") || lower.contains("search") {
        if lower.contains("web") {
            "웹 검색 중".to_string()
        } else {
            "코드 탐색 중".to_string()
        }
    } else if lower.contains("agent") || lower.contains("task") {
        "서브 에이전트 작업".to_string()
    } else {
        format!("도구 실행 · {}", truncate_chars(tool_name, 18))
    }
}

fn sanitize_prompt(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('<')
        || trimmed.starts_with("{")
        || trimmed == "."
    {
        return None;
    }
    let first_line = trimmed
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('<') && !l.starts_with('#'))?;
    let out = truncate_chars(first_line, 34);
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Parse tail lines of a Claude Code `.jsonl` session log.
pub fn parse_claude_activity_tail(tail: &str) -> (Option<String>, Option<String>) {
    let mut project: Option<String> = None;
    let mut latest_tool: Option<String> = None;
    let mut latest_prompt: Option<String> = None;

    for line in tail.lines().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };

        if project.is_none() {
            if let Some(cwd) = v.get("cwd").and_then(Value::as_str) {
                project = path_basename(cwd);
            }
        }

        let typ = v.get("type").and_then(Value::as_str).unwrap_or("");
        if typ == "assistant" && latest_tool.is_none() {
            if let Some(content) = v
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
            {
                for block in content.iter().rev() {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        if let Some(name) = block.get("name").and_then(Value::as_str) {
                            latest_tool = Some(format_tool_action(name, block.get("input")));
                            break;
                        }
                    }
                }
            }
        } else if typ == "user" && latest_prompt.is_none() {
            if let Some(msg_content) = v.get("message").and_then(|m| m.get("content")) {
                if let Some(s) = msg_content.as_str() {
                    latest_prompt = sanitize_prompt(s);
                } else if let Some(arr) = msg_content.as_array() {
                    for block in arr {
                        if block.get("type").and_then(Value::as_str) == Some("text") {
                            if let Some(text) = block.get("text").and_then(Value::as_str) {
                                if let Some(clean) = sanitize_prompt(text) {
                                    latest_prompt = Some(clean);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        if project.is_some() && latest_tool.is_some() && latest_prompt.is_some() {
            break;
        }
    }

    (project, latest_tool.or(latest_prompt))
}

fn newest_file_matching<F>(roots: &[PathBuf], max_depth: usize, predicate: F) -> Option<(PathBuf, SystemTime)>
where
    F: Fn(&Path) -> bool,
{
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(RECENT_WINDOW_SECS))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut best: Option<(PathBuf, SystemTime)> = None;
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
            if best.as_ref().is_none_or(|(_, prev)| modified > *prev) {
                best = Some((path.to_path_buf(), modified));
            }
        }
    }
    best
}

fn detect_claude_activity() -> Option<ProviderActivity> {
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

    let (path, modified) = newest_file_matching(&roots, 4, |p| {
        p.extension().and_then(|e| e.to_str()) == Some("jsonl")
    })?;
    let (state, updated_at) = classify_state(modified)?;
    let tail = read_file_tail(&path, TAIL_BYTES).unwrap_or_default();
    let (project, summary) = parse_claude_activity_tail(&tail);

    Some(ProviderActivity {
        provider_id: "claude".to_string(),
        state: state.to_string(),
        project,
        summary: summary.unwrap_or_else(|| {
            if state == "working" {
                "응답 생성 중".to_string()
            } else {
                "최근 세션 활동".to_string()
            }
        }),
        updated_at,
    })
}

pub fn parse_codex_activity(head: &str, tail: &str) -> (Option<String>, Option<String>) {
    let mut project: Option<String> = None;
    for line in head.lines().take(12) {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(cwd) = v
                .get("payload")
                .and_then(|p| p.get("cwd"))
                .or_else(|| v.get("cwd"))
                .and_then(Value::as_str)
            {
                project = path_basename(cwd);
                break;
            }
        }
    }

    let mut latest_tool: Option<String> = None;
    let mut latest_prompt: Option<String> = None;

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

        if (typ == "response_item" || ptype == "function_call" || ptype == "custom_tool_call")
            && latest_tool.is_none()
        {
            if ptype == "function_call" || ptype == "custom_tool_call" {
                if let Some(name) = payload.get("name").and_then(Value::as_str) {
                    let parsed_args = payload
                        .get("arguments")
                        .and_then(Value::as_str)
                        .and_then(|s| serde_json::from_str::<Value>(s).ok());
                    latest_tool = Some(format_tool_action(name, parsed_args.as_ref()));
                }
            }
        } else if typ == "event_msg" && ptype == "user_message" && latest_prompt.is_none() {
            if let Some(msg) = payload
                .get("message")
                .or_else(|| payload.get("text"))
                .and_then(Value::as_str)
            {
                latest_prompt = sanitize_prompt(msg);
            }
        }

        if latest_tool.is_some() && latest_prompt.is_some() {
            break;
        }
    }

    (project, latest_tool.or(latest_prompt))
}

fn detect_codex_activity() -> Option<ProviderActivity> {
    let mut roots = Vec::new();
    if let Ok(custom) = std::env::var("CODEX_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            roots.push(PathBuf::from(trimmed).join("sessions"));
        }
    }
    if let Some(home) = home_dir() {
        roots.push(home.join(".codex").join("sessions"));
    }

    let (path, modified) = newest_file_matching(&roots, 5, |p| {
        p.extension().and_then(|e| e.to_str()) == Some("jsonl")
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("rollout-"))
    })?;
    let (state, updated_at) = classify_state(modified)?;
    let head = read_file_head(&path, HEAD_BYTES).unwrap_or_default();
    let tail = read_file_tail(&path, TAIL_BYTES).unwrap_or_default();
    let (project, summary) = parse_codex_activity(&head, &tail);

    Some(ProviderActivity {
        provider_id: "codex".to_string(),
        state: state.to_string(),
        project,
        summary: summary.unwrap_or_else(|| {
            if state == "working" {
                "코드 작업 중".to_string()
            } else {
                "최근 세션 활동".to_string()
            }
        }),
        updated_at,
    })
}

pub fn parse_antigravity_task_md(content: &str) -> Option<String> {
    // 1) Prefer an actively in-progress checklist item `- [/] ...`
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("- [/]")
            .or_else(|| trimmed.strip_prefix("* [/]"))
        {
            let clean = rest.trim().trim_matches('*');
            if !clean.is_empty() {
                return Some(truncate_chars(clean, 34));
            }
        }
    }
    // 2) Fallback to top markdown heading `# ...`
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# ") {
            let clean = rest.trim();
            if !clean.is_empty() {
                return Some(truncate_chars(clean, 34));
            }
        }
    }
    None
}

fn detect_antigravity_activity() -> Option<ProviderActivity> {
    let home = home_dir()?;
    let brain_root = home.join(".gemini").join("antigravity").join("brain");
    let cli_root = home.join(".gemini").join("antigravity-cli");

    let (path, modified) = newest_file_matching(&[brain_root, cli_root], 4, |p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name == "task.md"
            || name == "implementation_plan.md"
            || p.extension().and_then(|e| e.to_str()) == Some("jsonl")
    })?;
    let (state, updated_at) = classify_state(modified)?;

    let summary = if path.extension().and_then(|e| e.to_str()) == Some("md") {
        fs::read_to_string(&path)
            .ok()
            .and_then(|c| parse_antigravity_task_md(&c))
    } else {
        read_file_tail(&path, TAIL_BYTES)
            .and_then(|t| parse_claude_activity_tail(&t).1)
    };

    Some(ProviderActivity {
        provider_id: "antigravity".to_string(),
        state: state.to_string(),
        project: None,
        summary: summary.unwrap_or_else(|| {
            if state == "working" {
                "에이전트 작업 진행 중".to_string()
            } else {
                "최근 에이전트 세션".to_string()
            }
        }),
        updated_at,
    })
}

fn detect_gemini_activity() -> Option<ProviderActivity> {
    let home = home_dir()?;
    let tmp_root = home.join(".gemini").join("tmp");
    let (path, modified) = newest_file_matching(&[tmp_root], 5, |p| {
        p.extension().and_then(|e| e.to_str()) == Some("json")
            && p.parent()
                .and_then(|d| d.file_name())
                .and_then(|n| n.to_str())
                == Some("chats")
    })?;
    let (state, updated_at) = classify_state(modified)?;

    let summary = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|json| {
            let msgs = json.get("messages")?.as_array()?;
            for m in msgs.iter().rev() {
                if let Some(calls) = m.get("toolCalls").and_then(Value::as_array) {
                    if let Some(last) = calls.last() {
                        if let Some(name) = last.get("name").and_then(Value::as_str) {
                            return Some(format_tool_action(name, last.get("args")));
                        }
                    }
                }
                if m.get("type").and_then(Value::as_str) == Some("user") {
                    if let Some(text) = m.get("content").and_then(Value::as_str) {
                        if let Some(clean) = sanitize_prompt(text) {
                            return Some(clean);
                        }
                    }
                }
            }
            None
        });

    Some(ProviderActivity {
        provider_id: "gemini".to_string(),
        state: state.to_string(),
        project: None,
        summary: summary.unwrap_or_else(|| {
            if state == "working" {
                "Gemini CLI 작업 중".to_string()
            } else {
                "최근 Gemini 세션".to_string()
            }
        }),
        updated_at,
    })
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

    let (path, modified) = newest_file_matching(&roots, 4, |p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name == "updates.jsonl" || name == "signals.json"
    })?;
    let (state, updated_at) = classify_state(modified)?;

    // Decode folder name from `<sessions>/<encoded-cwd>/<session-id>/updates.jsonl`
    let project = path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .map(|s| s.replace("%2F", "/").replace("%5C", "\\").replace("%3A", ":"))
        .and_then(|decoded| path_basename(&decoded));

    let mut summary = None;
    if path.file_name().and_then(|n| n.to_str()) == Some("updates.jsonl") {
        if let Some(tail) = read_file_tail(&path, TAIL_BYTES) {
            for line in tail.lines().rev() {
                let Ok(v) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                if let Some(tool) = v
                    .get("toolName")
                    .or_else(|| v.get("tool"))
                    .and_then(Value::as_str)
                {
                    summary = Some(format_tool_action(tool, v.get("input")));
                    break;
                }
                if let Some(text) = v
                    .get("prompt")
                    .or_else(|| v.get("message"))
                    .and_then(Value::as_str)
                {
                    if let Some(clean) = sanitize_prompt(text) {
                        summary = Some(clean);
                        break;
                    }
                }
            }
        }
    }

    Some(ProviderActivity {
        provider_id: "grok".to_string(),
        state: state.to_string(),
        project,
        summary: summary.unwrap_or_else(|| {
            if state == "working" {
                "Grok Build 작업 중".to_string()
            } else {
                "최근 Grok 세션".to_string()
            }
        }),
        updated_at,
    })
}

/// Fast, purely local scan (<5ms, zero network calls) returning live/recent task status per provider.
pub fn scan_all_live_activities() -> HashMap<String, ProviderActivity> {
    let mut map = HashMap::new();
    for act in [
        detect_claude_activity(),
        detect_codex_activity(),
        detect_antigravity_activity(),
        detect_gemini_activity(),
        detect_grok_activity(),
    ]
    .into_iter()
    .flatten()
    {
        map.insert(act.provider_id.clone(), act);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_claude_live_tool_and_project() {
        let tail = format!(
            "{}\n{}",
            json!({
                "type": "user",
                "cwd": "C:\\Users\\kare1\\projects\\academy-manager",
                "message": { "content": "로그인 버그 고쳐줘" }
            }),
            json!({
                "type": "assistant",
                "cwd": "C:\\Users\\kare1\\projects\\academy-manager",
                "message": {
                    "content": [
                        {
                            "type": "tool_use",
                            "name": "Edit",
                            "input": { "file_path": "src/pages/LoginPage.tsx" }
                        }
                    ]
                }
            })
        );
        let (project, summary) = parse_claude_activity_tail(&tail);
        assert_eq!(project.as_deref(), Some("academy-manager"));
        assert_eq!(summary.as_deref(), Some("파일 수정 · LoginPage.tsx"));
    }

    #[test]
    fn parses_codex_rollout_activity() {
        let head = json!({
            "type": "session_meta",
            "payload": { "cwd": "/home/user/space-scheduler" }
        })
        .to_string();
        let tail = json!({
            "type": "response_item",
            "payload": {
                "type": "function_call",
                "name": "shell_command",
                "arguments": "{\"command\":\"cargo test\"}"
            }
        })
        .to_string();
        let (project, summary) = parse_codex_activity(&head, &tail);
        assert_eq!(project.as_deref(), Some("space-scheduler"));
        assert_eq!(summary.as_deref(), Some("명령 실행 · cargo test"));
    }

    #[test]
    fn parses_antigravity_in_progress_task_md() {
        let md = "# AI Usage Popup\n- [x] Init\n- [/] 도트 캐릭터 구현 및 테스트\n- [ ] 배포";
        assert_eq!(
            parse_antigravity_task_md(md).as_deref(),
            Some("도트 캐릭터 구현 및 테스트")
        );
    }
}
