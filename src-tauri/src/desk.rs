//! Keep only completion metadata and the teacher's own decisions, never chat text.
use crate::models::{AppSettings, ProviderActivity};
use crate::AppState;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Emitter, State};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Slip {
    pub key: String,
    pub provider_id: String,
    pub session_id: String,
    pub session_name: String,
    pub project: Option<String>,
    pub completed_at: String,
    pub files: Vec<String>,
    pub question: bool,
    pub state: String,
    pub note: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
}

#[derive(Default)]
pub struct Inbox {
    rows: Vec<Slip>,
    last_bulk: HashSet<String>,
    automated: Option<HashSet<String>>,
    sessions: HashMap<String, Option<String>>,
    failed: bool,
}
fn path() -> Option<PathBuf> {
    Some(
        dirs::data_dir()?
            .join("ai-usage-popup")
            .join("inbox-v1.json"),
    )
}
fn read(p: &Path) -> Option<Vec<Slip>> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}
impl Inbox {
    pub fn load() -> Self {
        let Some(p) = path() else {
            return Self::default();
        };
        let backup = p.with_extension("bak");
        let data = read(&p).or_else(|| read(&backup));
        Self {
            failed: data.is_none() && (p.exists() || backup.exists()),
            rows: data.unwrap_or_default(),
            ..Default::default()
        }
    }
    fn commit(&mut self, rows: Vec<Slip>) -> Result<(), String> {
        if self.failed {
            return Err("결재함 기록을 읽을 수 없어 기존 파일을 보존했습니다.".into());
        }
        let p = path().ok_or("저장 폴더를 찾지 못했습니다.")?;
        let data = serde_json::to_string(&rows).map_err(|e| e.to_string())?;
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?
        }
        crate::config::atomic_save_if_valid(&p, &data, read(&p).is_some())
            .map_err(|e| format!("결재함 저장 실패 · {e}"))?;
        self.rows = rows;
        Ok(())
    }
    fn filtered(&mut self, settings: &AppSettings) -> Vec<Slip> {
        if !settings.show_live_activity {
            return vec![];
        }
        if settings.enabled_providers.codex && self.automated.is_none() {
            self.automated = Some(existing_jobs(&self.rows))
        }
        self.rows
            .iter()
            .filter(|r| {
                settings.show_live_activity && settings.enabled_providers.includes(&r.provider_id)
            })
            .map(|row| {
                let mut copy = row.clone();
                copy.automatic = self
                    .automated
                    .as_ref()
                    .is_some_and(|ids| ids.contains(&row.session_id));
                copy
            })
            .collect()
    }
    // Validate the snapshot shown at confirmation time before doing a single write.
    fn bulk_rows(
        &self,
        settings: &AppSettings,
        keys: &[String],
        undo: bool,
    ) -> Result<Vec<Slip>, String> {
        let mut wanted: HashSet<&str> = keys.iter().map(String::as_str).collect();
        if wanted.is_empty() || wanted.len() != keys.len() || !settings.show_live_activity {
            return Err("결재할 항목을 확인하세요.".into());
        }
        let (from, to) = if undo {
            ("approved", "pending")
        } else {
            ("pending", "approved")
        };
        let mut rows = self.rows.clone();
        for row in &mut rows {
            if !wanted.remove(row.key.as_str()) {
                continue;
            }
            if row.state != from
                || row.automatic
                || !settings.enabled_providers.includes(&row.provider_id)
                || self
                    .automated
                    .as_ref()
                    .is_some_and(|ids| ids.contains(&row.session_id))
                || (undo && !self.last_bulk.contains(&row.key))
            {
                return Err("처리 상태가 바뀌었습니다. 결재함을 다시 확인하세요.".into());
            }
            row.state = to.into();
        }
        if !wanted.is_empty() {
            return Err("목록이 바뀌었습니다. 결재함을 다시 확인하세요.".into());
        }
        Ok(rows)
    }
    fn merge(&self, arrivals: Vec<Slip>, settings: &AppSettings) -> Option<Vec<Slip>> {
        let mut known: HashSet<_> = self.rows.iter().map(|s| s.key.clone()).collect();
        let mut new: Vec<_> = arrivals
            .into_iter()
            .filter(|r| {
                settings.show_live_activity
                    && settings.enabled_providers.includes(&r.provider_id)
                    && known.insert(r.key.clone())
            })
            .collect();
        if new.is_empty() {
            return None;
        }
        // Keep unread, deferred and revision items until explicitly handled.
        let cutoff = (Utc::now() - chrono::Duration::days(30)).to_rfc3339();
        new.extend(
            self.rows
                .iter()
                .filter(|r| {
                    r.state != "approved"
                        || r.completed_at >= cutoff
                        || self.last_bulk.contains(&r.key)
                })
                .cloned(),
        );
        new.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        Some(new)
    }
}

// A non-interactive 'codex exec' is a subprocess, not a navigable Desktop
// conversation. Never infer this just from a file name or a project called run.
pub(crate) fn noninteractive(meta: &Value) -> bool {
    meta["source"] == "exec" && meta["originator"] == "codex_exec"
}

fn existing_jobs(rows: &[Slip]) -> HashSet<String> {
    use std::io::{BufRead, BufReader, Read};
    let mut pending: HashSet<&str> = rows
        .iter()
        .filter_map(|r| r.session_id.strip_prefix("codex:"))
        .collect();
    let mut automatic = HashSet::new();
    if pending.is_empty() {
        return automatic;
    }
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".codex"))
    }
    if let Some(custom) = std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()) {
        roots.push(PathBuf::from(custom))
    }
    roots.sort();
    roots.dedup();
    for root in roots {
        for folder in ["sessions", "archived_sessions"] {
            for entry in walkdir::WalkDir::new(root.join(folder))
                .max_depth(6)
                .into_iter()
                .filter_map(Result::ok)
            {
                if pending.is_empty() {
                    return automatic;
                }
                if !entry.file_type().is_file() {
                    continue;
                }
                let Some(stem) = entry.path().file_stem().and_then(|x| x.to_str()) else {
                    continue;
                };
                let Some(id) = stem.get(stem.len().saturating_sub(36)..) else {
                    continue;
                };
                if !pending.contains(id) {
                    continue;
                }
                let Ok(f) = fs::File::open(entry.path()) else {
                    continue;
                };
                let mut line = String::new();
                if BufReader::new(f.take(256 * 1024))
                    .read_line(&mut line)
                    .is_err()
                {
                    continue;
                }
                let Ok(meta) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if meta["type"] != "session_meta" || meta["payload"]["id"] != id {
                    continue;
                }
                pending.remove(id);
                if noninteractive(&meta["payload"]) {
                    automatic.insert(format!("codex:{id}"));
                }
            }
        }
    }
    automatic
}

fn ask(text: &str) -> bool {
    let t = text
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '.' | '!' | '。'));
    t.ends_with('?')
        || t.ends_with('？')
        || [
            "알려 주세요",
            "확인해 주세요",
            "선택해 주세요",
            "정해 주세요",
            "승인해 주세요",
            "허용해 주세요",
            "말씀해 주세요",
            "알려주세요",
            "확인해주세요",
            "답해 주세요",
            "승인이 필요합니다",
        ]
        .iter()
        .any(|k| t.ends_with(k))
}
fn document(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 4
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && matches!(b[2], b'/' | b'\\')
        && !s[2..].contains(':')
        && !s.contains(['"', '\0', '\n', '\r', '|', '<', '>'])
        && !s
            .split(['/', '\\'])
            .any(|v| v == ".." || v.ends_with('.') || v.ends_with(' '))
        && matches!(
            s.rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "pdf"
                | "pptx"
                | "docx"
                | "xlsx"
                | "hwpx"
                | "hwp"
                | "md"
                | "txt"
                | "png"
                | "jpeg"
                | "jpg"
                | "gif"
                | "webp"
                | "mp4"
                | "mov"
                | "mp3"
                | "wav"
                | "csv"
                | "html"
                | "zip"
        )
}
fn files(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        for (start, stop) in [
            ("](<", ">"),
            ("](", ")"),
            ("path=\"", "\""),
            ("\u{60}", "\u{60}"),
            ("", ""),
        ] {
            let mut parts = line.split(start);
            let mut add = |raw: &str| {
                let raw = raw
                    .trim()
                    .trim_matches(['<', '>'])
                    .trim_start_matches("file:///")
                    .replace("%20", " ");
                if out.len() < 12 && document(&raw) && !out.contains(&raw) {
                    out.push(raw);
                }
            };
            if start.is_empty() {
                add(line)
            } else {
                parts.next();
                for item in parts {
                    if let Some((raw, _)) = item.split_once(stop) {
                        add(raw)
                    }
                }
            }
        }
    }
    out
}

#[derive(Default)]
pub struct Batch {
    pub slips: Vec<Slip>,
    pub folders: HashMap<String, Option<String>>,
}
fn stamp(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}
fn complete(
    provider: &str,
    sid: &str,
    name: &str,
    project: &Option<String>,
    at: &str,
    token: &str,
    text: &str,
) -> Option<Slip> {
    let time = stamp(at)?;
    let age = (Utc::now() - time).num_seconds();
    if !(-5..=900).contains(&age) {
        return None;
    }
    Some(Slip {
        key: format!("{sid}|{token}"),
        provider_id: provider.into(),
        session_id: sid.into(),
        session_name: name.into(),
        project: project.clone(),
        completed_at: time.to_rfc3339(),
        question: ask(text),
        files: files(text),
        state: "pending".into(),
        note: String::new(),
        folder: None,
        automatic: false,
    })
}
impl Batch {
    // Include short turns that have already been followed by a new prompt.
    pub fn collect(
        &mut self,
        provider: &str,
        sid: &str,
        name: &str,
        project: &Option<String>,
        tail: &str,
        head: &str,
    ) {
        let sid = format!("{provider}:{sid}");
        let claude = provider == "claude";
        let folder = if claude {
            head.lines().take(6).find_map(|line| {
                let j: Value = serde_json::from_str(line).ok()?;
                j["cwd"].as_str().map(str::to_string)
            })
        } else {
            None
        };
        self.folders.insert(sid.clone(), folder.clone());
        for line in tail.lines() {
            if !(if claude {
                line.contains("\"end_turn\"")
            } else {
                line.contains("\"task_complete\"") || line.contains("\"turn_complete\"")
            }) {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(at) = v["timestamp"].as_str() else {
                continue;
            };
            let p = &v["payload"];
            let (token, text) = if claude {
                let msg = &v["message"];
                if v["type"] != "assistant"
                    || msg["stop_reason"] != "end_turn"
                    || v["isApiErrorMessage"] == true
                {
                    continue;
                }
                let text = msg["content"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter(|x| x["type"] == "text")
                            .filter_map(|x| x["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                (msg["id"].as_str().unwrap_or(at), text)
            } else {
                if v["type"] != "event_msg"
                    || !matches!(p["type"].as_str(), Some("task_complete" | "turn_complete"))
                {
                    continue;
                }
                (
                    p["turn_id"].as_str().unwrap_or(at),
                    p["last_agent_message"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                )
            };
            if let Some(mut entry) = complete(provider, &sid, name, project, at, token, &text) {
                entry.folder = folder.clone();
                self.slips.push(entry)
            }
        }
    }
    pub fn include_others(&mut self, snapshot: &HashMap<String, ProviderActivity>) {
        for (provider, activity) in snapshot {
            for session in &activity.sessions {
                if session.state != "done" {
                    continue;
                }
                let Some(token) = session.completion_token.as_deref() else {
                    continue;
                };
                if matches!(provider.as_str(), "claude" | "codex")
                    && self.slips.iter().any(|s| s.session_id == session.id)
                {
                    continue;
                }
                let at = if stamp(token).is_some() {
                    token
                } else {
                    &session.updated_at
                };
                if let Some(entry) = complete(
                    provider,
                    &session.id,
                    &session.session_name,
                    &session.project,
                    at,
                    token,
                    "",
                ) {
                    self.slips.push(entry)
                }
            }
        }
    }
}
pub fn ingest(app: &AppHandle, state: &AppState, batch: Batch) {
    let Ok(settings) = state.settings.lock().map(|s| s.clone()) else {
        return;
    };
    if !settings.show_live_activity {
        return;
    }
    let Ok(mut inbox) = state.inbox.lock() else {
        return;
    };
    inbox.sessions = batch.folders;
    if let Some(rows) = inbox.merge(batch.slips, &settings) {
        match inbox.commit(rows) {
            Ok(()) => {
                let _ = app.emit("office:inbox", inbox.filtered(&settings));
            }
            Err(msg) => {
                let _ = app.emit("settings:error", msg);
            }
        }
    }
}

#[tauri::command]
pub fn get_inbox(state: State<'_, AppState>) -> Result<Vec<Slip>, String> {
    let s = state.settings.lock().map_err(|_| "설정 읽기 실패")?;
    let mut inbox = state.inbox.lock().map_err(|_| "결재함 읽기 실패")?;
    if inbox.failed {
        return Err("결재함을 읽지 못했습니다. 원본을 보존했습니다.".into());
    }
    Ok(inbox.filtered(&s))
}
#[tauri::command]
pub fn decide(
    app: AppHandle,
    state: State<'_, AppState>,
    key: String,
    decision: String,
    note: String,
) -> Result<Vec<Slip>, String> {
    if !matches!(
        decision.as_str(),
        "pending" | "later" | "approved" | "revision"
    ) || note.chars().count() > 1200
    {
        return Err("처리 내용 또는 수정 메모를 확인하세요.".into());
    }
    let s = state.settings.lock().map_err(|_| "설정 읽기 실패")?;
    let mut inbox = state.inbox.lock().map_err(|_| "결재함 읽기 실패")?;
    let mut rows = inbox.rows.clone();
    let row = rows
        .iter_mut()
        .find(|r| {
            r.key == key && s.show_live_activity && s.enabled_providers.includes(&r.provider_id)
        })
        .ok_or("항목을 찾을 수 없습니다.")?;
    row.state = decision;
    row.note = note;
    inbox.commit(rows)?;
    inbox.last_bulk.remove(&key);
    let list = inbox.filtered(&s);
    let _ = app.emit("office:inbox", &list);
    Ok(list)
}

#[tauri::command]
pub fn decide_bulk(
    app: AppHandle,
    state: State<'_, AppState>,
    keys: Vec<String>,
    undo: bool,
) -> Result<Vec<Slip>, String> {
    let s = state.settings.lock().map_err(|_| "설정 읽기 실패")?;
    let mut inbox = state.inbox.lock().map_err(|_| "결재함 읽기 실패")?;
    if s.show_live_activity && s.enabled_providers.codex && inbox.automated.is_none() {
        inbox.automated = Some(existing_jobs(&inbox.rows));
    }
    let rows = inbox.bulk_rows(&s, &keys, undo)?;
    inbox.commit(rows)?;
    if undo {
        inbox.last_bulk.clear();
    } else {
        inbox.last_bulk = keys.into_iter().collect();
    }
    let list = inbox.filtered(&s);
    let _ = app.emit("office:inbox", &list);
    Ok(list)
}

fn valid_session(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

#[cfg(windows)]
pub(crate) fn open(target: &str) -> Result<(), String> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            op: *const u16,
            path: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let wide: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let op: Vec<u16> = "open".encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result <= 32 {
        Err("연결된 앱을 열지 못했습니다.".into())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
pub(crate) fn open(_target: &str) -> Result<(), String> {
    Err("Windows 앱에서만 열 수 있습니다.".into())
}

#[tauri::command]
pub async fn open_work(
    state: State<'_, AppState>,
    session_id: String,
    key: Option<String>,
    file: Option<usize>,
) -> Result<(), String> {
    let (service, id) = session_id.split_once(':').ok_or("세션 정보가 없습니다.")?;
    let (folder, output) = {
        let s = state.settings.lock().map_err(|_| "설정 읽기 실패")?;
        if !s.show_live_activity || !s.enabled_providers.includes(service) {
            return Err("비활성 조교입니다.".into());
        }
        let inbox = state.inbox.lock().map_err(|_| "결재함 읽기 실패")?;
        let row = inbox
            .rows
            .iter()
            .find(|r| r.session_id == session_id && key.as_ref().is_none_or(|k| r.key == *k));
        if file.is_none()
            && inbox
                .automated
                .as_ref()
                .is_some_and(|ids| ids.contains(&session_id))
        {
            return Err("자동 실행은 대화로 열 수 없습니다.".into());
        }
        let active = inbox.sessions.get(&session_id);
        if row.is_none() && active.is_none() {
            return Err("세션 기록이 갱신됐습니다. 다시 열어 주세요.".into());
        }
        let output = if let Some(index) = file {
            Some(
                row.and_then(|r| r.files.get(index))
                    .filter(|p| document(p))
                    .ok_or("지원하지 않는 파일입니다.")?
                    .clone(),
            )
        } else {
            None
        };
        (
            active
                .cloned()
                .flatten()
                .or_else(|| row.and_then(|r| r.folder.clone())),
            output,
        )
    };
    if let Some(path) = output {
        let target = Path::new(&path);
        if !target.is_file() {
            return Err("파일이 이동됐거나 드라이브에 연결되지 않았습니다.".into());
        }
        return open(&path);
    }
    if !valid_session(id) {
        return Err("세션 ID를 확인할 수 없습니다.".into());
    }
    if service == "codex" {
        return open(&format!("codex://threads/{id}"));
    }
    if service == "claude" {
        let cli = crate::providers::claude::find_claude_cli_path()
            .ok_or("Claude Code를 찾지 못했습니다.")?;
        let mut cmd = std::process::Command::new(cli);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x10);
        }
        if let Some(f) = folder.filter(|f| {
            Path::new(f).is_absolute() && !f.starts_with(['\\', '/']) && Path::new(f).is_dir()
        }) {
            cmd.current_dir(f);
        }
        return cmd
            .args(["--resume", id])
            .spawn()
            .map(|_| ())
            .map_err(|_| "Claude 세션을 열지 못했습니다.".to_string());
    }
    Err("해당 앱에서 작업 제목으로 찾아주세요.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn log(turn: &str, message: &str) -> String {
        json!({"type":"event_msg","timestamp":Utc::now().to_rfc3339(),"payload":{"turn_id":turn,"type":"task_complete","last_agent_message":message}}).to_string()
    }
    #[test]
    fn detect_local_outputs_only() {
        let msg="[발표 자료](<C:/기획안/설명회 발표.pdf>) 및 [영상](N:/자료/영상.mp4) [사이트](https://example.com/a.pdf) [명령](C:/test.exe)";
        assert_eq!(
            files(msg),
            vec!["C:/기획안/설명회 발표.pdf", "N:/자료/영상.mp4"]
        );
        assert_eq!(
            files(":codex-file-citation{path=\"C:\\수업\\어휘집 1.hwpx\" purpose=\"output\"}"),
            vec!["C:\\수업\\어휘집 1.hwpx"]
        );
        for bad in [
            r"\\server\a.pdf",
            "D:/a/../test.txt",
            "C:/bad.cmd",
            "C:/x:abc.pdf",
            "file://a.png",
            "relative.md",
        ] {
            assert!(!document(bad))
        }
    }
    #[test]
    fn consecutive_completions_keep_decisions() {
        let mut b = Batch::default();
        let text = format!(
            "{}\n{}\n{}",
            log("turn-1", "선택해 주세요."),
            log("turn-2", "저장했습니다."),
            log("turn-1", "선택해 주세요.")
        );
        b.collect("codex", "session", "시안", &None, &text, "");
        assert!(b.slips[0].question);
        assert!(!b.slips[1].question);
        let mut inbox = Inbox::default();
        let mut settings = AppSettings::default();
        inbox.rows = inbox.merge(b.slips.clone(), &settings).unwrap();
        assert_eq!(inbox.rows.len(), 2);
        inbox.rows[0].state = "later".into();
        assert!(inbox.merge(b.slips, &settings).is_none());
        assert_eq!(inbox.rows[0].state, "later");
        settings.enabled_providers.codex = false;
        assert!(inbox.filtered(&settings).is_empty());
    }
    #[test]
    fn bulk_only_changes_frozen_pending_rows_and_can_undo_once() {
        let mut settings = AppSettings::default();
        settings.enabled_providers.gemini = false;
        let mut inbox = Inbox::default();
        let mut b = Batch::default();
        b.collect(
            "codex",
            "session",
            "시안",
            &None,
            &log("turn", "확인해 주세요."),
            "",
        );
        let mut base = b.slips.pop().unwrap();
        base.note = "저장 메모".into();
        for (key, state) in [
            ("first", "pending"),
            ("second", "pending"),
            ("old", "approved"),
            ("later", "later"),
            ("draft", "revision"),
            ("new", "pending"),
            ("auto", "pending"),
            ("off", "pending"),
        ] {
            let mut row = base.clone();
            row.key = key.into();
            row.state = state.into();
            row.session_id = key.into();
            if key == "off" {
                row.provider_id = "gemini".into();
            }
            inbox.rows.push(row);
        }
        inbox.automated = Some(HashSet::from(["auto".to_string()]));
        let before = inbox.rows.clone();
        let keys = vec!["first".into(), "second".into()];
        for bad in ["later", "draft", "auto", "old", "off", "missing", "first"] {
            assert!(inbox
                .bulk_rows(&settings, &["first".into(), bad.into()], false)
                .is_err());
            assert_eq!(inbox.rows, before);
        }
        inbox.rows = inbox.bulk_rows(&settings, &keys, false).unwrap();
        inbox.last_bulk = keys.iter().cloned().collect();
        assert_eq!(&inbox.rows[2..], &before[2..]);
        assert_eq!(inbox.rows[0].state, "approved");
        assert_eq!(inbox.rows[1].note, "저장 메모");
        assert!(inbox.bulk_rows(&settings, &["old".into()], true).is_err());
        assert_eq!(inbox.bulk_rows(&settings, &keys, true).unwrap(), before);
        assert!(inbox.bulk_rows(&settings, &keys, false).is_err());
    }
    #[test]
    fn only_finished_claude_text() {
        let mut b = Batch::default();
        let v=json!({"timestamp":Utc::now().to_rfc3339(),"type":"assistant","message":{"id":"msg1","stop_reason":"end_turn","content":[{"type":"text","text":"[파일](<N:/수업 1.pdf>) 진행할까요?"}]}}).to_string();
        b.collect("claude", "s1", "x", &None, &v, "");
        assert_eq!(b.slips.len(), 1);
        assert!(b.slips[0].question);
        assert_eq!(b.slips[0].files.len(), 1);
        assert!(!serde_json::to_string(&b.slips)
            .unwrap()
            .contains("진행할까요"));
        b.collect(
            "claude",
            "s1",
            "x",
            &None,
            &v.replace("end_turn", "tool_use"),
            "",
        );
        assert_eq!(b.slips.len(), 1);
    }
    #[test]
    fn ids_are_strict() {
        assert!(valid_session("01234567-1234-1234-1234-123456789abc"));
        assert!(!valid_session("foo ?test"));
        assert!(!valid_session("123"));
    }
}

#[cfg(test)]
mod persistence {
    use super::*;
    #[test]
    fn saved_decisions_survive_reopen_and_previous_copy_is_valid() {
        let path =
            std::env::temp_dir().join(format!("inbox-test-{}.json", Utc::now().timestamp_micros()));
        let mut row = complete(
            "codex",
            "codex:a",
            "시안",
            &None,
            &Utc::now().to_rfc3339(),
            "turn-a",
            "시안을 골라 주세요.",
        )
        .unwrap();
        for decision in ["pending", "later", "revision", "approved"] {
            row.state = decision.into();
            if decision == "revision" {
                row.note = "내용 점검".into()
            }
            crate::config::atomic_save_if_valid(
                &path,
                &serde_json::to_string(&vec![row.clone()]).unwrap(),
                read(&path).is_some(),
            )
            .unwrap();
            assert_eq!(read(&path).unwrap(), vec![row.clone()]);
        }
        assert_eq!(
            read(&path.with_extension("bak")).unwrap()[0].state,
            "revision"
        );
        fs::remove_file(path.with_extension("bak")).unwrap();
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod automated_tests {
    use super::*;
    #[test]
    fn use_source_not_project_name() {
        let real =
            serde_json::json!({"source":"vscode","originator":"Codex Desktop","cwd":"C:/tmp/run"});
        let automation =
            serde_json::json!({"source":"exec","originator":"codex_exec","cwd":"C:/tasks"});
        assert!(!noninteractive(&real));
        assert!(noninteractive(&automation));
    }
    #[test]
    fn separate_history_does_not_edit_saved_records() {
        let row = complete(
            "codex",
            "codex:s",
            "run",
            &None,
            &Utc::now().to_rfc3339(),
            "turn1",
            "",
        )
        .unwrap();
        let mut inbox = Inbox {
            rows: vec![row],
            automated: Some(HashSet::from(["codex:s".to_owned()])),
            ..Default::default()
        };
        assert!(inbox.filtered(&AppSettings::default())[0].automatic);
        assert!(!inbox.rows[0].automatic);
        assert!(!serde_json::to_string(&inbox.rows)
            .unwrap()
            .contains("automatic"));
    }
}
