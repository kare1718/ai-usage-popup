use super::cli::{Cancel, LimitedCommand};
use super::log_index::Index;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{
    estimate_token_cost_usd, home_dir, is_epoch_expired, now_iso, start_of_today_utc, ProviderCache,
};

const CLAUDE_USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const CLAUDE_BETA_HEADER: &str = "oauth-2025-04-20";
const CACHE_KEY: &str = "claude";

#[derive(Debug, Default)]
pub struct LocalLogStats {
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_requests: u64,
    pub week_tokens: u64,
    pub week_cost_usd: f64,
    pub month_tokens: u64,
    pub month_cost_usd: f64,
    pub has_any_logs: bool,
}

#[derive(Debug, Clone)]
struct ClaudeCredentials {
    access_token: String,
    expires_at: Option<i64>,
    plan: Option<String>,
    source_label: &'static str,
}

#[derive(Debug, Clone)]
struct DedupRecord {
    ts: DateTime<Utc>,
    model: String,
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
}

fn claude_config_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("CLAUDE_CONFIG_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    Some(home_dir()?.join(".claude"))
}

fn parse_credentials_json(raw: &str, source_label: &'static str) -> Option<ClaudeCredentials> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}');
    let json: Value = serde_json::from_str(trimmed).ok()?;

    let oauth = json.get("claudeAiOauth").unwrap_or(&json);
    let access_token = oauth
        .get("accessToken")
        .or_else(|| oauth.get("access_token"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();

    if access_token.is_empty() {
        return None;
    }

    let expires_at = oauth
        .get("expiresAt")
        .or_else(|| oauth.get("expires_at"))
        .and_then(Value::as_i64);

    let plan = oauth
        .get("subscriptionType")
        .or_else(|| oauth.get("rateLimitTier"))
        .and_then(Value::as_str)
        .map(format_plan_label);

    Some(ClaudeCredentials {
        access_token,
        expires_at,
        plan,
        source_label,
    })
}

fn decode_credential_blob(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        let trimmed = s.trim().trim_end_matches('\0');
        if trimmed.starts_with('{') && !trimmed.contains('\0') {
            return Some(trimmed.to_string());
        }
    }
    if bytes.len() >= 2 && bytes.len() % 2 == 0 {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        if let Ok(s) = String::from_utf16(&u16s) {
            let trimmed = s.trim().trim_end_matches('\0');
            if trimmed.starts_with('{') {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Read Claude Code credentials from OS secure store (Windows Credential Manager / macOS Keychain).
/// Strictly read-only — never writes or refreshes tokens.
fn read_os_store_credentials() -> Option<ClaudeCredentials> {
    let target_candidates = ["Claude Code-credentials", "claude-code-credentials"];
    let user_env = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();

    for target in target_candidates {
        if let Ok(entry) = keyring::Entry::new_with_target(target, target, &user_env) {
            if let Ok(secret) = entry.get_secret() {
                if let Some(decoded) = decode_credential_blob(&secret) {
                    if let Some(creds) = parse_credentials_json(&decoded, "자격 증명 관리자")
                    {
                        return Some(creds);
                    }
                }
            }
            if let Ok(pwd) = entry.get_password() {
                if let Some(creds) = parse_credentials_json(&pwd, "자격 증명 관리자") {
                    return Some(creds);
                }
            }
        }
        if !user_env.is_empty() {
            if let Ok(entry) = keyring::Entry::new(target, &user_env) {
                if let Ok(pwd) = entry.get_password() {
                    if let Some(creds) = parse_credentials_json(&pwd, "OS 키체인") {
                        return Some(creds);
                    }
                }
            }
        }
    }
    None
}

fn normalize_epoch_secs(raw_ts: i64) -> i64 {
    if raw_ts > 10_000_000_000 {
        raw_ts / 1000
    } else {
        raw_ts
    }
}

/// Read both `.claude/.credentials.json` and OS Credential Manager, picking whichever is fresher.
fn read_freshest_credentials(claude_dir: &Path) -> Option<ClaudeCredentials> {
    let file_creds = fs::read_to_string(claude_dir.join(".credentials.json"))
        .ok()
        .and_then(|raw| parse_credentials_json(&raw, ".credentials.json"));

    let os_creds = read_os_store_credentials();

    match (file_creds, os_creds) {
        (Some(f), Some(o)) => {
            let f_exp = f.expires_at.map(normalize_epoch_secs).unwrap_or(0);
            let o_exp = o.expires_at.map(normalize_epoch_secs).unwrap_or(0);
            if o_exp >= f_exp {
                Some(o)
            } else {
                Some(f)
            }
        }
        (Some(f), None) => Some(f),
        (None, Some(o)) => Some(o),
        (None, None) => None,
    }
}

fn format_plan_label(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("max_20x") || lower.contains("max20") {
        "Max 20x".to_string()
    } else if lower.contains("max_5x") || lower.contains("max5") {
        "Max 5x".to_string()
    } else if lower.contains("max") {
        "Max".to_string()
    } else if lower.contains("pro") {
        "Pro".to_string()
    } else if lower.contains("team") {
        "Team".to_string()
    } else if lower.contains("enterprise") {
        "Enterprise".to_string()
    } else {
        raw.to_string()
    }
}

pub fn scan_claude_logs(claude_dir: &Path) -> LocalLogStats {
    let mut stats = LocalLogStats::default();
    let mut candidate_dirs = vec![claude_dir.join("projects")];
    if let Some(home) = home_dir() {
        let xdg_projects = home.join(".config").join("claude").join("projects");
        if xdg_projects.exists() && !candidate_dirs.contains(&xdg_projects) {
            candidate_dirs.push(xdg_projects);
        }
    }

    let today_utc = start_of_today_utc();
    let week_cutoff = Utc::now() - chrono::Duration::days(7);
    let month_cutoff = Utc::now() - chrono::Duration::days(30);
    type Records = HashMap<String, DedupRecord>;
    static INDEX: LazyLock<Mutex<Index<Records>>> = LazyLock::new(Default::default);
    let mut index = INDEX.lock().unwrap_or_else(|e| e.into_inner());
    let mut records: HashMap<&str, DedupRecord> = HashMap::new();
    for per_file in index.scan(&candidate_dirs, |records, line| {
        if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            return;
        };

        if v.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }

        let ts = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc));
        let Some(ts) = ts else { return };
        if ts < month_cutoff {
            return;
        }

        let Some(msg) = v.get("message").filter(|m| m.is_object()) else {
            return;
        };
        let Some(usage) = msg.get("usage").filter(|u| u.is_object()) else {
            return;
        };

        let dedup_key = match (
            msg.get("id").and_then(Value::as_str),
            v.get("requestId").and_then(Value::as_str),
        ) {
            (Some(mid), Some(rid)) => format!("{mid}:{rid}"),
            (Some(mid), None) => mid.to_string(),
            (None, Some(rid)) => rid.to_string(),
            (None, None) => match v.get("uuid").and_then(Value::as_str) {
                Some(u) => u.to_string(),
                None => return,
            },
        };

        let input = usage
            .get("input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output = usage
            .get("output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_read = usage
            .get("cache_read_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_write = usage
            .get("cache_creation_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);

        if input + output + cache_read + cache_write == 0 {
            return;
        }

        let model = msg
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("claude-sonnet-5")
            .to_string();

        records
            .entry(dedup_key)
            .and_modify(|existing| {
                existing.output = existing.output.max(output);
                existing.input = existing.input.max(input);
                existing.cache_read = existing.cache_read.max(cache_read);
                existing.cache_write = existing.cache_write.max(cache_write);
            })
            .or_insert(DedupRecord {
                ts,
                model,
                input,
                output,
                cache_read,
                cache_write,
            });
    }) {
        for (id, rec) in per_file {
            if rec.ts < month_cutoff {
                continue;
            }
            records
                .entry(id)
                .and_modify(|r| {
                    r.input = r.input.max(rec.input);
                    r.output = r.output.max(rec.output);
                    r.cache_read = r.cache_read.max(rec.cache_read);
                    r.cache_write = r.cache_write.max(rec.cache_write);
                })
                .or_insert_with(|| rec.clone());
        }
    }

    for rec in records.values() {
        let total = rec.input + rec.output + rec.cache_read + rec.cache_write;
        let cost = estimate_token_cost_usd(
            &rec.model,
            rec.input,
            rec.cache_read,
            rec.cache_write,
            rec.output,
        );
        stats.has_any_logs = true;
        stats.month_tokens += total;
        stats.month_cost_usd += cost;
        if rec.ts >= week_cutoff {
            stats.week_tokens += total;
            stats.week_cost_usd += cost;
        }
        if rec.ts >= today_utc {
            stats.today_tokens += total;
            stats.today_cost_usd += cost;
            stats.today_requests += 1;
        }
    }

    stats
}

fn push_window_if_present(
    windows: &mut Vec<QuotaWindow>,
    obj: Option<&Value>,
    label: &str,
    window_minutes: Option<u64>,
    require_nonzero: bool,
) {
    let Some(w) = obj.filter(|v| v.is_object()) else {
        return;
    };
    let Some(util) = w
        .get("utilization")
        .or_else(|| w.get("used_percentage"))
        .or_else(|| w.get("used_percent"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str()?.trim_end_matches('%').parse().ok())
        })
        .filter(|n| n.is_finite())
    else {
        return;
    };
    if require_nonzero && util <= 0.0 {
        return;
    }
    if windows.iter().any(|existing| existing.label == label) {
        return;
    }
    windows.push(QuotaWindow {
        label: label.to_string(),
        used_percent: util.clamp(0.0, 100.0),
        resets_at: w
            .get("resets_at")
            .or_else(|| w.get("reset_at"))
            .and_then(|v| {
                if let Some(ts) = v.as_i64() {
                    DateTime::from_timestamp(normalize_epoch_secs(ts), 0).map(|t| t.to_rfc3339())
                } else {
                    v.as_str().map(str::to_owned)
                }
            }),
        window_minutes,
    });
}

pub fn parse_oauth_usage_response(json: &Value) -> Vec<QuotaWindow> {
    let mut windows = Vec::new();

    // 1) 5-hour session window
    push_window_if_present(
        &mut windows,
        json.get("five_hour"),
        "5시간",
        Some(300),
        false,
    );

    // 2) Weekly overall window (supports seven_day / seven_day_all_models / weekly)
    let weekly_obj = json
        .get("seven_day")
        .filter(|v| v.is_object())
        .or_else(|| json.get("seven_day_all_models").filter(|v| v.is_object()))
        .or_else(|| json.get("weekly").filter(|v| v.is_object()));
    push_window_if_present(&mut windows, weekly_obj, "주간", Some(10_080), false);
    let has_overall_weekly = windows.iter().any(|w| w.label == "주간");

    // 3) Model-scoped weekly windows (always show if > 0%, or if overall weekly wasn't returned)
    push_window_if_present(
        &mut windows,
        json.get("seven_day_opus"),
        "Opus 주간",
        Some(10_080),
        has_overall_weekly,
    );
    push_window_if_present(
        &mut windows,
        json.get("seven_day_sonnet"),
        "Sonnet 주간",
        Some(10_080),
        has_overall_weekly,
    );
    push_window_if_present(
        &mut windows,
        json.get("seven_day_fable"),
        "Fable 주간",
        Some(10_080),
        true,
    );

    // 4) Newer array-style `limits[]` buckets if Anthropic includes them
    if let Some(limits) = json.get("limits").and_then(Value::as_array) {
        for item in limits {
            let name = item
                .get("name")
                .or_else(|| item.get("id"))
                .or_else(|| item.get("model"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let lower = name.to_lowercase();
            let label = if lower.contains("opus") {
                "Opus 주간"
            } else if lower.contains("sonnet") {
                "Sonnet 주간"
            } else if lower.contains("five") || lower.contains("5h") {
                "5시간"
            } else if lower.contains("seven") || lower.contains("week") {
                "주간"
            } else {
                continue;
            };
            push_window_if_present(
                &mut windows,
                Some(item),
                label,
                Some(if label == "5시간" { 300 } else { 10_080 }),
                false,
            );
        }
    }

    // 5) Extra usage (overage credits) if enabled and used
    if let Some(extra) = json.get("extra_usage").filter(|v| v.is_object()) {
        if extra.get("is_enabled").and_then(Value::as_bool) == Some(true) {
            if let Some(util) = extra.get("utilization").and_then(Value::as_f64) {
                if util > 0.0 {
                    windows.push(QuotaWindow {
                        label: "추가 사용".to_string(),
                        used_percent: util.clamp(0.0, 100.0),
                        resets_at: None,
                        window_minutes: Some(43_200),
                    });
                }
            }
        }
    }

    windows
}

pub(crate) fn find_claude_cli_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(home) = home_dir() {
            for rel in [
                ".local/bin/claude.exe",
                ".claude/local/claude.exe",
                ".claude/bin/claude.exe",
            ] {
                let p = home.join(rel);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            let npm_cmd = PathBuf::from(appdata).join("npm").join("claude.cmd");
            if npm_cmd.is_file() {
                return Some(npm_cmd);
            }
        }
    }
    None
}

// No chat messages, model prompt, tools or project configuration. LimitedCommand closes stdin.
fn refresh_cli() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(root).join("Claude-Data/claude_pzs8sxrjxfjjc/claude-code");
        let mut candidates: Vec<_> = walkdir::WalkDir::new(dir)
            .min_depth(3)
            .max_depth(3)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file() && e.file_name() == "claude.exe")
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.into_path())))
            .collect();
        candidates.sort();
        if let Some((_, bin)) = candidates.pop() {
            return Some(bin);
        }
    }
    find_claude_cli_path().filter(|p| p.extension().is_some_and(|e| e == "exe"))
}

pub async fn delegate_claude_cli_refresh(
    cache: &ProviderCache,
    cancel: Cancel,
) -> Result<(), String> {
    let bin = refresh_cli()
        .ok_or("Claude Code 실행 파일을 찾지 못했습니다. 로그인 메뉴를 이용하세요.")?;
    let success = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(bin);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args([
            "--print",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--tools",
            "",
        ])
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
        .current_dir(std::env::temp_dir())
        .limited(Duration::from_secs(20), &cancel)
        .is_ok_and(|out| out.status.success())
    })
    .await
    .unwrap_or(false);
    if !success {
        return Err("Claude Code 로그인 갱신에 실패했습니다. 다시 로그인하세요.".into());
    }
    cache.invalidate(CACHE_KEY);
    Ok(())
}

pub async fn fetch_claude_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
    auto_reconnect: bool,
    progress: Option<&tauri::ipc::Channel<ProviderUsage>>,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(claude_dir) = claude_config_dir() else {
        return not_configured_usage("홈 디렉터리를 찾을 수 없습니다.");
    };

    let dir_clone = claude_dir.clone();
    let logs = tokio::task::spawn_blocking(move || scan_claude_logs(&dir_clone));
    let mut usage = fetch_remote(
        claude_dir,
        LocalLogStats::default(),
        client,
        cache,
        auto_reconnect,
    )
    .await;
    if let Some(ch) = progress.filter(|_| usage.status == "ok" && !usage.windows.is_empty()) {
        let _ = ch.send(usage.clone());
    }
    let totals = logs.await.unwrap_or_default();
    if totals.has_any_logs {
        usage.today_tokens = totals.today_tokens;
        usage.today_cost_usd = Some(totals.today_cost_usd);
        usage.today_requests = totals.today_requests;
        usage.week_tokens = totals.week_tokens;
        usage.week_cost_usd = Some(totals.week_cost_usd);
        usage.month_tokens = totals.month_tokens;
        usage.month_cost_usd = Some(totals.month_cost_usd);
        if usage.status == "not_configured" {
            usage.status = "local_only".into();
            usage.source = "로컬 로그".into();
        }
    }

    if let Ok(mut entries) = cache.entries.lock() {
        if let Some(entry) = entries.get_mut(CACHE_KEY) {
            if entry.provider.fetched_at == usage.fetched_at {
                entry.provider = usage.clone();
            }
        }
    }
    usage
}

async fn fetch_remote(
    claude_dir: PathBuf,
    local: LocalLogStats,
    client: &reqwest::Client,
    cache: &ProviderCache,
    auto_reconnect: bool,
) -> ProviderUsage {
    let dir_for_creds = claude_dir.clone();
    let creds = tokio::task::spawn_blocking(move || read_freshest_credentials(&dir_for_creds))
        .await
        .ok()
        .flatten();

    let creds = if creds
        .as_ref()
        .and_then(|c| c.expires_at)
        .is_some_and(is_epoch_expired)
        && auto_reconnect
        && super::renew_due(CACHE_KEY)
        && delegate_claude_cli_refresh(cache, Cancel::default())
            .await
            .is_ok()
    {
        read_freshest_credentials(&claude_dir).or(creds)
    } else {
        creds
    };
    let Some(creds) = creds else {
        let usage = if local.has_any_logs {
            ProviderUsage {
                id: "claude".to_string(),
                name: "Claude Code".to_string(),
                status: "local_only".to_string(),
                source: "로컬 로그".to_string(),
                plan: None,
                windows: vec![],
                today_tokens: local.today_tokens,
                today_cost_usd: Some(local.today_cost_usd),
                today_requests: local.today_requests,
                week_tokens: local.week_tokens,
                week_cost_usd: Some(local.week_cost_usd),
                month_tokens: local.month_tokens,
                month_cost_usd: Some(local.month_cost_usd),
                detail: Some(
                    "로그인 토큰 없음 — 로컬 세션 토큰만 집계 중(캐시 읽기 포함)".to_string(),
                ),
                fetched_at: now_iso(),
            }
        } else {
            not_configured_usage(
                "Claude Code 로그인 정보(.claude/.credentials.json)를 찾지 못했습니다.",
            )
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    };

    if let Some(exp) = creds.expires_at {
        if is_epoch_expired(exp) {
            let usage = ProviderUsage {
                id: "claude".to_string(),
                name: "Claude Code".to_string(),
                status: "expired".to_string(),
                source: "로컬 로그 폴백".to_string(),
                plan: creds.plan,
                windows: vec![],
                today_tokens: local.today_tokens,
                today_cost_usd: Some(local.today_cost_usd),
                today_requests: local.today_requests,
                week_tokens: local.week_tokens,
                week_cost_usd: Some(local.week_cost_usd),
                month_tokens: local.month_tokens,
                month_cost_usd: Some(local.month_cost_usd),
                detail: Some(format!(
                    "OAuth 토큰 만료({}) — 먼저 Claude Code 로그인 상태를 확인하세요.",
                    creds.source_label
                )),
                fetched_at: now_iso(),
            };
            cache.put(CACHE_KEY, usage.clone(), None);
            return usage;
        }
    }

    let resp = client
        .get(CLAUDE_USAGE_URL)
        .header("Authorization", format!("Bearer {}", creds.access_token))
        .header("anthropic-beta", CLAUDE_BETA_HEADER)
        .header("User-Agent", "claude-code/2.1.0")
        .header("Accept", "application/json")
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(json) => {
                let windows = parse_oauth_usage_response(&json);
                if windows.is_empty() {
                    let usage=error_with_local(creds.plan,local,"local_only","Claude가 한도 수치를 제공하지 않았습니다. 공식 사용량 화면에서 확인하세요.".into());
                    cache.put(CACHE_KEY, usage.clone(), None);
                    return usage;
                }
                let usage = ProviderUsage {
                    id: "claude".to_string(),
                    name: "Claude Code".to_string(),
                    status: "ok".to_string(),
                    source: "OAuth API".to_string(),
                    plan: creds.plan,
                    windows,
                    today_tokens: local.today_tokens,
                    today_cost_usd: Some(local.today_cost_usd),
                    today_requests: local.today_requests,
                    week_tokens: local.week_tokens,
                    week_cost_usd: Some(local.week_cost_usd),
                    month_tokens: local.month_tokens,
                    month_cost_usd: Some(local.month_cost_usd),
                    detail: Some(format!(
                        "인증 소스: {} · 토큰 집계는 프롬프트 캐시 읽기 포함",
                        creds.source_label
                    )),
                    fetched_at: now_iso(),
                };
                cache.put(CACHE_KEY, usage.clone(), None);
                usage
            }
            Err(e) => {
                let usage =
                    error_with_local(creds.plan, local, "error", format!("응답 파싱 실패: {e}"));
                cache.put(CACHE_KEY, usage.clone(), None);
                usage
            }
        },
        Ok(r) if r.status().as_u16() == 429 => {
            let usage = error_with_local(
                creds.plan,
                local,
                "rate_limited",
                "Anthropic 사용량 API 일시 제한(429) — 10분 후 자동 재시도합니다.".to_string(),
            );
            cache.put(CACHE_KEY, usage.clone(), Some(600));
            usage
        }
        Ok(r) if r.status().as_u16() == 401 => {
            let usage = error_with_local(
                creds.plan,
                local,
                "expired",
                "Claude 인증이 만료됐습니다. 로그인 갱신 후에도 한도가 보이지 않으면 다시 로그인하세요.".to_string(),
            );
            cache.put(CACHE_KEY, usage.clone(), None);
            usage
        }
        Ok(r) => {
            let status_code = r.status().as_u16();
            let usage = error_with_local(
                creds.plan,
                local,
                "error",
                format!("HTTP {status_code} 응답 — 로컬 로그만 표시 중"),
            );
            cache.put(CACHE_KEY, usage.clone(), None);
            usage
        }
        Err(e) => {
            let usage = error_with_local(
                creds.plan,
                local,
                "error",
                format!("네트워크 오류({e}) — 로컬 로그 표시 중"),
            );
            cache.put(CACHE_KEY, usage.clone(), None);
            usage
        }
    }
}

fn error_with_local(
    plan: Option<String>,
    local: LocalLogStats,
    status: &str,
    detail: String,
) -> ProviderUsage {
    ProviderUsage {
        id: "claude".to_string(),
        name: "Claude Code".to_string(),
        status: status.to_string(),
        source: "로컬 로그 폴백".to_string(),
        plan,
        windows: vec![],
        today_tokens: local.today_tokens,
        today_cost_usd: Some(local.today_cost_usd),
        today_requests: local.today_requests,
        week_tokens: local.week_tokens,
        week_cost_usd: Some(local.week_cost_usd),
        month_tokens: local.month_tokens,
        month_cost_usd: Some(local.month_cost_usd),
        detail: Some(detail),
        fetched_at: now_iso(),
    }
}

fn not_configured_usage(reason: &str) -> ProviderUsage {
    ProviderUsage {
        id: "claude".to_string(),
        name: "Claude Code".to_string(),
        status: "not_configured".to_string(),
        source: "미연결".to_string(),
        plan: None,
        windows: vec![],
        today_tokens: 0,
        today_cost_usd: None,
        today_requests: 0,
        week_tokens: 0,
        week_cost_usd: None,
        month_tokens: 0,
        month_cost_usd: None,
        detail: Some(reason.to_string()),
        fetched_at: now_iso(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_five_hour_seven_day_and_model_weekly_windows() {
        let sample = json!({
            "five_hour": { "utilization": 42.5, "resets_at": "2026-12-03T18:00:00Z" },
            "seven_day": { "utilization": 61.0, "resets_at": "2026-12-07T03:00:00Z" },
            "seven_day_opus": { "utilization": 15.0, "resets_at": "2026-12-07T03:00:00Z" },
            "seven_day_sonnet": { "utilization": 22.0, "resets_at": "2026-12-07T03:00:00Z" },
            "extra_usage": { "is_enabled": true, "utilization": 12.0 }
        });
        let windows = parse_oauth_usage_response(&sample);
        assert_eq!(windows.len(), 5);
        assert_eq!(windows[0].label, "5시간");
        assert_eq!(windows[1].label, "주간");
        assert_eq!(windows[2].label, "Opus 주간");
        assert_eq!(windows[3].label, "Sonnet 주간");
        assert_eq!(windows[4].label, "추가 사용");
    }

    #[test]
    fn decodes_utf8_and_utf16le_credential_blobs() {
        let json_str = r#"{"claudeAiOauth":{"accessToken":"tok_123","expiresAt":9999999999}}"#;
        assert_eq!(
            decode_credential_blob(json_str.as_bytes()).as_deref(),
            Some(json_str)
        );
        let utf16_bytes: Vec<u8> = json_str
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(
            decode_credential_blob(&utf16_bytes).as_deref(),
            Some(json_str)
        );
    }
}

#[test]
fn parses_numeric_resets_and_alternate_quota_fields() {
    let q = parse_oauth_usage_response(
        &serde_json::json!({"limits":[{"name":"5h","used_percentage":"34.5%","reset_at":1800000000}],"weekly":{"utilization":0}}),
    );
    assert_eq!(q.len(), 2);
    let five = q.iter().find(|q| q.label == "5시간").unwrap();
    assert_eq!(five.window_minutes, Some(300));
    assert_eq!(five.used_percent, 34.5);
    assert!(five.resets_at.is_some());
}
