use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use walkdir::WalkDir;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{
    estimate_token_cost_usd, home_dir, is_epoch_expired, now_iso, start_of_today_utc, ProviderCache,
};

const LOAD_CODE_ASSIST_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
const RETRIEVE_QUOTA_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota";
const CACHE_KEY: &str = "gemini";

#[derive(Debug, Default)]
pub struct GeminiLocalStats {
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
struct GeminiOAuthCreds {
    access_token: String,
    expiry_date: Option<i64>,
}

fn gemini_dir() -> Option<PathBuf> {
    Some(home_dir()?.join(".gemini"))
}

fn read_gemini_oauth_creds(base_dir: &Path) -> Option<GeminiOAuthCreds> {
    let raw = fs::read_to_string(base_dir.join("oauth_creds.json")).ok()?;
    let json: Value = serde_json::from_str(raw.trim().trim_start_matches('\u{feff}')).ok()?;
    let access_token = json
        .get("access_token")
        .or_else(|| json.get("accessToken"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if access_token.is_empty() {
        return None;
    }
    let expiry_date = json
        .get("expiry_date")
        .or_else(|| json.get("expiryDate"))
        .and_then(Value::as_i64);
    Some(GeminiOAuthCreds {
        access_token,
        expiry_date,
    })
}

pub fn parse_load_code_assist(json: &Value) -> (Option<String>, Option<String>, bool) {
    let project = json
        .get("cloudaicompanionProject")
        .and_then(|v| {
            v.as_str()
                .map(ToString::to_string)
                .or_else(|| v.get("id").and_then(Value::as_str).map(ToString::to_string))
        })
        .filter(|s| !s.trim().is_empty());

    let paid_name = json
        .get("paidTier")
        .and_then(|t| t.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let current_id = json
        .get("currentTier")
        .and_then(|t| t.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("");

    let plan = paid_name.clone().or_else(|| match current_id {
        "standard-tier" => Some("Paid".to_string()),
        "free-tier" => Some("Free".to_string()),
        "legacy-tier" => Some("Legacy".to_string()),
        other if !other.is_empty() => Some(other.to_string()),
        _ => None,
    });

    // Detect June 2026 consumer-tier migration to Antigravity (UNSUPPORTED_CLIENT)
    let has_unsupported = json
        .get("ineligibleTiers")
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|t| {
                t.get("reasonCode")
                    .and_then(Value::as_str)
                    .is_some_and(|c| c == "UNSUPPORTED_CLIENT")
            })
        });
    let consumer_migrated = has_unsupported && paid_name.is_none() && current_id != "standard-tier";

    (project, plan, consumer_migrated)
}

pub fn parse_retrieve_user_quota_response(json: &Value) -> Vec<QuotaWindow> {
    let Some(buckets) = json.get("buckets").and_then(Value::as_array) else {
        return vec![];
    };

    let mut pro_worst: Option<(f64, Option<String>)> = None;
    let mut flash_worst: Option<(f64, Option<String>)> = None;
    let mut lite_worst: Option<(f64, Option<String>)> = None;

    for b in buckets {
        let Some(rem) = b.get("remainingFraction").and_then(Value::as_f64) else {
            continue;
        };
        let used = ((1.0 - rem.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0);
        let reset = b
            .get("resetTime")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let model = b
            .get("modelId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();

        let slot = if model.contains("lite") {
            &mut lite_worst
        } else if model.contains("flash") {
            &mut flash_worst
        } else if model.contains("pro") || model.contains("gemini") {
            &mut pro_worst
        } else {
            continue;
        };

        match slot {
            Some((prev_used, _)) if used <= *prev_used => {}
            _ => *slot = Some((used, reset)),
        }
    }

    let mut windows = Vec::new();
    if let Some((used, reset)) = pro_worst {
        windows.push(QuotaWindow {
            label: "Pro 한도".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: Some(1_440),
        });
    }
    if let Some((used, reset)) = flash_worst {
        windows.push(QuotaWindow {
            label: "Flash 한도".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: Some(1_440),
        });
    }
    if let Some((used, reset)) = lite_worst {
        windows.push(QuotaWindow {
            label: "Flash Lite".to_string(),
            used_percent: used,
            resets_at: reset,
            window_minutes: Some(1_440),
        });
    }
    windows
}

// Gemini CLI writes both JSON objects and append-only JSONL chats.
pub(super) fn gemini_chat(raw: &str) -> Option<Value> {
    if let Ok(doc) = serde_json::from_str::<Value>(raw) {
        return Some(doc);
    }
    let mut lines = raw
        .lines()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok());
    let mut head = lines.next()?;
    head.get("sessionId")?.as_str()?;
    let mut messages = vec![];
    let mut ids = std::collections::HashMap::new();
    for line in lines {
        if !line.get("type").is_some_and(Value::is_string) {
            continue;
        }
        if let Some(id) = line.get("id").and_then(Value::as_str) {
            let i = *ids.entry(id.to_string()).or_insert(messages.len());
            if i < messages.len() {
                messages[i] = line;
                continue;
            }
        }
        messages.push(line);
    }
    head["messages"] = Value::Array(messages);
    Some(head)
}

#[test]
fn jsonl_updates_replace_repeated_messages() {
    let s = r#"{"sessionId":"s"}
{"type":"user","content":"test"}
{"id":"a","type":"gemini","tokens":{"input":12}}
{"id":"a","type":"gemini","tokens":{"input":20}}
{"type":"incomplete"#;
    let doc = gemini_chat(s).unwrap();
    assert_eq!(doc["messages"].as_array().unwrap().len(), 2);
    assert_eq!(doc["messages"][1]["tokens"]["input"], 20);
}

pub fn parse_gemini_chat_json(
    json: &Value,
    today_utc: DateTime<Utc>,
    week_cutoff: DateTime<Utc>,
    month_cutoff: DateTime<Utc>,
    stats: &mut GeminiLocalStats,
) {
    let fallback_ts = json
        .get("lastUpdated")
        .or_else(|| json.get("startTime"))
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let Some(messages) = json.get("messages").and_then(Value::as_array) else {
        return;
    };

    for msg in messages {
        let ts = msg
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .or(fallback_ts);

        let Some(ts) = ts else { continue };
        if ts < month_cutoff {
            continue;
        }

        let (input, output, cached, thoughts) = if let Some(tok) = msg.get("tokens") {
            (
                tok.get("input").and_then(Value::as_u64).unwrap_or(0),
                tok.get("output").and_then(Value::as_u64).unwrap_or(0),
                tok.get("cached").and_then(Value::as_u64).unwrap_or(0),
                tok.get("thoughts").and_then(Value::as_u64).unwrap_or(0),
            )
        } else if let Some(um) = msg.get("usageMetadata") {
            (
                um.get("promptTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                um.get("candidatesTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                um.get("cachedContentTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                um.get("thoughtsTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
            )
        } else {
            (0, 0, 0, 0)
        };

        let total = input + output + thoughts;
        if total == 0 {
            continue;
        }

        let model = msg
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("gemini-3.5-flash");
        let uncached_in = input.saturating_sub(cached);
        let cost = estimate_token_cost_usd(model, uncached_in, cached, 0, output + thoughts);

        stats.has_any_logs = true;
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

pub fn scan_gemini_sessions(base_dir: &Path) -> GeminiLocalStats {
    let mut stats = GeminiLocalStats::default();
    let tmp_dir = base_dir.join("tmp");
    if !tmp_dir.exists() {
        return stats;
    }

    let today_utc = start_of_today_utc();
    let week_cutoff = Utc::now() - chrono::Duration::days(7);
    let month_cutoff = Utc::now() - chrono::Duration::days(30);
    let mtime_cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(31 * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    for entry in WalkDir::new(tmp_dir)
        .max_depth(5)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("json" | "jsonl")
        ) {
            continue;
        }
        let in_chats = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some("chats");
        if !in_chats {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if modified < mtime_cutoff {
                    continue;
                }
            }
        }

        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let Some(json) = gemini_chat(&raw) else {
            continue;
        };
        parse_gemini_chat_json(&json, today_utc, week_cutoff, month_cutoff, &mut stats);
    }

    stats
}

pub async fn fetch_gemini_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
    auto_reconnect: bool,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(base_dir) = gemini_dir() else {
        return not_configured("홈 디렉터리를 찾을 수 없습니다.");
    };

    let has_dir = base_dir.exists();
    let dir_clone = base_dir.clone();
    let stats = tokio::task::spawn_blocking(move || scan_gemini_sessions(&dir_clone))
        .await
        .unwrap_or_default();

    if !has_dir {
        let u = not_configured(
            "Gemini CLI 로그인 시 Pro·Flash 한도가 표시됩니다. (개인 계정은 위 Antigravity 사용 권장)",
        );
        cache.put(CACHE_KEY, u.clone(), None);
        return u;
    }

    // Try live Gemini CLI OAuth quota API if `~/.gemini/oauth_creds.json` exists and is unexpired
    #[cfg(windows)]
    if read_gemini_oauth_creds(&base_dir)
        .and_then(|c| c.expiry_date)
        .is_some_and(is_epoch_expired)
        && auto_reconnect
        && super::renew_due("gemini")
    {
        let _ = tokio::task::spawn_blocking(|| {
            use super::cli::{Cancel, LimitedCommand};
            use std::os::windows::process::CommandExt;
            let cli = PathBuf::from(std::env::var_os("APPDATA")?).join("npm/gemini.cmd");
            if !cli.is_file() {
                return None;
            }
            std::process::Command::new(cli)
                .arg("--list-sessions")
                .creation_flags(0x08000000)
                .current_dir(std::env::temp_dir())
                .limited(Duration::from_secs(25), &Cancel::default())
                .ok()
        })
        .await;
    }
    if let Some(creds) = read_gemini_oauth_creds(&base_dir) {
        let expired = creds.expiry_date.is_some_and(is_epoch_expired);
        if !expired {
            let mut project_id: Option<String> = None;
            let mut plan: Option<String> = None;
            let mut consumer_migrated = false;

            if let Ok(resp) = client
                .post(LOAD_CODE_ASSIST_URL)
                .bearer_auth(&creds.access_token)
                .json(&json!({
                    "metadata": { "ideType": "GEMINI_CLI", "pluginType": "GEMINI" }
                }))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(body) = resp.json::<Value>().await {
                        let (proj, p, migrated) = parse_load_code_assist(&body);
                        project_id = proj;
                        plan = p;
                        consumer_migrated = migrated;
                    }
                }
            }

            let quota_body = match project_id {
                Some(ref pid) => json!({ "project": pid }),
                None => json!({}),
            };

            if let Ok(qresp) = client
                .post(RETRIEVE_QUOTA_URL)
                .bearer_auth(&creds.access_token)
                .json(&quota_body)
                .send()
                .await
            {
                if qresp.status().is_success() {
                    if let Ok(qjson) = qresp.json::<Value>().await {
                        let windows = parse_retrieve_user_quota_response(&qjson);
                        if !windows.is_empty() {
                            let u = ProviderUsage {
                                id: "gemini".to_string(),
                                name: "Gemini".to_string(),
                                status: "ok".to_string(),
                                source: "Gemini API".to_string(),
                                plan,
                                windows,
                                today_tokens: stats.today_tokens,
                                today_cost_usd: (stats.today_cost_usd > 0.0)
                                    .then_some(stats.today_cost_usd),
                                today_requests: stats.today_requests,
                                week_tokens: stats.week_tokens,
                                week_cost_usd: (stats.week_cost_usd > 0.0)
                                    .then_some(stats.week_cost_usd),
                                month_tokens: stats.month_tokens,
                                month_cost_usd: (stats.month_cost_usd > 0.0)
                                    .then_some(stats.month_cost_usd),
                                detail: Some("Gemini CLI OAuth 실시간 한도 조회".to_string()),
                                fetched_at: now_iso(),
                            };
                            cache.put(CACHE_KEY, u.clone(), None);
                            return u;
                        }
                    }
                } else if qresp.status().as_u16() == 403 && consumer_migrated {
                    let u = ProviderUsage {
                        id: "gemini".to_string(),
                        name: "Gemini".to_string(),
                        status: if stats.has_any_logs {
                            "local_only".to_string()
                        } else {
                            "not_configured".to_string()
                        },
                        source: "Antigravity 통합".to_string(),
                        plan: Some("개인 계정".to_string()),
                        windows: vec![],
                        today_tokens: stats.today_tokens,
                        today_cost_usd: (stats.today_cost_usd > 0.0)
                            .then_some(stats.today_cost_usd),
                        today_requests: stats.today_requests,
                        week_tokens: stats.week_tokens,
                        week_cost_usd: (stats.week_cost_usd > 0.0)
                            .then_some(stats.week_cost_usd),
                        month_tokens: stats.month_tokens,
                        month_cost_usd: (stats.month_cost_usd > 0.0)
                            .then_some(stats.month_cost_usd),
                        detail: Some(
                            "개인 Google AI Pro 계정은 Google 정책상 위 Antigravity(agy) 카드에서 Gemini 5시간·주간 한도가 표시됩니다."
                                .to_string(),
                        ),
                        fetched_at: now_iso(),
                    };
                    cache.put(CACHE_KEY, u.clone(), None);
                    return u;
                }
            }
        } else {
            let u = ProviderUsage {
                id: "gemini".to_string(),
                name: "Gemini".to_string(),
                status: "expired".to_string(),
                source: "토큰 만료".to_string(),
                plan: None,
                windows: vec![],
                today_tokens: stats.today_tokens,
                today_cost_usd: Some(stats.today_cost_usd),
                today_requests: stats.today_requests,
                week_tokens: stats.week_tokens,
                week_cost_usd: Some(stats.week_cost_usd),
                month_tokens: stats.month_tokens,
                month_cost_usd: Some(stats.month_cost_usd),
                detail: Some(
                    "Gemini OAuth 토큰 만료 — 터미널에서 `gemini` 실행 시 자동 갱신됩니다."
                        .to_string(),
                ),
                fetched_at: now_iso(),
            };
            cache.put(CACHE_KEY, u.clone(), None);
            return u;
        }
    }

    let has_auth = base_dir.join("settings.json").exists()
        || base_dir.join("oauth_creds.json").exists()
        || base_dir.join("google_accounts.json").exists();

    if !stats.has_any_logs && !has_auth {
        let u = not_configured(
            "Workspace/기업 계정은 Gemini CLI 로그인, 개인 AI Pro 계정은 위 Antigravity(agy)로 연결하세요.",
        );
        cache.put(CACHE_KEY, u.clone(), None);
        return u;
    }

    let u = ProviderUsage {
        id: "gemini".to_string(),
        name: "Gemini".to_string(),
        status: "local_only".to_string(),
        source: "로컬 세션".to_string(),
        plan: None,
        windows: vec![],
        today_tokens: stats.today_tokens,
        today_cost_usd: (stats.today_cost_usd > 0.0).then_some(stats.today_cost_usd),
        today_requests: stats.today_requests,
        week_tokens: stats.week_tokens,
        week_cost_usd: (stats.week_cost_usd > 0.0).then_some(stats.week_cost_usd),
        month_tokens: stats.month_tokens,
        month_cost_usd: (stats.month_cost_usd > 0.0).then_some(stats.month_cost_usd),
        detail: if stats.has_any_logs {
            Some("~/.gemini/tmp 로컬 세션 집계 기준".to_string())
        } else {
            Some(
                "연결됨 — 최근 30일 로컬 세션 기록 없음 (개인 계정은 Antigravity 카드 확인)"
                    .to_string(),
            )
        },
        fetched_at: now_iso(),
    };
    cache.put(CACHE_KEY, u.clone(), None);
    u
}

fn not_configured(reason: &str) -> ProviderUsage {
    ProviderUsage {
        id: "gemini".to_string(),
        name: "Gemini".to_string(),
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

    #[test]
    fn parses_gemini_chat_token_fields() {
        let now = Utc::now().to_rfc3339();
        let sample = json!({
            "messages": [
                {
                    "type": "gemini",
                    "timestamp": now,
                    "model": "gemini-3.5-flash",
                    "tokens": { "input": 10000, "output": 2000, "cached": 4000, "thoughts": 500 }
                }
            ]
        });
        let mut stats = GeminiLocalStats::default();
        parse_gemini_chat_json(
            &sample,
            Utc::now() - chrono::Duration::hours(1),
            Utc::now() - chrono::Duration::days(7),
            Utc::now() - chrono::Duration::days(30),
            &mut stats,
        );
        assert!(stats.has_any_logs);
        assert_eq!(stats.today_requests, 1);
        assert_eq!(stats.today_tokens, 12500);
        assert_eq!(stats.week_tokens, 12500);
        assert!(stats.today_cost_usd > 0.0);
    }

    #[test]
    fn parses_retrieve_user_quota_buckets_into_pro_and_flash() {
        let sample = json!({
            "buckets": [
                {
                    "modelId": "gemini-3.5-pro",
                    "remainingFraction": 0.65,
                    "resetTime": "2026-12-05T00:00:00Z"
                },
                {
                    "modelId": "gemini-3.5-flash",
                    "remainingFraction": 0.90,
                    "resetTime": "2026-12-05T00:00:00Z"
                }
            ]
        });
        let windows = parse_retrieve_user_quota_response(&sample);
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].label, "Pro 한도");
        assert!((windows[0].used_percent - 35.0).abs() < 0.01);
        assert_eq!(windows[1].label, "Flash 한도");
        assert!((windows[1].used_percent - 10.0).abs() < 0.01);
    }

    #[test]
    fn detects_consumer_migration_in_load_code_assist() {
        let sample = json!({
            "ineligibleTiers": [
                { "reasonCode": "UNSUPPORTED_CLIENT" }
            ]
        });
        let (_, _, migrated) = parse_load_code_assist(&sample);
        assert!(migrated);
    }
}
