use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde_json::Value;
use walkdir::WalkDir;

use crate::models::{ProviderUsage, QuotaWindow};
use crate::providers::{
    home_dir, is_epoch_expired, is_jwt_expired, now_iso, start_of_today_utc, ProviderCache,
};

const GROK_BILLING_URL: &str = "https://cli-chat-proxy.grok.com/v1/billing?format=credits";
const GROK_SETTINGS_URL: &str = "https://cli-chat-proxy.grok.com/v1/settings";
const CACHE_KEY: &str = "grok";

#[derive(Debug, Clone)]
pub struct GrokAuth {
    pub token: String,
    pub expires_at: Option<String>,
    pub expires_epoch: Option<i64>,
    pub plan_hint: Option<String>,
}

#[derive(Debug, Default)]
pub struct GrokLocalStats {
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_requests: u64,
    pub week_tokens: u64,
    pub week_cost_usd: f64,
    pub month_tokens: u64,
    pub month_cost_usd: f64,
    pub has_any_logs: bool,
}

fn grok_home_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("GROK_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    Some(home_dir()?.join(".grok"))
}

pub fn parse_grok_auth_json(raw: &str) -> Option<GrokAuth> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}');
    let json: Value = serde_json::from_str(trimmed).ok()?;
    let obj = json.as_object()?;

    // Collect candidate entries: prefer `https://auth.x.ai*`, then `https://accounts.x.ai/sign-in`, then any entry with `key`
    let mut ranked: Vec<(u8, &Value)> = Vec::new();
    for (k, v) in obj {
        if !v.is_object() {
            continue;
        }
        let has_key = v
            .get("key")
            .or_else(|| v.get("access_token"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());
        if !has_key {
            continue;
        }
        let rank = if k.starts_with("https://auth.x.ai") {
            0
        } else if k.starts_with("https://accounts.x.ai") {
            1
        } else {
            2
        };
        ranked.push((rank, v));
    }

    // Also support flat auth object with top-level `key` / `access_token`
    if ranked.is_empty()
        && json
            .get("key")
            .or_else(|| json.get("access_token"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    {
        ranked.push((3, &json));
    }

    ranked.sort_by_key(|(r, _)| *r);
    let (_, entry) = ranked.first()?;

    let token = entry
        .get("key")
        .or_else(|| entry.get("access_token"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();

    if token.is_empty() || token.starts_with("xai-") {
        // Management/API keys are not SuperGrok OAuth bearer tokens
        return None;
    }

    let expires_at = entry
        .get("expires_at")
        .or_else(|| entry.get("expiresAt"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let expires_epoch = entry
        .get("expires_at")
        .or_else(|| entry.get("expiresAt"))
        .and_then(Value::as_i64);

    let plan_hint = entry.get("auth_mode").and_then(Value::as_str).map(|m| {
        if m.to_lowercase().contains("oidc") || m.to_lowercase().contains("supergrok") {
            "SuperGrok".to_string()
        } else {
            m.to_string()
        }
    });

    Some(GrokAuth {
        token,
        expires_at,
        expires_epoch,
        plan_hint,
    })
}

fn is_grok_auth_expired(auth: &GrokAuth) -> bool {
    if let Some(ep) = auth.expires_epoch {
        return is_epoch_expired(ep);
    }
    if let Some(ref iso) = auth.expires_at {
        if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
            return dt.with_timezone(&Utc) <= Utc::now() + chrono::Duration::seconds(60);
        }
    }
    is_jwt_expired(&auth.token).unwrap_or(false)
}

fn discover_grok_auth(grok_dir: &Path) -> Option<GrokAuth> {
    if let Ok(raw) = fs::read_to_string(grok_dir.join("auth.json")) {
        if let Some(auth) = parse_grok_auth_json(&raw) {
            return Some(auth);
        }
    }
    if let Ok(env_tok) = std::env::var("GROK_OAUTH_TOKEN") {
        let t = env_tok.trim();
        if !t.is_empty() && !t.starts_with("xai-") {
            return Some(GrokAuth {
                token: t.to_string(),
                expires_at: None,
                expires_epoch: None,
                plan_hint: Some("SuperGrok".to_string()),
            });
        }
    }
    None
}

fn extract_cent_val(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    v.get("val").and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

fn format_product_name(raw: &str) -> &str {
    match raw {
        "GrokBuild" => "Grok Build",
        "GrokChat" => "Grok Chat",
        "GrokImagine" => "Imagine",
        "GrokAppBuilder" => "App Builder",
        other => other,
    }
}

pub fn parse_grok_billing_response(
    json: &Value,
) -> (Option<String>, Vec<QuotaWindow>, Option<String>) {
    let config = json.get("config").unwrap_or(json);

    let plan = json
        .get("subscription_tier_display")
        .or_else(|| json.get("subscription_tier"))
        .or_else(|| config.get("subscriptionTier"))
        .or_else(|| config.get("subscription_tier"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let start_iso = config
        .get("currentPeriod")
        .and_then(|p| p.get("start"))
        .or_else(|| config.get("billingPeriodStart"))
        .or_else(|| {
            json.get("billingCycle")
                .and_then(|c| c.get("billingPeriodStart"))
        })
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let end_iso = config
        .get("currentPeriod")
        .and_then(|p| p.get("end"))
        .or_else(|| config.get("billingPeriodEnd"))
        .or_else(|| {
            json.get("billingCycle")
                .and_then(|c| c.get("billingPeriodEnd"))
        })
        .and_then(Value::as_str)
        .map(ToString::to_string);

    // Infer period label ("주간" / "월간" / "크레딧") from start..end duration when available
    let (window_label, window_minutes) = match (
        start_iso
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok()),
        end_iso
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok()),
    ) {
        (Some(s), Some(e)) if e > s => {
            let days = (e - s).num_hours() as f64 / 24.0;
            if days <= 10.5 {
                ("주간 크레딧".to_string(), Some(10_080))
            } else if days >= 25.0 {
                ("월간 크레딧".to_string(), Some(43_200))
            } else {
                (
                    "크레딧".to_string(),
                    Some(((e - s).num_minutes().max(60)) as u64),
                )
            }
        }
        _ => ("주간 크레딧".to_string(), Some(10_080)),
    };

    let mut used_pct = config
        .get("creditUsagePercent")
        .or_else(|| config.get("credit_usage_percent"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        });

    // Fallback 1: onDemandUsed / onDemandCap
    if used_pct.is_none() {
        let used = config
            .get("onDemandUsed")
            .or_else(|| json.get("usage").and_then(|u| u.get("onDemandUsed")))
            .and_then(extract_cent_val);
        let cap = config
            .get("onDemandCap")
            .or_else(|| json.get("onDemandCap"))
            .and_then(extract_cent_val);
        if let (Some(u), Some(c)) = (used, cap) {
            if c > 0.0 {
                used_pct = Some((u / c * 100.0).clamp(0.0, 100.0));
            }
        }
    }

    // Fallback 2: legacy monthlyLimit / usage.totalUsed
    if used_pct.is_none() {
        let total_used = json
            .get("usage")
            .and_then(|u| u.get("totalUsed"))
            .and_then(extract_cent_val);
        let monthly_limit = json.get("monthlyLimit").and_then(extract_cent_val);
        if let (Some(u), Some(limit)) = (total_used, monthly_limit) {
            if limit > 0.0 {
                used_pct = Some((u / limit * 100.0).clamp(0.0, 100.0));
            }
        }
    }

    let mut windows = Vec::new();
    if let Some(pct) = used_pct.filter(|n| n.is_finite()) {
        windows.push(QuotaWindow {
            label: window_label,
            used_percent: pct.clamp(0.0, 100.0),
            resets_at: end_iso,
            window_minutes,
        });
    }

    let mut detail_parts = Vec::new();

    if let Some(products) = config.get("productUsage").and_then(Value::as_array) {
        let mut prod_strs: Vec<String> = products
            .iter()
            .filter_map(|p| {
                let name = p.get("product").and_then(Value::as_str)?;
                let pct = p
                    .get("usagePercent")
                    .or_else(|| p.get("usage_percent"))
                    .and_then(Value::as_f64)?;
                if pct > 0.0 {
                    Some(format!("{} {:.0}%", format_product_name(name), pct))
                } else {
                    None
                }
            })
            .collect();
        if !prod_strs.is_empty() {
            prod_strs.truncate(3);
            detail_parts.push(prod_strs.join(" · "));
        }
    }

    if let Some(bal_obj) = config
        .get("prepaidBalance")
        .or_else(|| config.get("prepaid_balance"))
    {
        if let Some(cents) = extract_cent_val(bal_obj) {
            if cents >= 0.0 {
                detail_parts.push(format!("충전 잔액 ${:.2}", cents / 100.0));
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

pub fn parse_grok_updates_line(
    line: &str,
    today_utc: DateTime<Utc>,
    week_cutoff: DateTime<Utc>,
    month_cutoff: DateTime<Utc>,
    fallback_ts: DateTime<Utc>,
    stats: &mut GrokLocalStats,
) {
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let is_turn = val
        .get("sessionUpdate")
        .or_else(|| val.get("type"))
        .and_then(Value::as_str)
        .is_some_and(|s| s == "turn_completed");
    if !is_turn {
        return;
    }

    let ts = val
        .get("endedAt")
        .or_else(|| val.get("timestamp"))
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(fallback_ts);

    if ts < month_cutoff {
        return;
    }

    let usage = val.get("usage").unwrap_or(&val);
    let total = usage
        .get("totalTokens")
        .or_else(|| usage.get("total_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or_else(|| {
            let inp = usage
                .get("inputTokens")
                .or_else(|| usage.get("input_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let out = usage
                .get("outputTokens")
                .or_else(|| usage.get("output_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            inp + out
        });

    if total == 0 {
        return;
    }

    // costUsdTicks is in 1e-10 USD units
    let cost_usd = usage
        .get("costUsdTicks")
        .or_else(|| val.get("costUsdTicks"))
        .and_then(Value::as_f64)
        .map(|ticks| ticks / 1e10)
        .unwrap_or(0.0);

    stats.has_any_logs = true;
    stats.month_tokens += total;
    stats.month_cost_usd += cost_usd;
    if ts >= week_cutoff {
        stats.week_tokens += total;
        stats.week_cost_usd += cost_usd;
    }
    if ts >= today_utc {
        stats.today_tokens += total;
        stats.today_cost_usd += cost_usd;
        stats.today_requests += 1;
    }
}

pub fn scan_grok_sessions(grok_dir: &Path) -> GrokLocalStats {
    let mut stats = GrokLocalStats::default();
    let sessions_dir = grok_dir.join("sessions");
    if !sessions_dir.exists() {
        return stats;
    }

    let today_utc = start_of_today_utc();
    let week_cutoff = Utc::now() - chrono::Duration::days(7);
    let month_cutoff = Utc::now() - chrono::Duration::days(30);
    let mtime_cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(31 * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    for entry in WalkDir::new(&sessions_dir)
        .min_depth(2)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_dir() {
            continue;
        }
        let dir = entry.path();
        let updates_path = dir.join("updates.jsonl");
        if updates_path.is_file() {
            let Ok(meta) = fs::metadata(&updates_path) else {
                continue;
            };
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if modified < mtime_cutoff {
                continue;
            }
            let fallback_ts: DateTime<Utc> = modified.into();
            if let Ok(file) = File::open(&updates_path) {
                for line in BufReader::new(file).lines().map_while(Result::ok) {
                    if line.contains("turn_completed") {
                        parse_grok_updates_line(
                            &line,
                            today_utc,
                            week_cutoff,
                            month_cutoff,
                            fallback_ts,
                            &mut stats,
                        );
                    }
                }
            }
            continue;
        }

        // Fallback to signals.json when updates.jsonl is not present
        let signals_path = dir.join("signals.json");
        if signals_path.is_file() {
            let Ok(meta) = fs::metadata(&signals_path) else {
                continue;
            };
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if modified < mtime_cutoff {
                continue;
            }
            let ts: DateTime<Utc> = modified.into();
            if ts < month_cutoff {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&signals_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&raw) {
                    let before = json
                        .get("totalTokensBeforeCompaction")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let ctx = json
                        .get("contextTokensUsed")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let total = before + ctx;
                    if total > 0 {
                        stats.has_any_logs = true;
                        stats.month_tokens += total;
                        if ts >= week_cutoff {
                            stats.week_tokens += total;
                        }
                        if ts >= today_utc {
                            stats.today_tokens += total;
                            stats.today_requests +=
                                json.get("turnCount").and_then(Value::as_u64).unwrap_or(1);
                        }
                    }
                }
            }
        }
    }

    stats
}

async fn fetch_grok_tier_display(client: &reqwest::Client, token: &str) -> Option<String> {
    let resp = tokio::time::timeout(
        Duration::from_secs(2),
        client
            .get(GROK_SETTINGS_URL)
            .header("Authorization", format!("Bearer {token}"))
            .header("x-xai-token-auth", "xai-grok-cli")
            .header("Accept", "application/json")
            .send(),
    )
    .await
    .ok()?
    .ok()?;

    if !resp.status().is_success() {
        return None;
    }
    let json = resp.json::<Value>().await.ok()?;
    json.get("subscription_tier_display")
        .or_else(|| json.get("subscriptionTierDisplay"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

// The official CLI refreshes its own session when listing models. This does not
// start a conversation, launch a browser or give the widget a refresh token.
async fn renew_grok(dir: &Path) -> Option<GrokAuth> {
    if !super::renew_due(CACHE_KEY) {
        return None;
    }
    let binary =
        home_dir()?
            .join(".grok/bin")
            .join(if cfg!(windows) { "grok.exe" } else { "grok" });
    if !binary.is_file() {
        return None;
    }
    tokio::task::spawn_blocking(move || {
        use super::cli::{Cancel, LimitedCommand};
        let mut cmd = std::process::Command::new(binary);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.arg("models")
            .current_dir(std::env::temp_dir())
            .limited(Duration::from_secs(20), &Cancel::default())
            .ok()?
            .status
            .success()
            .then_some(())
    })
    .await
    .ok()??;
    discover_grok_auth(dir).filter(|auth| !is_grok_auth_expired(auth))
}

async fn grok_billing(
    client: &reqwest::Client,
    auth: &GrokAuth,
) -> reqwest::Result<reqwest::Response> {
    client
        .get(GROK_BILLING_URL)
        .bearer_auth(&auth.token)
        .header("x-xai-token-auth", "xai-grok-cli")
        .header("Accept", "application/json")
        .send()
        .await
}

pub async fn fetch_grok_usage(
    client: &reqwest::Client,
    cache: &ProviderCache,
    min_ttl: Duration,
    force: bool,
    auto_reconnect: bool,
) -> ProviderUsage {
    if let Some(cached) = cache.get_fresh(CACHE_KEY, min_ttl, force) {
        return cached;
    }

    let Some(grok_dir) = grok_home_dir() else {
        return not_configured("홈 디렉터리를 찾을 수 없습니다.");
    };

    let dir_for_logs = grok_dir.clone();
    let local = tokio::task::spawn_blocking(move || scan_grok_sessions(&dir_for_logs))
        .await
        .unwrap_or_default();

    let auth = discover_grok_auth(&grok_dir);

    let Some(mut auth) = auth else {
        if local.has_any_logs {
            let usage = local_only_usage(
                local,
                None,
                "로컬 로그",
                "Grok Build 로컬 세션 집계 기준 (~/.grok/sessions)",
            );
            cache.put(CACHE_KEY, usage.clone(), None);
            return usage;
        }
        let installed = grok_dir.exists();
        let usage = not_configured(if installed {
            "Grok Build 설치됨 — `grok login`으로 로그인하면 주간 크레딧이 표시됩니다."
        } else {
            "Grok Build CLI 설치 및 로그인 시 SuperGrok/X Premium+ 한도가 자동 표시됩니다."
        });
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    };

    if auto_reconnect && is_grok_auth_expired(&auth) {
        if let Some(next) = renew_grok(&grok_dir).await {
            auth = next;
        }
    }
    if is_grok_auth_expired(&auth) {
        let usage = ProviderUsage {
            id: "grok".to_string(),
            name: "Grok".to_string(),
            status: "expired".to_string(),
            source: "토큰 만료".to_string(),
            plan: auth.plan_hint,
            windows: vec![],
            today_tokens: local.today_tokens,
            today_cost_usd: (local.today_cost_usd > 0.0).then_some(local.today_cost_usd),
            today_requests: local.today_requests,
            week_tokens: local.week_tokens,
            week_cost_usd: (local.week_cost_usd > 0.0).then_some(local.week_cost_usd),
            month_tokens: local.month_tokens,
            month_cost_usd: (local.month_cost_usd > 0.0).then_some(local.month_cost_usd),
            detail: Some("Grok 인증이 만료됐습니다. 자동 연결에서 로그인한 뒤 다시 조회하세요. 앱에서 한도를 제공하지 않으면 Grok의 /usage로 확인하세요.".to_string()),
            fetched_at: now_iso(),
        };
        cache.put(CACHE_KEY, usage.clone(), None);
        return usage;
    }

    let mut resp = grok_billing(client, &auth).await;
    if auto_reconnect
        && resp
            .as_ref()
            .is_ok_and(|r| r.status() == reqwest::StatusCode::UNAUTHORIZED)
    {
        if let Some(next) = renew_grok(&grok_dir)
            .await
            .filter(|next| next.token != auth.token)
        {
            auth = next;
            resp = grok_billing(client, &auth).await;
        }
    }

    let mut usage = match resp {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(json) => {
                let (parsed_plan, windows, detail) = parse_grok_billing_response(&json);
                let tier = fetch_grok_tier_display(client, &auth.token).await;
                let plan = tier.or(parsed_plan).or(auth.plan_hint);
                let detail = if windows.is_empty() {
                    let mut message="Grok 연결이 확인됐습니다. 현재 계정의 사용률은 Grok에서 /usage로 확인하세요.".to_string();
                    if let Some(bal) = detail {
                        message.push_str(&format!(" · {bal}"));
                    }
                    Some(message)
                } else {
                    detail
                };

                ProviderUsage {
                    id: "grok".to_string(),
                    name: "Grok".to_string(),
                    status: "ok".to_string(),
                    source: "Grok CLI API".to_string(),
                    plan,
                    windows,
                    today_tokens: local.today_tokens,
                    today_cost_usd: (local.today_cost_usd > 0.0).then_some(local.today_cost_usd),
                    today_requests: local.today_requests,
                    week_tokens: local.week_tokens,
                    week_cost_usd: (local.week_cost_usd > 0.0).then_some(local.week_cost_usd),
                    month_tokens: local.month_tokens,
                    month_cost_usd: (local.month_cost_usd > 0.0).then_some(local.month_cost_usd),
                    detail: detail
                        .or_else(|| Some("Grok Build OAuth 실시간 크레딧 조회 기준".to_string())),
                    fetched_at: now_iso(),
                }
            }
            Err(e) => local_only_usage(
                local,
                auth.plan_hint,
                "응답 오류",
                &format!("Grok 크레딧 응답 파싱 실패: {e}"),
            ),
        },
        Ok(r) if r.status().as_u16() == 401 || r.status().as_u16() == 403 => ProviderUsage {
            id: "grok".to_string(),
            name: "Grok".to_string(),
            status: "expired".to_string(),
            source: "재로그인 필요".to_string(),
            plan: auth.plan_hint,
            windows: vec![],
            today_tokens: local.today_tokens,
            today_cost_usd: (local.today_cost_usd > 0.0).then_some(local.today_cost_usd),
            today_requests: local.today_requests,
            week_tokens: local.week_tokens,
            week_cost_usd: (local.week_cost_usd > 0.0).then_some(local.week_cost_usd),
            month_tokens: local.month_tokens,
            month_cost_usd: (local.month_cost_usd > 0.0).then_some(local.month_cost_usd),
            detail: Some(
                "인증 만료 또는 팀 계정 제한 — `grok login` 상태를 확인하세요.".to_string(),
            ),
            fetched_at: now_iso(),
        },
        Ok(r) if r.status().as_u16() == 429 => {
            let mut u = local_only_usage(
                local,
                auth.plan_hint,
                "일시 제한",
                "Grok API 요청 빈도 제한(429) — 잠시 후 자동 재시도합니다.",
            );
            u.status = "rate_limited".to_string();
            cache.put(CACHE_KEY, u.clone(), Some(600));
            return u;
        }
        Ok(r) => local_only_usage(
            local,
            auth.plan_hint,
            "로컬 폴백",
            &format!(
                "Grok API HTTP {} — 로컬 세션 기준 표시",
                r.status().as_u16()
            ),
        ),
        Err(e) => local_only_usage(
            local,
            auth.plan_hint,
            "오프라인",
            &format!("네트워크 오류({e}) — 로컬 세션 기준 표시"),
        ),
    };

    if usage.status == "local_only" {
        usage.status = "error".into();
    }
    cache.put(CACHE_KEY, usage.clone(), None);
    usage
}

fn local_only_usage(
    local: GrokLocalStats,
    plan: Option<String>,
    source: &str,
    detail: &str,
) -> ProviderUsage {
    ProviderUsage {
        id: "grok".to_string(),
        name: "Grok".to_string(),
        status: "local_only".to_string(),
        source: source.to_string(),
        plan,
        windows: vec![],
        today_tokens: local.today_tokens,
        today_cost_usd: (local.today_cost_usd > 0.0).then_some(local.today_cost_usd),
        today_requests: local.today_requests,
        week_tokens: local.week_tokens,
        week_cost_usd: (local.week_cost_usd > 0.0).then_some(local.week_cost_usd),
        month_tokens: local.month_tokens,
        month_cost_usd: (local.month_cost_usd > 0.0).then_some(local.month_cost_usd),
        detail: Some(detail.to_string()),
        fetched_at: now_iso(),
    }
}

fn not_configured(detail: &str) -> ProviderUsage {
    ProviderUsage {
        id: "grok".to_string(),
        name: "Grok".to_string(),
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
        detail: Some(detail.to_string()),
        fetched_at: now_iso(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_grok_auth_prefers_supergrok_oidc_key() {
        let sample = json!({
            "https://accounts.x.ai/sign-in": {
                "key": "legacy-tok",
                "auth_mode": "legacy"
            },
            "https://auth.x.ai::cli-client": {
                "key": "supergrok-tok-123",
                "auth_mode": "oidc",
                "expires_at": "2099-01-01T00:00:00Z"
            }
        });
        let auth = parse_grok_auth_json(&sample.to_string()).expect("auth");
        assert_eq!(auth.token, "supergrok-tok-123");
        assert_eq!(auth.plan_hint.as_deref(), Some("SuperGrok"));
        assert!(!is_grok_auth_expired(&auth));
    }

    #[test]
    fn billing_period_alone_does_not_imply_zero_usage() {
        let (_, windows, _) = parse_grok_billing_response(&serde_json::json!({
          "config":{"currentPeriod":{"start":"2027-01-01T00:00:00Z","end":"2027-01-08T00:00:00Z"},
          "prepaidBalance":{"val":0},"additionalUsageLimit":{"spent":{"val":0}}}
        }));
        assert!(windows.is_empty());
    }

    #[test]
    fn parses_grok_credits_billing_with_prepaid_and_products() {
        let sample = json!({
            "config": {
                "creditUsagePercent": 34.5,
                "currentPeriod": {
                    "start": "2026-12-01T00:00:00Z",
                    "end": "2026-12-08T00:00:00Z"
                },
                "prepaidBalance": { "val": 1446 },
                "productUsage": [
                    { "product": "GrokBuild", "usagePercent": 24.0 },
                    { "product": "GrokChat", "usagePercent": 10.5 }
                ]
            }
        });
        let (_, windows, detail) = parse_grok_billing_response(&sample);
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].label, "주간 크레딧");
        assert!((windows[0].used_percent - 34.5).abs() < 0.01);
        let d = detail.unwrap_or_default();
        assert!(d.contains("Grok Build 24%"));
        assert!(d.contains("$14.46"));
    }

    #[test]
    fn parses_grok_updates_jsonl_turn_completed() {
        let now = Utc::now();
        let line = json!({
            "sessionUpdate": "turn_completed",
            "endedAt": now.to_rfc3339(),
            "usage": {
                "inputTokens": 4000,
                "outputTokens": 1200,
                "costUsdTicks": 500_000_000_i64
            }
        })
        .to_string();
        let mut stats = GrokLocalStats::default();
        parse_grok_updates_line(
            &line,
            now - chrono::Duration::hours(1),
            now - chrono::Duration::days(7),
            now - chrono::Duration::days(30),
            now,
            &mut stats,
        );
        assert!(stats.has_any_logs);
        assert_eq!(stats.today_tokens, 5200);
        assert!((stats.today_cost_usd - 0.05).abs() < 0.0001);
    }
}
