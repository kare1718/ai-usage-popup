use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{home_dir, now_iso, ProviderCache};

const COPILOT_USER_URL: &str = "https://api.github.com/copilot_internal/user";
const CACHE_KEY: &str = "copilot";

fn read_token_from_apps_json(path: PathBuf) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let json: Value = serde_json::from_str(&raw).ok()?;
    let map = json.as_object()?;
    for (k, v) in map {
        if k.to_lowercase().contains("github.com") {
            if let Some(tok) = v.get("oauth_token").and_then(Value::as_str) {
                let t = tok.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
    }
    None
}

fn read_token_from_gh_hosts_yml(path: PathBuf) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let mut in_github = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if !line.starts_with(' ') && !line.starts_with('\t') && trimmed.ends_with(':') {
            in_github = trimmed.starts_with("github.com");
            continue;
        }
        if in_github {
            if let Some(rest) = trimmed.strip_prefix("oauth_token:") {
                let tok = rest.trim().trim_matches('"').trim_matches('\'');
                if !tok.is_empty() {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}

fn discover_copilot_token() -> Option<String> {
    let mut apps_paths: Vec<PathBuf> = Vec::new();
    let mut gh_paths: Vec<PathBuf> = Vec::new();

    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        apps_paths.push(PathBuf::from(&local_app).join("github-copilot").join("apps.json"));
    }
    if let Ok(app_data) = std::env::var("APPDATA") {
        apps_paths.push(PathBuf::from(&app_data).join("github-copilot").join("apps.json"));
        gh_paths.push(PathBuf::from(&app_data).join("GitHub CLI").join("hosts.yml"));
    }
    if let Some(home) = home_dir() {
        apps_paths.push(home.join(".config").join("github-copilot").join("apps.json"));
        gh_paths.push(home.join(".config").join("gh").join("hosts.yml"));
    }

    for p in apps_paths {
        if let Some(tok) = read_token_from_apps_json(p) {
            return Some(tok);
        }
    }
    for p in gh_paths {
        if let Some(tok) = read_token_from_gh_hosts_yml(p) {
            return Some(tok);
        }
    }
    None
}

fn format_copilot_plan(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "individual" | "copilot_pro" | "pro" => "Pro".to_string(),
        "individual_pro_plus" | "pro_plus" => "Pro+".to_string(),
        "business" => "Business".to_string(),
        "enterprise" => "Enterprise".to_string(),
        "free" => "Free".to_string(),
        other => other.to_string(),
    }
}

pub fn parse_copilot_user_response(json: &Value) -> (Option<String>, Vec<QuotaWindow>, Option<String>) {
    let plan = json
        .get("copilot_plan")
        .or_else(|| json.get("access_type_sku"))
        .and_then(Value::as_str)
        .map(format_copilot_plan);

    let reset_date = json
        .get("quota_reset_date_utc")
        .or_else(|| json.get("quota_reset_date"))
        .and_then(Value::as_str)
        .map(|s| {
            if s.contains('T') {
                s.to_string()
            } else {
                format!("{s}T00:00:00Z")
            }
        });

    let mut windows = Vec::new();
    let mut detail_parts = Vec::new();

    if let Some(snaps) = json.get("quota_snapshots").and_then(Value::as_object) {
        if let Some(prem) = snaps.get("premium_interactions").filter(|v| v.is_object()) {
            let unlimited = prem
                .get("unlimited")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !unlimited {
                if let Some(pct_rem) = prem.get("percent_remaining").and_then(Value::as_f64) {
                    let used = (100.0 - pct_rem.clamp(0.0, 100.0)).clamp(0.0, 100.0);
                    windows.push(QuotaWindow {
                        label: "프리미엄(월간)".to_string(),
                        used_percent: used,
                        resets_at: reset_date.clone(),
                        window_minutes: Some(43_200),
                    });
                    if let (Some(rem), Some(ent)) = (
                        prem.get("remaining").and_then(Value::as_i64),
                        prem.get("entitlement").and_then(Value::as_i64),
                    ) {
                        detail_parts.push(format!("프리미엄 잔여 {rem}/{ent}"));
                    }
                }
            }
        }

        if let Some(chat) = snaps.get("chat").filter(|v| v.is_object()) {
            let unlimited = chat
                .get("unlimited")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !unlimited {
                if let Some(pct_rem) = chat.get("percent_remaining").and_then(Value::as_f64) {
                    let used = (100.0 - pct_rem.clamp(0.0, 100.0)).clamp(0.0, 100.0);
                    windows.push(QuotaWindow {
                        label: "채팅(월간)".to_string(),
                        used_percent: used,
                        resets_at: reset_date.clone(),
                        window_minutes: Some(43_200),
                    });
                }
            }
        }
    }

    let detail = if detail_parts.is_empty() {
        None
    } else {
        Some(detail_parts.join(" · "))
    };
    (plan, windows, detail)
}

pub async fn fetch_copilot_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(token) = discover_copilot_token() else {
        let usage = ProviderUsage {
            id: "copilot".to_string(),
            name: "GitHub Copilot".to_string(),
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
            detail: Some("Copilot 또는 gh CLI 로그인 시 자동 표시됩니다.".to_string()),
            fetched_at: now_iso(),
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    };

    let resp = client
        .get(COPILOT_USER_URL)
        .header("Authorization", format!("token {token}"))
        .header("Accept", "application/json")
        .header("Editor-Version", "vscode/1.99.0")
        .header("User-Agent", "GitHubCopilotChat/0.26.0")
        .header("X-GitHub-Api-Version", "2025-04-01")
        .send()
        .await;

    let usage = match resp {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(json) => {
                let (plan, windows, detail) = parse_copilot_user_response(&json);
                ProviderUsage {
                    id: "copilot".to_string(),
                    name: "GitHub Copilot".to_string(),
                    status: if windows.is_empty() {
                        "local_only".to_string()
                    } else {
                        "ok".to_string()
                    },
                    source: "Copilot API".to_string(),
                    plan,
                    windows,
                    today_tokens: 0,
                    today_cost_usd: None,
                    today_requests: 0,
                    week_tokens: 0,
                    week_cost_usd: None,
                    month_tokens: 0,
                    month_cost_usd: None,
                    detail: detail.or_else(|| Some("무제한 플랜 또는 할당량 정보 없음".to_string())),
                    fetched_at: now_iso(),
                }
            }
            Err(e) => error_usage(format!("응답 파싱 실패: {e}")),
        },
        Ok(r) if r.status().as_u16() == 401 || r.status().as_u16() == 403 => ProviderUsage {
            id: "copilot".to_string(),
            name: "GitHub Copilot".to_string(),
            status: "not_configured".to_string(),
            source: "미구독/만료".to_string(),
            plan: None,
            windows: vec![],
            today_tokens: 0,
            today_cost_usd: None,
            today_requests: 0,
            week_tokens: 0,
            week_cost_usd: None,
            month_tokens: 0,
            month_cost_usd: None,
            detail: Some("Copilot 구독 없음 또는 토큰 권한 부족".to_string()),
            fetched_at: now_iso(),
        },
        Ok(r) => error_usage(format!("HTTP {} 응답", r.status().as_u16())),
        Err(e) => error_usage(format!("네트워크 오류: {e}")),
    };

    cache.put(CACHE_KEY, usage.clone(), None);
    usage
}

fn error_usage(detail: String) -> ProviderUsage {
    ProviderUsage {
        id: "copilot".to_string(),
        name: "GitHub Copilot".to_string(),
        status: "error".to_string(),
        source: "오류".to_string(),
        plan: None,
        windows: vec![],
        today_tokens: 0,
        today_cost_usd: None,
        today_requests: 0,
        week_tokens: 0,
        week_cost_usd: None,
        month_tokens: 0,
        month_cost_usd: None,
        detail: Some(detail),
        fetched_at: now_iso(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_copilot_premium_and_chat_quotas() {
        let sample = json!({
            "copilot_plan": "individual",
            "quota_reset_date_utc": "2027-01-01T00:00:00Z",
            "quota_snapshots": {
                "premium_interactions": {
                    "entitlement": 300,
                    "remaining": 210,
                    "percent_remaining": 70.0,
                    "unlimited": false
                },
                "chat": {
                    "unlimited": true
                }
            }
        });
        let (plan, windows, detail) = parse_copilot_user_response(&sample);
        assert_eq!(plan.as_deref(), Some("Pro"));
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].label, "프리미엄(월간)");
        assert!((windows[0].used_percent - 30.0).abs() < 0.01);
        assert_eq!(detail.as_deref(), Some("프리미엄 잔여 210/300"));
    }
}
