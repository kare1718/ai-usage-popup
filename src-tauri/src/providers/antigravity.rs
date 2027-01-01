use super::cli::{Cancel, LimitedCommand};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{home_dir, now_iso, ProviderCache};

const CACHE_KEY: &str = "antigravity";
static AGY_STARTUP_DONE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
struct LocalServerCandidate {
    csrf_token: String,
    http_csrf_token: Option<String>,
    https_ports: Vec<u16>,
    extension_port: Option<u16>,
}

fn build_loopback_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .connect_timeout(Duration::from_secs(2))
        // Used exclusively for 127.0.0.1 Antigravity self-signed local language server.
        .danger_accept_invalid_certs(true)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn extract_flag_value(cmdline: &str, flag: &str) -> Option<String> {
    let tokens: Vec<&str> = cmdline.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let cleaned = tok.trim_matches('"');
        if cleaned == flag {
            if let Some(next) = tokens.get(i + 1) {
                let val = next.trim_matches('"').trim();
                if !val.is_empty() && !val.starts_with("--") {
                    return Some(val.to_string());
                }
            }
        } else if let Some(rest) = cleaned.strip_prefix(&format!("{flag}=")) {
            let val = rest.trim_matches('"').trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(windows)]
fn discover_antigravity_servers() -> Vec<LocalServerCandidate> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let ps_script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$procs = Get-CimInstance Win32_Process | Where-Object {
  $_.Name -match 'language_server' -and ($_.CommandLine -match 'antigravity' -or $_.ExecutablePath -match 'antigravity')
}
$out = @()
foreach ($p in $procs) {
  $ports = @(Get-NetTCPConnection -OwningProcess $p.ProcessId -State Listen | Select-Object -ExpandProperty LocalPort -Unique)
  $out += [PSCustomObject]@{
    pid = $p.ProcessId
    cmd = $p.CommandLine
    ports = $ports
  }
}
$out | ConvertTo-Json -Compress -Depth 4
"#;

    let Ok(output) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .limited(
            Duration::from_secs(8),
            &std::sync::atomic::AtomicBool::new(false),
        )
    else {
        return vec![];
    };

    if !output.status.success() {
        return vec![];
    }

    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if raw.is_empty() || raw == "null" {
        return vec![];
    }

    let parsed: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return vec![],
    };

    let items: Vec<&Value> = match parsed.as_array() {
        Some(arr) => arr.iter().collect(),
        None if parsed.is_object() => vec![&parsed],
        None => vec![],
    };

    let mut candidates = Vec::new();
    for item in items {
        let Some(cmd) = item.get("cmd").and_then(Value::as_str) else {
            continue;
        };
        let Some(csrf) = extract_flag_value(cmd, "--csrf_token") else {
            continue;
        };
        let http_csrf = extract_flag_value(cmd, "--extension_server_csrf_token");
        let ext_port =
            extract_flag_value(cmd, "--extension_server_port").and_then(|s| s.parse::<u16>().ok());

        let mut ports = Vec::new();
        if let Some(arr) = item.get("ports").and_then(Value::as_array) {
            for p in arr {
                if let Some(n) = p.as_u64() {
                    if let Ok(port) = u16::try_from(n) {
                        if Some(port) != ext_port {
                            ports.push(port);
                        }
                    }
                }
            }
        } else if let Some(n) = item.get("ports").and_then(Value::as_u64) {
            if let Ok(port) = u16::try_from(n) {
                if Some(port) != ext_port {
                    ports.push(port);
                }
            }
        }

        candidates.push(LocalServerCandidate {
            csrf_token: csrf,
            http_csrf_token: http_csrf,
            https_ports: ports,
            extension_port: ext_port,
        });
    }

    candidates
}

#[cfg(not(windows))]
fn discover_antigravity_servers() -> Vec<LocalServerCandidate> {
    vec![]
}

fn find_agy_binary() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let local = PathBuf::from(&local_app);
            candidates.push(local.join("Antigravity").join("agy.exe"));
            candidates.push(local.join("Antigravity").join("bin").join("agy.exe"));
            candidates.push(local.join("antigravity-cli").join("agy.exe"));
            candidates.push(local.join("antigravity-cli").join("bin").join("agy.exe"));
            candidates.push(local.join("agy").join("bin").join("agy.exe"));
            candidates.push(
                local
                    .join("Programs")
                    .join("Antigravity")
                    .join("bin")
                    .join("agy.exe"),
            );
            candidates.push(
                local
                    .join("Programs")
                    .join("antigravity")
                    .join("resources")
                    .join("app")
                    .join("bin")
                    .join("agy.cmd"),
            );
        }
        if let Ok(app_data) = std::env::var("APPDATA") {
            candidates.push(PathBuf::from(&app_data).join("npm").join("agy.cmd"));
        }
        if let Some(home) = home_dir() {
            candidates.push(home.join(".local").join("bin").join("agy.exe"));
            candidates.push(
                home.join(".gemini")
                    .join("antigravity")
                    .join("bin")
                    .join("agy.exe"),
            );
            candidates.push(home.join(".antigravity").join("bin").join("agy.exe"));
        }
        if let Ok(path_env) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_env) {
                for exe in ["agy.exe", "agy.cmd", "agy.bat"] {
                    let p = dir.join(exe);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = home_dir() {
            candidates.push(home.join(".local/bin/agy"));
            candidates.push(home.join(".gemini/antigravity/bin/agy"));
        }
        candidates.push(PathBuf::from("/opt/homebrew/bin/agy"));
        candidates.push(PathBuf::from("/usr/local/bin/agy"));
        if let Ok(path_env) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_env) {
                let p = dir.join("agy");
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

fn is_untouched_rolling_reset(
    remaining: f64,
    description: Option<&str>,
    reset_iso: Option<&str>,
    window_minutes: Option<u64>,
) -> bool {
    if (remaining - 1.0).abs() > 0.0001 {
        return false;
    }
    if description.is_some_and(|d| !d.trim().is_empty()) {
        return false;
    }
    let (Some(reset_str), Some(win_min)) = (reset_iso, window_minutes) else {
        return false;
    };
    let Ok(reset_dt) = DateTime::parse_from_rfc3339(reset_str) else {
        return false;
    };
    let expected = Utc::now() + chrono::Duration::minutes(win_min as i64);
    (reset_dt.with_timezone(&Utc) - expected)
        .num_seconds()
        .abs()
        <= 90
}

fn classify_bucket_label(group_hint: &str, bucket_id: &str, win_hint: &str) -> (String, u64) {
    let g = group_hint.to_lowercase();
    let b = bucket_id.to_lowercase();
    let w = win_hint.to_lowercase();

    let is_weekly = w.contains("week") || b.contains("week") || g.contains("week");
    let window_minutes = if is_weekly { 10_080 } else { 300 };

    // Check Argon BEFORE generic Gemini so Gemini 4 Argon stays its own bucket.
    let family = if g.contains("argon") || b.contains("argon") {
        "Argon"
    } else if g.contains("claude")
        || g.contains("gpt")
        || b.contains("3p")
        || b.contains("claude")
        || b.contains("gpt")
    {
        "Claude·GPT"
    } else {
        "Gemini"
    };

    let period = if is_weekly { "주간" } else { "5시간" };
    (format!("{family} {period}"), window_minutes)
}

fn push_bucket(windows: &mut Vec<QuotaWindow>, group_hint: &str, b: &Value) {
    let raw_reset = b
        .get("resetTime")
        .or_else(|| b.get("reset_time"))
        .or_else(|| b.get("resetsAt"))
        .and_then(Value::as_str);

    // Protobuf omits remainingFraction when 0.0 (exhausted) while still providing resetTime.
    let remaining = match b
        .get("remainingFraction")
        .or_else(|| b.get("remaining_fraction"))
        .and_then(Value::as_f64)
    {
        Some(v) => v,
        None if raw_reset.is_some() => 0.0,
        None => return,
    };

    let bucket_id = b
        .get("bucketId")
        .or_else(|| b.get("bucket_id"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let win_type = b
        .get("window")
        .or_else(|| b.get("displayName"))
        .or_else(|| b.get("label"))
        .and_then(Value::as_str)
        .unwrap_or("");

    let (label, window_minutes) = classify_bucket_label(group_hint, bucket_id, win_type);
    let desc = b.get("description").and_then(Value::as_str);
    let resets_at = if is_untouched_rolling_reset(remaining, desc, raw_reset, Some(window_minutes))
    {
        None
    } else {
        raw_reset.map(ToString::to_string)
    };

    let used_percent = ((1.0 - remaining.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0);
    if !windows.iter().any(|w| w.label == label) {
        windows.push(QuotaWindow {
            label,
            used_percent,
            resets_at,
            window_minutes: Some(window_minutes),
        });
    }
}

pub fn parse_quota_summary_response(json: &Value) -> Vec<QuotaWindow> {
    let mut windows = Vec::new();

    // 1) Nested groups[].buckets[] format (Antigravity RetrieveUserQuotaSummary canonical shape)
    let groups = json
        .get("groups")
        .or_else(|| json.get("quotaSummary").and_then(|s| s.get("groups")))
        .and_then(Value::as_array);
    if let Some(groups) = groups {
        for g in groups {
            let group_name = g
                .get("displayName")
                .or_else(|| g.get("name"))
                .or_else(|| g.get("groupId"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if let Some(buckets) = g.get("buckets").and_then(Value::as_array) {
                for b in buckets {
                    push_bucket(&mut windows, group_name, b);
                }
            }
        }
    }

    // 2) Flat buckets[] format
    if windows.is_empty() {
        let buckets = json
            .get("buckets")
            .or_else(|| json.get("quotaBuckets"))
            .or_else(|| json.get("quotaSummary").and_then(|s| s.get("buckets")))
            .and_then(Value::as_array);
        if let Some(buckets) = buckets {
            for b in buckets {
                push_bucket(&mut windows, "", b);
            }
        }
    }

    windows
}

pub fn parse_user_status_response(json: &Value) -> (Option<String>, Vec<QuotaWindow>) {
    let user_status = json.get("userStatus").unwrap_or(json);
    let plan = user_status
        .get("planStatus")
        .and_then(|p| p.get("planInfo"))
        .or_else(|| user_status.get("planInfo"))
        .and_then(|info| info.get("planName"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let configs = user_status
        .get("cascadeModelConfigData")
        .and_then(|c| c.get("clientModelConfigs"))
        .and_then(Value::as_array);

    let Some(configs) = configs else {
        return (plan, vec![]);
    };

    let mut gemini_worst: Option<(f64, Option<String>)> = None;
    let mut argon_worst: Option<(f64, Option<String>)> = None;
    let mut third_party_worst: Option<(f64, Option<String>)> = None;

    for cfg in configs {
        let Some(qi) = cfg.get("quotaInfo").filter(|v| v.is_object()) else {
            continue;
        };
        let reset = qi
            .get("resetTime")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let remaining = match qi.get("remainingFraction").and_then(Value::as_f64) {
            Some(v) => v,
            None if reset.is_some() => 0.0,
            None => continue,
        };
        let used = ((1.0 - remaining.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0);

        let label_text = cfg
            .get("label")
            .or_else(|| cfg.get("modelOrAlias").and_then(|m| m.get("model")))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();

        let target = if label_text.contains("argon") {
            &mut argon_worst
        } else if label_text.contains("claude") || label_text.contains("gpt") {
            &mut third_party_worst
        } else if label_text.contains("gemini") {
            &mut gemini_worst
        } else {
            continue;
        };

        match target {
            Some((prev_used, _)) if used <= *prev_used => {}
            _ => *target = Some((used, reset)),
        }
    }

    let mut windows = Vec::new();
    if let Some((used, reset)) = gemini_worst {
        windows.push(QuotaWindow {
            label: "Gemini 모델".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: None,
        });
    }
    if let Some((used, reset)) = third_party_worst {
        windows.push(QuotaWindow {
            label: "Claude·GPT".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: None,
        });
    }
    if let Some((used, reset)) = argon_worst {
        windows.push(QuotaWindow {
            label: "Argon".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: None,
        });
    }

    (plan, windows)
}

/// Parses `agy usage --output-format json`, `agy -p /usage --output-format json`, or TSV text output.
pub fn parse_agy_cli_output(stdout: &str) -> Vec<QuotaWindow> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return vec![];
    }

    // 1) Try JSON parsing first
    if let Ok(json) = serde_json::from_str::<Value>(trimmed) {
        let from_summary = parse_quota_summary_response(&json);
        if !from_summary.is_empty() {
            return from_summary;
        }
        // Handle agy -p /usage --output-format json envelope where `response` carries TSV/text
        if let Some(resp_str) = json.get("response").and_then(Value::as_str) {
            let from_text = parse_agy_tsv_text(resp_str);
            if !from_text.is_empty() {
                return from_text;
            }
        }
        // Handle nested `quota` or `usage` objects
        if let Some(inner) = json.get("quota").or_else(|| json.get("data")) {
            let from_inner = parse_quota_summary_response(inner);
            if !from_inner.is_empty() {
                return from_inner;
            }
        }
    }

    // 2) Fallback to TSV / plain-text line parsing
    parse_agy_tsv_text(trimmed)
}

pub fn parse_agy_tsv_text(text: &str) -> Vec<QuotaWindow> {
    let mut windows: Vec<QuotaWindow> = Vec::new();
    let mut current_group = String::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        // Case A: Tab-separated 3~4 columns:
        // Group \t Limit Type \t 78% \t 2026-12-08T03:00:00Z
        let cols: Vec<&str> = line
            .split('\t')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect();
        if cols.len() >= 3 {
            if let Some(remaining_pct) = parse_percent_token(cols[2]) {
                let (label, win_min) = classify_bucket_label(cols[0], "", cols[1]);
                let resets_at = cols
                    .get(3)
                    .copied()
                    .filter(|s| DateTime::parse_from_rfc3339(s).is_ok())
                    .map(ToString::to_string);
                let used_percent = (100.0 - remaining_pct).clamp(0.0, 100.0);
                if !windows.iter().any(|w| w.label == label) {
                    windows.push(QuotaWindow {
                        label,
                        used_percent,
                        resets_at,
                        window_minutes: Some(win_min),
                    });
                }
                continue;
            }
        }

        // Case B: Section header + indented limit lines
        let lower = line.to_lowercase();
        if !line.contains('%')
            && (lower.contains("gemini") || lower.contains("claude") || lower.contains("argon"))
        {
            current_group = line.to_string();
            continue;
        }

        if let Some(remaining_pct) = line.split_whitespace().find_map(parse_percent_token) {
            if lower.contains("five")
                || lower.contains("5-hour")
                || lower.contains("5h")
                || lower.contains("week")
            {
                let (label, win_min) = classify_bucket_label(&current_group, line, line);
                let resets_at = line
                    .split_whitespace()
                    .find(|tok| {
                        DateTime::parse_from_rfc3339(tok.trim_matches(|c| c == '(' || c == ')'))
                            .is_ok()
                    })
                    .map(|tok| tok.trim_matches(|c| c == '(' || c == ')').to_string());
                let used_percent = (100.0 - remaining_pct).clamp(0.0, 100.0);
                if !windows.iter().any(|w| w.label == label) {
                    windows.push(QuotaWindow {
                        label,
                        used_percent,
                        resets_at,
                        window_minutes: Some(win_min),
                    });
                }
            }
        }
    }

    windows
}

fn parse_percent_token(tok: &str) -> Option<f64> {
    let cleaned = tok
        .trim()
        .trim_end_matches([',', ';', ')'])
        .trim_start_matches('(');
    let num_str = cleaned.strip_suffix('%')?;
    let val = num_str.trim().parse::<f64>().ok()?;
    if (0.0..=100.0).contains(&val) {
        Some(val)
    } else {
        None
    }
}

fn run_agy_command(cancel: &Cancel, bin: &PathBuf, args: &[&str]) -> Option<String> {
    #[cfg(windows)]
    let output = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let is_cmd = bin
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        if is_cmd {
            let mut full_args = vec!["/C", bin.to_str()?];
            full_args.extend_from_slice(args);
            std::process::Command::new("cmd")
                .args(full_args)
                .current_dir(std::env::temp_dir())
                .creation_flags(CREATE_NO_WINDOW)
                .limited(Duration::from_secs(12), cancel)
                .ok()?
        } else {
            std::process::Command::new(bin)
                .args(args)
                .current_dir(std::env::temp_dir())
                .creation_flags(CREATE_NO_WINDOW)
                .limited(Duration::from_secs(12), cancel)
                .ok()?
        }
    };

    #[cfg(not(windows))]
    let output = std::process::Command::new(bin)
        .args(args)
        .current_dir(std::env::temp_dir())
        .limited(Duration::from_secs(12), cancel)
        .ok()?;

    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if stdout.trim().is_empty() {
        None
    } else {
        Some(stdout)
    }
}

/// On-demand Antigravity CLI quota query (never called in automated polling loops).
pub async fn fetch_via_agy_cli(
    cache: &ProviderCache,
    cancel: Cancel,
) -> Result<ProviderUsage, String> {
    let Some(bin) = find_agy_binary() else {
        return Err(
            "Antigravity CLI(agy)를 찾지 못했습니다. `agy` 설치 및 로그인 후 다시 시도하세요."
                .to_string(),
        );
    };

    let flag = cancel.clone();
    let windows = tokio::task::spawn_blocking(move || {
        // 1) Try native `agy usage --output-format json` (agy >= 1.5.22)
        if let Some(out) = run_agy_command(&cancel, &bin, &["usage", "--output-format", "json"]) {
            let parsed = parse_agy_cli_output(&out);
            if !parsed.is_empty() {
                return parsed;
            }
        }
        // 2) Fallback: `agy -p /usage --output-format json`
        if let Some(out) = run_agy_command(
            &cancel,
            &bin,
            &[
                "--output-format",
                "json",
                "--print-timeout",
                "30s",
                "-p",
                "/usage",
            ],
        ) {
            let parsed = parse_agy_cli_output(&out);
            if !parsed.is_empty() {
                return parsed;
            }
        }
        // 3) Fallback: plain TSV `agy -p /usage`
        if let Some(out) =
            run_agy_command(&cancel, &bin, &["--print-timeout", "30s", "-p", "/usage"])
        {
            return parse_agy_cli_output(&out);
        }
        vec![]
    })
    .await
    .map_err(|e| format!("agy 실행 오류: {e}"))?;

    if flag.load(Ordering::SeqCst) {
        return Err("조회를 취소했습니다.".into());
    }
    if windows.is_empty() {
        return Err(
            "agy CLI에서 한도 정보를 가져오지 못했습니다. 터미널에서 `agy` 로그인 상태를 확인하세요."
                .to_string(),
        );
    }

    let usage = ProviderUsage {
        id: "antigravity".to_string(),
        name: "Antigravity".to_string(),
        status: "ok".to_string(),
        source: "agy CLI".to_string(),
        plan: None,
        windows,
        today_tokens: 0,
        today_cost_usd: None,
        today_requests: 0,
        week_tokens: 0,
        week_cost_usd: None,
        month_tokens: 0,
        month_cost_usd: None,
        detail: Some("공식 agy CLI 조회 결과 (자동 반복 폴링 미사용)".to_string()),
        fetched_at: now_iso(),
    };
    cache.put(CACHE_KEY, usage.clone(), None);
    Ok(usage)
}

fn has_local_antigravity_install() -> bool {
    if let Some(home) = home_dir() {
        if home.join(".gemini").join("antigravity").exists()
            || home.join(".gemini").join("antigravity-cli").exists()
            || home.join(".antigravity").exists()
        {
            return true;
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        if PathBuf::from(&appdata).join("Antigravity").exists() {
            return true;
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let local = PathBuf::from(&local_app);
        if local.join("Antigravity").exists() || local.join("Programs").join("Antigravity").exists()
        {
            return true;
        }
    }
    false
}

async fn post_rpc(
    client: &reqwest::Client,
    scheme: &str,
    port: u16,
    method: &str,
    csrf_token: &str,
) -> Option<Value> {
    let url = format!(
        "{scheme}://127.0.0.1:{port}/exa.language_server_pb.LanguageServerService/{method}"
    );
    let resp = client
        .post(&url)
        .header("X-Codeium-Csrf-Token", csrf_token)
        .header("Connect-Protocol-Version", "1")
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

async fn probe_candidate(
    client: &reqwest::Client,
    cand: &LocalServerCandidate,
) -> Option<(Option<String>, Vec<QuotaWindow>)> {
    for &port in &cand.https_ports {
        let summary_windows = post_rpc(
            client,
            "https",
            port,
            "RetrieveUserQuotaSummary",
            &cand.csrf_token,
        )
        .await
        .map(|j| parse_quota_summary_response(&j))
        .unwrap_or_default();

        let status_res = post_rpc(client, "https", port, "GetUserStatus", &cand.csrf_token)
            .await
            .map(|j| parse_user_status_response(&j));

        if !summary_windows.is_empty() {
            let plan = status_res.and_then(|(p, _)| p);
            return Some((plan, summary_windows));
        }
        if let Some((plan, status_windows)) = status_res {
            if !status_windows.is_empty() {
                return Some((plan, status_windows));
            }
        }
    }

    if let Some(ext_port) = cand.extension_port {
        let token = cand
            .http_csrf_token
            .as_deref()
            .unwrap_or(cand.csrf_token.as_str());
        if let Some(j) = post_rpc(client, "http", ext_port, "RetrieveUserQuotaSummary", token).await
        {
            let w = parse_quota_summary_response(&j);
            if !w.is_empty() {
                return Some((None, w));
            }
        }
        if let Some(j) = post_rpc(client, "http", ext_port, "GetUserStatus", token).await {
            let (plan, w) = parse_user_status_response(&j);
            if !w.is_empty() {
                return Some((plan, w));
            }
        }
    }

    None
}

pub async fn fetch_antigravity_usage(
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
    auto_reconnect: bool,
) -> ProviderUsage {
    // 1) Always try passive local Antigravity language server first (zero external calls).
    let candidates = tokio::task::spawn_blocking(discover_antigravity_servers)
        .await
        .unwrap_or_default();

    if !candidates.is_empty() {
        let loopback_client = build_loopback_client();
        for cand in &candidates {
            if let Some((plan, windows)) = probe_candidate(&loopback_client, cand).await {
                let usage = ProviderUsage {
                    id: "antigravity".to_string(),
                    name: "Antigravity".to_string(),
                    status: "ok".to_string(),
                    source: "로컬 서버".to_string(),
                    plan,
                    windows,
                    today_tokens: 0,
                    today_cost_usd: None,
                    today_requests: 0,
                    week_tokens: 0,
                    week_cost_usd: None,
                    month_tokens: 0,
                    month_cost_usd: None,
                    detail: Some("Antigravity 로컬 언어 서버에서 실시간 조회 중".to_string()),
                    fetched_at: now_iso(),
                };
                cache.put(CACHE_KEY, usage.clone(), None);
                return usage;
            }
        }
    }

    // 2) Keep previously fetched `agy CLI` snapshot during automatic background polls.
    if !force {
        if let Some(cached) = cache.get_fresh(CACHE_KEY, Duration::from_secs(300), false) {
            if cached.source == "agy CLI" {
                return cached;
            }
        }
    }

    // Refresh the read-only usage command after a cached CLI snapshot ages out.
    if !force
        && cache
            .get_fresh(CACHE_KEY, Duration::from_secs(86_400), false)
            .is_some_and(|p| p.source == "agy CLI")
        && super::renew_due("agy")
    {
        if let Some(bin) = find_agy_binary() {
            if let Ok(Some(windows)) = tokio::task::spawn_blocking(move || {
                run_agy_command(
                    &Cancel::default(),
                    &bin,
                    &["usage", "--output-format", "json"],
                )
                .map(|s| parse_agy_cli_output(&s))
            })
            .await
            {
                if !windows.is_empty() {
                    if let Some(mut snapshot) =
                        cache.get_fresh(CACHE_KEY, Duration::from_secs(86_400), false)
                    {
                        snapshot.windows = windows;
                        snapshot.fetched_at = now_iso();
                        cache.put(CACHE_KEY, snapshot.clone(), None);
                        return snapshot;
                    }
                }
            }
        }
    }
    if !force {
        if let Some(last) = cache
            .get_fresh(CACHE_KEY, Duration::from_secs(86_400), false)
            .filter(|p| p.source == "agy CLI")
        {
            return last;
        }
    }
    // 3) Keep the full CLI fallback for startup and an explicit refresh.
    let has_agy = find_agy_binary().is_some();
    let startup = !AGY_STARTUP_DONE.swap(true, Ordering::SeqCst);
    let should_try_agy =
        has_agy && (force || startup || (auto_reconnect && super::renew_due("agy-retry")));
    if should_try_agy {
        if let Ok(cli_usage) = fetch_via_agy_cli(cache, Cancel::default()).await {
            return cli_usage;
        }
    }

    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let installed = has_local_antigravity_install();
    let waiting = ProviderUsage {
        id: "antigravity".to_string(),
        name: "Antigravity".to_string(),
        status: "not_configured".to_string(),
        source: if has_agy {
            "수동 조회"
        } else if installed {
            "CLI 필요"
        } else {
            "대기 중"
        }
        .to_string(),
        plan: None,
        windows: vec![],
        today_tokens: 0,
        today_cost_usd: None,
        today_requests: 0,
        week_tokens: 0,
        week_cost_usd: None,
        month_tokens: 0,
        month_cost_usd: None,
        detail: Some(if has_agy {
            "위 [조회] 버튼을 눌러 Antigravity 한도를 불러오세요.".to_string()
        } else if installed {
            "Antigravity 설치됨(v2.34+ 로컬 API 비공개) — 공식 agy CLI 설치·로그인 시 한도가 자동 표시됩니다.".to_string()
        } else {
            "Antigravity 데스크톱 실행 또는 공식 agy CLI 설치 시 Gemini·Claude·Argon 한도가 표시됩니다.".to_string()
        }),
        fetched_at: now_iso(),
    };
    cache.put(CACHE_KEY, waiting.clone(), None);
    waiting
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_nested_groups_and_omitted_zero_exhausted_bucket() {
        let sample = json!({
            "groups": [
                {
                    "displayName": "Gemini Models",
                    "buckets": [
                        {
                            "bucketId": "gemini-5h",
                            "window": "5h",
                            "remainingFraction": 0.72,
                            "resetTime": "2026-12-04T08:00:00Z",
                            "description": "used"
                        }
                    ]
                },
                {
                    "displayName": "Claude and GPT models",
                    "buckets": [
                        {
                            "bucketId": "3p-weekly",
                            "window": "weekly",
                            "resetTime": "2026-12-10T00:00:00Z"
                        }
                    ]
                },
                {
                    "displayName": "Gemini 4 Argon",
                    "buckets": [
                        {
                            "bucketId": "gemini-argon-weekly",
                            "window": "weekly",
                            "remainingFraction": 0.80,
                            "resetTime": "2026-12-10T00:00:00Z",
                            "description": "used"
                        }
                    ]
                }
            ]
        });
        let windows = parse_quota_summary_response(&sample);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].label, "Gemini 5시간");
        assert!((windows[0].used_percent - 28.0).abs() < 0.01);
        assert_eq!(windows[1].label, "Claude·GPT 주간");
        assert!((windows[1].used_percent - 100.0).abs() < 0.01);
        assert_eq!(windows[2].label, "Argon 주간");
        assert!((windows[2].used_percent - 20.0).abs() < 0.01);
    }

    #[test]
    fn parses_agy_tsv_and_json_envelope() {
        let tsv = "\
Gemini Models\tFive Hour Limit Remaining\t78%\t2026-12-04T10:00:00Z
Gemini Models\tWeekly Limit Remaining\t38%\t2026-12-10T00:00:00Z
Claude and GPT models\tWeekly Limit Remaining\t55%\t2026-12-10T00:00:00Z
Gemini 4 Argon\tWeekly Limit Remaining\t90%\t2026-12-10T00:00:00Z";

        let envelope = json!({
            "status": "SUCCESS",
            "num_turns": 0,
            "response": tsv
        });

        let windows = parse_agy_cli_output(&envelope.to_string());
        assert_eq!(windows.len(), 4);
        assert_eq!(windows[0].label, "Gemini 5시간");
        assert!((windows[0].used_percent - 22.0).abs() < 0.01);
        assert_eq!(windows[1].label, "Gemini 주간");
        assert!((windows[1].used_percent - 62.0).abs() < 0.01);
        assert_eq!(windows[2].label, "Claude·GPT 주간");
        assert!((windows[2].used_percent - 45.0).abs() < 0.01);
        assert_eq!(windows[3].label, "Argon 주간");
        assert!((windows[3].used_percent - 10.0).abs() < 0.01);
    }

    #[test]
    fn extracts_csrf_and_port_flags() {
        let cmd = r#""C:\Program Files\Antigravity\language_server_windows_x64.exe" --csrf_token abc-123 --extension_server_port=51234"#;
        assert_eq!(
            extract_flag_value(cmd, "--csrf_token").as_deref(),
            Some("abc-123")
        );
        assert_eq!(
            extract_flag_value(cmd, "--extension_server_port").as_deref(),
            Some("51234")
        );
    }
}
