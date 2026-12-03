use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::Value;
use walkdir::WalkDir;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{
    estimate_token_cost_usd, home_dir, is_epoch_expired, now_iso, start_of_today_utc,
    ProviderCache,
};

const CLAUDE_USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const CLAUDE_BETA_HEADER: &str = "oauth-2025-04-20";
const CACHE_KEY: &str = "claude";

#[derive(Debug, Default)]
pub struct LocalLogStats {
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_requests: u64,
    pub month_tokens: u64,
    pub month_cost_usd: f64,
    pub has_any_logs: bool,
}

#[derive(Debug)]
struct ClaudeCredentials {
    access_token: String,
    expires_at: Option<i64>,
    plan: Option<String>,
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

fn read_credentials(claude_dir: &Path) -> Option<ClaudeCredentials> {
    let cred_path = claude_dir.join(".credentials.json");
    let raw = fs::read_to_string(cred_path).ok()?;
    let json: Value = serde_json::from_str(&raw).ok()?;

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
    })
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
    let projects_dir = claude_dir.join("projects");
    if !projects_dir.exists() {
        return stats;
    }

    let today_utc = start_of_today_utc();
    let month_cutoff = Utc::now() - chrono::Duration::days(30);
    let mtime_cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(31 * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut seen_ids: HashSet<String> = HashSet::new();

    for entry in WalkDir::new(projects_dir)
        .max_depth(4)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if modified < mtime_cutoff {
                    continue;
                }
            }
        }

        let Ok(file) = File::open(path) else {
            continue;
        };
        let reader = BufReader::new(file);

        for line in reader.lines().map_while(Result::ok) {
            if !line.contains("\"usage\"") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };

            let ts = v
                .get("timestamp")
                .and_then(Value::as_str)
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let Some(ts) = ts else { continue };
            if ts < month_cutoff {
                continue;
            }

            let msg = v.get("message").unwrap_or(&v);
            let Some(usage) = msg.get("usage") else {
                continue;
            };

            // Deduplicate streaming chunks by message.id or requestId.
            let dedup_id = msg
                .get("id")
                .and_then(Value::as_str)
                .or_else(|| v.get("requestId").and_then(Value::as_str))
                .map(ToString::to_string);
            if let Some(id) = dedup_id {
                if !seen_ids.insert(id) {
                    continue;
                }
            }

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

            let total = input + output + cache_read + cache_write;
            if total == 0 {
                continue;
            }

            let model = msg
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("claude-sonnet-5");
            let cost = estimate_token_cost_usd(model, input, cache_read, cache_write, output);

            stats.has_any_logs = true;
            stats.month_tokens += total;
            stats.month_cost_usd += cost;
            if ts >= today_utc {
                stats.today_tokens += total;
                stats.today_cost_usd += cost;
                stats.today_requests += 1;
            }
        }
    }

    stats
}

pub fn parse_oauth_usage_response(json: &Value) -> Vec<QuotaWindow> {
    let mut windows = Vec::new();

    if let Some(five) = json.get("five_hour").filter(|v| v.is_object()) {
        if let Some(util) = five.get("utilization").and_then(Value::as_f64) {
            windows.push(QuotaWindow {
                label: "5시간".to_string(),
                used_percent: util.clamp(0.0, 100.0),
                resets_at: five
                    .get("resets_at")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                window_minutes: Some(300),
            });
        }
    }

    if let Some(seven) = json.get("seven_day").filter(|v| v.is_object()) {
        if let Some(util) = seven.get("utilization").and_then(Value::as_f64) {
            windows.push(QuotaWindow {
                label: "주간".to_string(),
                used_percent: util.clamp(0.0, 100.0),
                resets_at: seven
                    .get("resets_at")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                window_minutes: Some(10_080),
            });
        }
    }

    if let Some(opus) = json.get("seven_day_opus").filter(|v| v.is_object()) {
        if let Some(util) = opus.get("utilization").and_then(Value::as_f64) {
            if util > 0.0 {
                windows.push(QuotaWindow {
                    label: "Opus 주간".to_string(),
                    used_percent: util.clamp(0.0, 100.0),
                    resets_at: opus
                        .get("resets_at")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    window_minutes: Some(10_080),
                });
            }
        }
    }

    windows
}

pub async fn fetch_claude_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(claude_dir) = claude_config_dir() else {
        return not_configured_usage("홈 디렉터리를 찾을 수 없습니다.");
    };

    // Always scan local logs in a blocking thread so token totals work even offline/expired.
    let dir_clone = claude_dir.clone();
    let local = tokio::task::spawn_blocking(move || scan_claude_logs(&dir_clone))
        .await
        .unwrap_or_default();

    let creds = read_credentials(&claude_dir);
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
                month_tokens: local.month_tokens,
                month_cost_usd: Some(local.month_cost_usd),
                detail: Some(
                    "~/.claude/.credentials.json 없음 — 로컬 세션 토큰만 집계 중".to_string(),
                ),
                fetched_at: now_iso(),
            }
        } else {
            not_configured_usage("Claude Code 로그인 정보(.claude/.credentials.json)를 찾지 못했습니다.")
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    };

    // Never refresh OAuth tokens: refresh tokens are single-use and would log out Claude Code CLI.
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
                month_tokens: local.month_tokens,
                month_cost_usd: Some(local.month_cost_usd),
                detail: Some(
                    "OAuth 토큰 만료 — 터미널에서 claude를 한 번 실행하면 자동 갱신됩니다."
                        .to_string(),
                ),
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
                    month_tokens: local.month_tokens,
                    month_cost_usd: Some(local.month_cost_usd),
                    detail: None,
                    fetched_at: now_iso(),
                };
                cache.put(CACHE_KEY, usage.clone(), None);
                usage
            }
            Err(e) => {
                let usage = error_with_local(
                    creds.plan,
                    local,
                    "error",
                    format!("응답 파싱 실패: {e}"),
                );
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
                "인증 만료(401) — 터미널에서 claude 실행 후 자동 복구됩니다.".to_string(),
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
    fn parses_five_hour_and_seven_day_windows() {
        let sample = json!({
            "five_hour": { "utilization": 42.5, "resets_at": "2026-12-03T18:00:00Z" },
            "seven_day": { "utilization": 61.0, "resets_at": "2026-12-07T03:00:00Z" },
            "seven_day_opus": { "utilization": 15.0, "resets_at": "2026-12-07T03:00:00Z" }
        });
        let windows = parse_oauth_usage_response(&sample);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].label, "5시간");
        assert!((windows[0].used_percent - 42.5).abs() < 0.01);
        assert_eq!(windows[1].label, "주간");
        assert_eq!(windows[2].label, "Opus 주간");
    }
}
