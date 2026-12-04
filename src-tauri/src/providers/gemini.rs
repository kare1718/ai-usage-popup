use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::Value;
use walkdir::WalkDir;

use crate::models::ProviderUsage;
use crate::providers::{estimate_token_cost_usd, home_dir, now_iso, start_of_today_utc};

#[derive(Debug, Default)]
pub struct GeminiLocalStats {
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_requests: u64,
    pub month_tokens: u64,
    pub month_cost_usd: f64,
    pub has_any_logs: bool,
}

fn gemini_dir() -> Option<PathBuf> {
    Some(home_dir()?.join(".gemini"))
}

pub fn parse_gemini_chat_json(
    json: &Value,
    today_utc: DateTime<Utc>,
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
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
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
        let Ok(json) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        parse_gemini_chat_json(&json, today_utc, month_cutoff, &mut stats);
    }

    stats
}

pub async fn fetch_gemini_usage() -> ProviderUsage {
    let Some(base_dir) = gemini_dir() else {
        return not_configured("홈 디렉터리를 찾을 수 없습니다.");
    };

    let has_dir = base_dir.exists();
    let dir_clone = base_dir.clone();
    let stats = tokio::task::spawn_blocking(move || scan_gemini_sessions(&dir_clone))
        .await
        .unwrap_or_default();

    if !has_dir {
        return not_configured("~/.gemini 폴더를 찾지 못했습니다.");
    }

    let has_auth = base_dir.join("settings.json").exists()
        || base_dir.join("oauth_creds.json").exists()
        || base_dir.join("google_accounts.json").exists();

    if !stats.has_any_logs && !has_auth {
        return not_configured("Gemini CLI 설정 또는 최근 세션 기록이 없습니다.");
    }

    ProviderUsage {
        id: "gemini".to_string(),
        name: "Gemini CLI".to_string(),
        status: "local_only".to_string(),
        source: "로컬 세션".to_string(),
        plan: None,
        windows: vec![],
        today_tokens: stats.today_tokens,
        today_cost_usd: Some(stats.today_cost_usd),
        today_requests: stats.today_requests,
        week_tokens: 0,
        week_cost_usd: None,
        month_tokens: stats.month_tokens,
        month_cost_usd: Some(stats.month_cost_usd),
        detail: if stats.has_any_logs {
            Some("~/.gemini/tmp 로컬 세션 토큰 집계 기준".to_string())
        } else {
            Some("연결됨 — 최근 30일 로컬 채팅 기록 없음".to_string())
        },
        fetched_at: now_iso(),
    }
}

fn not_configured(reason: &str) -> ProviderUsage {
    ProviderUsage {
        id: "gemini".to_string(),
        name: "Gemini CLI".to_string(),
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
            Utc::now() - chrono::Duration::days(30),
            &mut stats,
        );
        assert!(stats.has_any_logs);
        assert_eq!(stats.today_requests, 1);
        assert_eq!(stats.today_tokens, 12500);
        assert!(stats.today_cost_usd > 0.0);
    }
}
