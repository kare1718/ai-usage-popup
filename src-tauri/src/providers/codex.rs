use super::log_index::Index;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{
    estimate_token_cost_usd, home_dir, is_jwt_expired, now_iso, start_of_today_utc, ProviderCache,
};

const CODEX_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const CACHE_KEY: &str = "codex";

#[derive(Debug)]
struct CodexAuth {
    access_token: String,
    account_id: Option<String>,
}

#[derive(Debug, Default)]
pub struct CodexRolloutStats {
    pub latest_windows: Vec<QuotaWindow>,
    pub latest_ts: Option<DateTime<Utc>>,
    pub plan: Option<String>,
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_requests: u64,
    pub week_tokens: u64,
    pub week_cost_usd: f64,
    pub month_tokens: u64,
    pub month_cost_usd: f64,
    pub has_any_logs: bool,
}

fn codex_home_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("CODEX_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    Some(home_dir()?.join(".codex"))
}

fn read_codex_auth(codex_dir: &Path) -> Option<CodexAuth> {
    let raw = fs::read_to_string(codex_dir.join("auth.json")).ok()?;
    let json: Value = serde_json::from_str(&raw).ok()?;

    let tokens = json.get("tokens").unwrap_or(&json);
    let access_token = tokens
        .get("access_token")
        .or_else(|| tokens.get("accessToken"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();

    if access_token.is_empty() {
        return None;
    }

    let account_id = tokens
        .get("account_id")
        .or_else(|| tokens.get("accountId"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(CodexAuth {
        access_token,
        account_id,
    })
}

fn window_label_from_minutes(minutes: Option<u64>, fallback: &str) -> String {
    match minutes {
        Some(m) if m <= 360 => "5시간".to_string(),
        Some(m) if m <= 1440 => format!("{}시간", (m / 60).max(1)),
        Some(m) if m >= 7200 => "주간".to_string(),
        Some(m) => format!("{}일", (m / 1440).max(1)),
        None => fallback.to_string(),
    }
}

fn parse_reset_timestamp(val: &Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        return Some(s.to_string());
    }
    if let Some(n) = val.as_i64() {
        let secs = if n > 10_000_000_000 { n / 1000 } else { n };
        return Utc
            .timestamp_opt(secs, 0)
            .single()
            .map(|dt| dt.to_rfc3339());
    }
    None
}

pub fn parse_wham_usage_response(json: &Value) -> (Option<String>, Vec<QuotaWindow>) {
    let plan = json
        .get("plan_type")
        .and_then(Value::as_str)
        .map(format_plan_name);

    let mut windows = Vec::new();
    if let Some(rl) = json.get("rate_limit").filter(|v| v.is_object()) {
        for (slot, fallback) in [("primary_window", "세션"), ("secondary_window", "주간")] {
            if let Some(w) = rl.get(slot).filter(|v| v.is_object()) {
                if let Some(pct) = w.get("used_percent").and_then(Value::as_f64) {
                    let window_minutes = w
                        .get("limit_window_seconds")
                        .and_then(Value::as_u64)
                        .map(|s| s / 60);
                    let resets_at =
                        w.get("reset_at")
                            .and_then(parse_reset_timestamp)
                            .or_else(|| {
                                w.get("reset_after_seconds")
                                    .and_then(Value::as_i64)
                                    .map(|s| {
                                        (Utc::now() + chrono::Duration::seconds(s)).to_rfc3339()
                                    })
                            });

                    windows.push(QuotaWindow {
                        label: window_label_from_minutes(window_minutes, fallback),
                        used_percent: pct.clamp(0.0, 100.0),
                        resets_at,
                        window_minutes,
                    });
                }
            }
        }
    }

    (plan, windows)
}

fn format_plan_name(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "plus" => "Plus".to_string(),
        "pro" => "Pro".to_string(),
        "team" => "Team".to_string(),
        "enterprise" => "Enterprise".to_string(),
        "edu" | "education" => "Edu".to_string(),
        other => other.to_string(),
    }
}

fn extract_rollout_rate_limits(rl: &Value) -> Vec<QuotaWindow> {
    let mut out = Vec::new();
    for (slot, fallback) in [("primary", "5시간"), ("secondary", "주간")] {
        if let Some(w) = rl.get(slot).filter(|v| v.is_object()) {
            if let Some(pct) = w.get("used_percent").and_then(Value::as_f64) {
                let minutes = w.get("window_minutes").and_then(Value::as_u64).or_else(|| {
                    w.get("limit_window_seconds")
                        .and_then(Value::as_u64)
                        .map(|s| s / 60)
                });
                let resets_at = w
                    .get("resets_at")
                    .or_else(|| w.get("reset_at"))
                    .and_then(parse_reset_timestamp)
                    .or_else(|| {
                        w.get("resets_in_seconds")
                            .and_then(Value::as_i64)
                            .map(|s| (Utc::now() + chrono::Duration::seconds(s)).to_rfc3339())
                    });

                out.push(QuotaWindow {
                    label: window_label_from_minutes(minutes, fallback),
                    used_percent: pct.clamp(0.0, 100.0),
                    resets_at,
                    window_minutes: minutes,
                });
            }
        }
    }
    out
}

pub fn scan_codex_rollouts(codex_dir: &Path) -> CodexRolloutStats {
    let mut stats = CodexRolloutStats::default();
    let sessions_dir = codex_dir.join("sessions");
    if !sessions_dir.exists() {
        return stats;
    }

    let today_utc = start_of_today_utc();
    let week_cutoff = Utc::now() - chrono::Duration::days(7);
    let month_cutoff = Utc::now() - chrono::Duration::days(30);
    struct Rollout {
        model: String,
        previous: u64,
        stats: CodexRolloutStats,
        rows: Vec<(DateTime<Utc>, u64, f64)>,
    }
    impl Default for Rollout {
        fn default() -> Self {
            Self {
                model: "gpt-5-codex".into(),
                previous: 0,
                stats: Default::default(),
                rows: vec![],
            }
        }
    }
    static INDEX: LazyLock<Mutex<Index<Rollout>>> = LazyLock::new(Default::default);
    let mut index = INDEX.lock().unwrap_or_else(|e| e.into_inner());
    for file in index.scan(&[sessions_dir], |file, line| {
        if !line.contains("token_count") && !line.contains("turn_context") {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            return;
        };

        let payload = v.get("payload").unwrap_or(&v);
        if payload.get("type").and_then(Value::as_str) == Some("turn_context")
            || v.get("type").and_then(Value::as_str) == Some("turn_context")
        {
            if let Some(m) = payload.get("model").and_then(Value::as_str) {
                file.model = m.to_string();
            }
            return;
        }

        let is_token_count = payload.get("type").and_then(Value::as_str) == Some("token_count")
            || v.get("type").and_then(Value::as_str) == Some("token_count");
        if !is_token_count {
            return;
        }

        let ts = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        file.stats.has_any_logs = true;

        if let Some(rl) = payload.get("rate_limits").filter(|x| x.is_object()) {
            let should_update = match (ts, file.stats.latest_ts) {
                (Some(cur), Some(prev)) => cur >= prev,
                (Some(_), None) => true,
                (None, None) => true,
                _ => false,
            };
            if should_update {
                let parsed = extract_rollout_rate_limits(rl);
                if !parsed.is_empty() {
                    file.stats.latest_windows = parsed;
                    file.stats.latest_ts = ts;
                    if let Some(p) = rl.get("plan_type").and_then(Value::as_str) {
                        file.stats.plan = Some(format_plan_name(p));
                    }
                }
            }
        }

        if let Some(ts) = ts {
            if ts < month_cutoff {
                return;
            }
            if let Some(info) = payload.get("info").filter(|x| x.is_object()) {
                // Use total_token_usage change guard to avoid counting duplicate bar-only events.
                let running_total = info
                    .get("total_token_usage")
                    .and_then(|t| t.get("total_tokens"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);

                if running_total > 0 && running_total == file.previous {
                    return;
                }
                if running_total > 0 {
                    file.previous = running_total;
                }

                if let Some(last) = info.get("last_token_usage").filter(|x| x.is_object()) {
                    let input = last
                        .get("input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let cached = last
                        .get("cached_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let output = last
                        .get("output_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let uncached_in = input.saturating_sub(cached);
                    let turn_total = input + output;
                    if turn_total > 0 {
                        let cost =
                            estimate_token_cost_usd(&file.model, uncached_in, cached, 0, output);
                        file.rows.push((ts, turn_total, cost));
                    }
                }
            }
        }
    }) {
        stats.has_any_logs |= file.stats.has_any_logs;
        if !file.stats.latest_windows.is_empty() && file.stats.latest_ts >= stats.latest_ts {
            stats.latest_windows = file.stats.latest_windows.clone();
            stats.latest_ts = file.stats.latest_ts;
            stats.plan = file.stats.plan.clone();
        }
        for &(ts, total, cost) in &file.rows {
            if ts < month_cutoff {
                continue;
            }
            stats.month_tokens += total;
            stats.month_cost_usd += cost;
            if ts >= week_cutoff {
                stats.week_tokens += total;
                stats.week_cost_usd += cost;
            }
            if ts >= today_utc {
                stats.today_tokens += total;
                stats.today_cost_usd += cost;
                stats.today_requests += 1;
            }
        }
    }
    stats
}

pub async fn fetch_codex_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
    progress: Option<&tauri::ipc::Channel<ProviderUsage>>,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(codex_dir) = codex_home_dir() else {
        return not_configured_usage("홈 디렉터리를 찾을 수 없습니다.");
    };

    let dir_clone = codex_dir.clone();
    let logs = tokio::task::spawn_blocking(move || scan_codex_rollouts(&dir_clone));
    let mut usage = fetch_remote(codex_dir, CodexRolloutStats::default(), client, cache).await;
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
    if usage.windows.is_empty() && !totals.latest_windows.is_empty() {
        usage.windows = totals.latest_windows;
        usage.status = "local_only".into();
        usage.source = "로컬 세션".into();
        if usage.plan.is_none() {
            usage.plan = totals.plan;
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
    codex_dir: PathBuf,
    rollout: CodexRolloutStats,
    client: &reqwest::Client,
    cache: &ProviderCache,
) -> ProviderUsage {
    let auth = read_codex_auth(&codex_dir);
    let Some(auth) = auth else {
        let usage = if rollout.has_any_logs {
            ProviderUsage {
                id: "codex".to_string(),
                name: "OpenAI Codex".to_string(),
                status: "local_only".to_string(),
                source: "로컬 세션 로그".to_string(),
                plan: rollout.plan,
                windows: rollout.latest_windows,
                today_tokens: rollout.today_tokens,
                today_cost_usd: Some(rollout.today_cost_usd),
                today_requests: rollout.today_requests,
                week_tokens: rollout.week_tokens,
                week_cost_usd: Some(rollout.week_cost_usd),
                month_tokens: rollout.month_tokens,
                month_cost_usd: Some(rollout.month_cost_usd),
                detail: Some("로컬 rollout 로그 기준 표시 중".to_string()),
                fetched_at: now_iso(),
            }
        } else {
            not_configured_usage("Codex 로그인 정보(.codex/auth.json)를 찾지 못했습니다.")
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    };

    // Never refresh Codex OAuth token; fall back to local rollout rate_limits if expired.
    if is_jwt_expired(&auth.access_token) == Some(true) {
        let has_windows = !rollout.latest_windows.is_empty();
        let usage = ProviderUsage {
            id: "codex".to_string(),
            name: "OpenAI Codex".to_string(),
            status: if has_windows {
                "local_only".to_string()
            } else {
                "expired".to_string()
            },
            source: "로컬 세션 폴백".to_string(),
            plan: rollout.plan,
            windows: rollout.latest_windows,
            today_tokens: rollout.today_tokens,
            today_cost_usd: Some(rollout.today_cost_usd),
            today_requests: rollout.today_requests,
            week_tokens: rollout.week_tokens,
            week_cost_usd: Some(rollout.week_cost_usd),
            month_tokens: rollout.month_tokens,
            month_cost_usd: Some(rollout.month_cost_usd),
            detail: Some(
                "OAuth 토큰 만료 — codex 실행 시 자동 갱신됩니다(로컬 로그 표시 중).".to_string(),
            ),
            fetched_at: now_iso(),
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    }

    let mut req = client
        .get(CODEX_USAGE_URL)
        .header("Authorization", format!("Bearer {}", auth.access_token))
        .header("User-Agent", "codex-cli/0.143.0")
        .header("Accept", "application/json");
    if let Some(acc) = auth.account_id {
        req = req.header("ChatGPT-Account-Id", acc);
    }

    match req.send().await {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(json) => {
                let (plan, mut windows) = parse_wham_usage_response(&json);
                if windows.is_empty() {
                    windows = rollout.latest_windows;
                }
                let usage = ProviderUsage {
                    id: "codex".to_string(),
                    name: "OpenAI Codex".to_string(),
                    status: "ok".to_string(),
                    source: "Codex API".to_string(),
                    plan: plan.or(rollout.plan),
                    windows,
                    today_tokens: rollout.today_tokens,
                    today_cost_usd: Some(rollout.today_cost_usd),
                    today_requests: rollout.today_requests,
                    week_tokens: rollout.week_tokens,
                    week_cost_usd: Some(rollout.week_cost_usd),
                    month_tokens: rollout.month_tokens,
                    month_cost_usd: Some(rollout.month_cost_usd),
                    detail: None,
                    fetched_at: now_iso(),
                };
                cache.put(CACHE_KEY, usage.clone(), None);
                usage
            }
            Err(e) => {
                let usage =
                    fallback_usage(rollout, format!("응답 파싱 실패({e}) — 로컬 로그 표시"));
                cache.put(CACHE_KEY, usage.clone(), None);
                usage
            }
        },
        Ok(r) if r.status().as_u16() == 429 => {
            let usage = fallback_usage(
                rollout,
                "Codex API 일시 제한(429) — 로컬 로그 표시 중(10분 후 재시도)".to_string(),
            );
            cache.put(CACHE_KEY, usage.clone(), Some(600));
            usage
        }
        Ok(r) => {
            let code = r.status().as_u16();
            let usage = fallback_usage(rollout, format!("HTTP {code} — 로컬 로그 폴백"));
            cache.put(CACHE_KEY, usage.clone(), None);
            usage
        }
        Err(e) => {
            let usage = fallback_usage(rollout, format!("네트워크 오류({e}) — 로컬 로그 폴백"));
            cache.put(CACHE_KEY, usage.clone(), None);
            usage
        }
    }
}

fn fallback_usage(rollout: CodexRolloutStats, detail: String) -> ProviderUsage {
    let status = if !rollout.latest_windows.is_empty() || rollout.has_any_logs {
        "local_only"
    } else {
        "error"
    };
    ProviderUsage {
        id: "codex".to_string(),
        name: "OpenAI Codex".to_string(),
        status: status.to_string(),
        source: "로컬 세션 폴백".to_string(),
        plan: rollout.plan,
        windows: rollout.latest_windows,
        today_tokens: rollout.today_tokens,
        today_cost_usd: Some(rollout.today_cost_usd),
        today_requests: rollout.today_requests,
        week_tokens: rollout.week_tokens,
        week_cost_usd: Some(rollout.week_cost_usd),
        month_tokens: rollout.month_tokens,
        month_cost_usd: Some(rollout.month_cost_usd),
        detail: Some(detail),
        fetched_at: now_iso(),
    }
}

fn not_configured_usage(reason: &str) -> ProviderUsage {
    ProviderUsage {
        id: "codex".to_string(),
        name: "OpenAI Codex".to_string(),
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
    fn classifies_wham_windows_by_duration() {
        let sample = json!({
            "plan_type": "plus",
            "rate_limit": {
                "primary_window": {
                    "used_percent": 27.0,
                    "limit_window_seconds": 18000,
                    "reset_at": 1796342400
                },
                "secondary_window": {
                    "used_percent": 54.0,
                    "limit_window_seconds": 604800,
                    "reset_at": 1796860800
                }
            }
        });
        let (plan, windows) = parse_wham_usage_response(&sample);
        assert_eq!(plan.as_deref(), Some("Plus"));
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].label, "5시간");
        assert_eq!(windows[1].label, "주간");
        assert!((windows[1].used_percent - 54.0).abs() < 0.01);
    }

    #[test]
    fn pro_plan_weekly_only_in_primary_slot_labels_as_weekly() {
        let sample = json!({
            "plan_type": "pro",
            "rate_limit": {
                "primary_window": {
                    "used_percent": 33.0,
                    "limit_window_seconds": 604800,
                    "reset_at": 1796860800
                }
            }
        });
        let (plan, windows) = parse_wham_usage_response(&sample);
        assert_eq!(plan.as_deref(), Some("Pro"));
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].label, "주간");
    }
}
