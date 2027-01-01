pub mod activity;
pub mod antigravity;
pub mod claude;
pub mod cli;
pub mod codex;
pub mod copilot;
pub mod gemini;
pub mod grok;
mod log_index;
pub mod service_api;
pub mod system_monitor;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Local, TimeZone, Utc};
use serde_json::Value;

use crate::models::{AppSettings, ProviderUsage, UsageDashboard};

#[derive(Debug, Clone)]
pub struct CachedRemote {
    pub failures: u32,
    pub fetched_at: Instant,
    pub backoff_until: Option<Instant>,
    pub provider: ProviderUsage,
}

#[derive(Default)]
pub struct ProviderCache {
    pub entries: Mutex<HashMap<String, CachedRemote>>,
}

impl ProviderCache {
    pub fn invalidate(&self, key: &str) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.remove(key);
        }
    }

    pub fn get_fresh(&self, key: &str, min_ttl: Duration, force: bool) -> Option<ProviderUsage> {
        let guard = self.entries.lock().ok()?;
        let entry = guard.get(key)?;
        let now = Instant::now();

        // Always respect 429 rate-limit backoff to avoid locking the user out.
        if let Some(until) = entry.backoff_until {
            if now < until {
                return Some(entry.provider.clone());
            }
        }

        // Even on manual refresh, apply a 15-second cooldown to protect OAuth endpoints.
        let effective_ttl = if force {
            Duration::from_secs(15)
        } else {
            min_ttl
        };

        let effective_ttl = if force || entry.backoff_until.is_some() {
            effective_ttl
        } else {
            effective_ttl.max(crate::reconnect::retry_delay(entry.failures))
        };
        if now.duration_since(entry.fetched_at) < effective_ttl {
            return Some(entry.provider.clone());
        }
        None
    }

    pub fn put(&self, key: &str, provider: ProviderUsage, backoff_secs: Option<u64>) {
        if let Ok(mut guard) = self.entries.lock() {
            let now = Instant::now();
            let failures = if crate::reconnect::failed(&provider) {
                guard.get(key).map_or(1, |e| e.failures.saturating_add(1))
            } else {
                0
            };
            guard.insert(
                key.to_string(),
                CachedRemote {
                    failures,
                    fetched_at: now,
                    backoff_until: backoff_secs.map(|s| now + Duration::from_secs(s)),
                    provider,
                },
            );
        }
    }
}

pub fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

/// Start of today in local timezone, converted to UTC for comparing ISO8601 log timestamps.
pub fn start_of_today_utc() -> DateTime<Utc> {
    let now_local = Local::now();
    let naive_midnight = now_local
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap_or_else(|| now_local.naive_local());
    Local
        .from_local_datetime(&naive_midnight)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|| Utc::now() - chrono::Duration::hours(24))
}

/// Read JWT `exp` claim locally without verifying signature or refreshing token.
/// Returns `Some(true)` if expired (with 60s safety margin), `Some(false)` if still fresh.
pub fn is_jwt_expired(token: &str) -> Option<bool> {
    let payload_b64 = token.split('.').nth(1)?;
    // Strip any stray padding before decoding with URL_SAFE_NO_PAD.
    let trimmed = payload_b64.trim_end_matches('=');
    let bytes = URL_SAFE_NO_PAD.decode(trimmed).ok()?;
    let json: Value = serde_json::from_slice(&bytes).ok()?;
    let exp = json.get("exp")?.as_i64()?;
    let now = Utc::now().timestamp();
    Some(now + 60 >= exp)
}

/// Check Unix timestamp (seconds or milliseconds) for expiry with a 60s safety margin.
pub fn is_epoch_expired(raw_ts: i64) -> bool {
    let exp_secs = if raw_ts > 10_000_000_000 {
        raw_ts / 1000
    } else {
        raw_ts
    };
    Utc::now().timestamp() + 60 >= exp_secs
}

/// Estimate API-equivalent USD cost from local token logs.
/// Rates are per 1M tokens (input, cache_read, cache_write, output).
pub fn estimate_token_cost_usd(
    model: &str,
    input_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let m = model.to_lowercase();
    let (in_rate, cache_read_rate, cache_write_rate, out_rate) = if m.contains("fable") {
        (8.0, 0.80, 10.0, 40.0)
    } else if m.contains("opus-5-5") || m.contains("opus-5.5") {
        (4.0, 0.20, 5.0, 20.0)
    } else if m.contains("opus") {
        (5.0, 0.50, 6.25, 25.0)
    } else if m.contains("sonnet-5") {
        (2.0, 0.20, 2.50, 10.0)
    } else if m.contains("sonnet") {
        (3.0, 0.30, 3.75, 15.0)
    } else if m.contains("haiku-5") {
        (0.10, 0.01, 0.125, 0.50)
    } else if m.contains("haiku") {
        (1.0, 0.10, 1.25, 5.0)
    } else if m.contains("astra") {
        (8.0, 0.80, 8.0, 40.0)
    } else if m.contains("gpt-6.2-sol") || m.contains("gpt-6-sol") || m.contains("sol") {
        (2.0, 0.20, 2.0, 10.0)
    } else if m.contains("terra") || m.contains("mini") {
        (1.0, 0.10, 1.0, 5.0)
    } else if m.contains("luna") || m.contains("nano") {
        (0.10, 0.01, 0.10, 0.50)
    } else if m.contains("gpt-5") || m.contains("codex") {
        (2.0, 0.20, 2.0, 10.0)
    } else if m.contains("gemini") && m.contains("lite") {
        (0.10, 0.025, 0.10, 0.40)
    } else if m.contains("gemini") && m.contains("flash") {
        (0.30, 0.075, 0.30, 2.50)
    } else if m.contains("gemini") {
        (1.25, 0.31, 1.25, 10.0)
    } else {
        (2.0, 0.20, 2.0, 10.0)
    };

    let m_unit = 1_000_000.0;
    (input_tokens as f64 / m_unit) * in_rate
        + (cache_read_tokens as f64 / m_unit) * cache_read_rate
        + (cache_write_tokens as f64 / m_unit) * cache_write_rate
        + (output_tokens as f64 / m_unit) * out_rate
}

pub async fn fetch_dashboard(
    client: &reqwest::Client,
    cache: &ProviderCache,
    settings: &AppSettings,
    force: bool,
    progress: Option<&tauri::ipc::Channel<ProviderUsage>>,
) -> UsageDashboard {
    // The UI timer sets the cadence. A second full interval from scan *completion*
    // would skip the next tick. Only coalesce concurrent/rapid requests here.
    let min_ttl = Duration::from_secs(15);
    let report = |p: ProviderUsage| {
        if let Some(ch) = progress {
            let _ = ch.send(p.clone());
        }
        Some(p)
    };

    let claude_fut = async {
        if settings.enabled_providers.claude {
            report(
                claude::fetch_claude_usage(
                    client,
                    cache,
                    min_ttl,
                    force,
                    settings.auto_reconnect,
                    progress,
                )
                .await,
            )
        } else {
            None
        }
    };

    let codex_fut = async {
        if settings.enabled_providers.codex {
            report(codex::fetch_codex_usage(client, cache, min_ttl, force, progress).await)
        } else {
            None
        }
    };

    let antigravity_fut = async {
        if settings.enabled_providers.antigravity {
            report(
                antigravity::fetch_antigravity_usage(
                    cache,
                    min_ttl,
                    force,
                    settings.auto_reconnect,
                )
                .await,
            )
        } else {
            None
        }
    };

    let gemini_fut = async {
        if settings.enabled_providers.gemini {
            report(
                gemini::fetch_gemini_usage(client, cache, min_ttl, force, settings.auto_reconnect)
                    .await,
            )
        } else {
            None
        }
    };

    let grok_fut = async {
        if settings.enabled_providers.grok {
            report(
                grok::fetch_grok_usage(client, cache, min_ttl, force, settings.auto_reconnect)
                    .await,
            )
        } else {
            None
        }
    };

    let copilot_fut = async {
        if settings.enabled_providers.copilot {
            report(
                copilot::fetch_copilot_usage(
                    client,
                    cache,
                    min_ttl,
                    force,
                    settings.auto_reconnect,
                )
                .await,
            )
        } else {
            None
        }
    };

    let service_fut = async {
        if settings.show_service_api {
            service_api::fetch_service_api_usage(client, settings).await
        } else {
            service_api::unconfigured_snapshot(settings)
        }
    };

    let (claude_res, codex_res, agy_res, gemini_res, grok_res, copilot_res, service_api) = tokio::join!(
        claude_fut,
        codex_fut,
        antigravity_fut,
        gemini_fut,
        grok_fut,
        copilot_fut,
        service_fut
    );

    let mut providers = Vec::new();
    if let Some(p) = claude_res {
        providers.push(p);
    }
    if let Some(p) = codex_res {
        providers.push(p);
    }
    if let Some(p) = agy_res {
        providers.push(p);
    }
    if let Some(p) = gemini_res {
        providers.push(p);
    }
    if let Some(p) = grok_res {
        providers.push(p);
    }
    if let Some(p) = copilot_res {
        providers.push(p);
    }

    let fetched_at = providers
        .iter()
        .map(|p| &p.fetched_at)
        .min()
        .cloned()
        .unwrap_or_else(now_iso);
    UsageDashboard {
        providers,
        service_api,
        fetched_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_expiry_parses_valid_unexpired_token() {
        let future = Utc::now().timestamp() + 3600;
        let payload = format!(r#"{{"exp":{}}}"#, future);
        let token = format!(
            "eyJhbGciOiJub25lIn0.{}.sig",
            URL_SAFE_NO_PAD.encode(payload)
        );
        assert_eq!(is_jwt_expired(&token), Some(false));
    }

    #[test]
    fn jwt_expiry_detects_expired_token() {
        let past = Utc::now().timestamp() - 120;
        let payload = format!(r#"{{"exp":{}}}"#, past);
        let token = format!(
            "eyJhbGciOiJub25lIn0.{}.sig",
            URL_SAFE_NO_PAD.encode(payload)
        );
        assert_eq!(is_jwt_expired(&token), Some(true));
    }

    #[test]
    fn epoch_expiry_handles_ms_and_sec() {
        let future_sec = Utc::now().timestamp() + 1800;
        assert!(!is_epoch_expired(future_sec));
        assert!(!is_epoch_expired(future_sec * 1000));
        assert!(is_epoch_expired(1_600_000_000));
    }
}

#[cfg(test)]
mod local_regressions {
    use super::*;
    use std::fs;
    #[test]
    fn nested_requests_are_counted_once() {
        let root =
            std::env::temp_dir().join(format!("jogyo-data-{}", Utc::now().timestamp_micros()));
        let deep = root.join("projects/a/b/subagents/c/d/e");
        fs::create_dir_all(&deep).unwrap();
        let make = |id: &str| {
            serde_json::json!({"timestamp":now_iso(),"type":"assistant","message":{"id":id,"usage":{"input_tokens":15,"output_tokens":3}}}).to_string()
        };
        fs::write(root.join("projects/a/main.jsonl"), make("a")).unwrap();
        fs::write(
            deep.join("nested.jsonl"),
            format!("{}\n{}\n", make("a"), make("b")),
        )
        .unwrap();
        assert_eq!(claude::scan_claude_logs(&root).month_tokens, 36);
        assert_eq!(claude::scan_claude_logs(&root).month_tokens, 36);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "Opt-in local measurement. Only prints counts and elapsed time."]
    fn measure_local_usage() {
        let home = home_dir().unwrap();
        for i in 0..3 {
            let t = Instant::now();
            let (cl, co) = std::thread::scope(|scope| {
                let cl = scope.spawn(|| claude::scan_claude_logs(&home.join(".claude")));
                let co = codex::scan_codex_rollouts(&home.join(".codex"));
                (cl.join().unwrap(), co)
            });
            println!(
                "run={} ms={} claude30={} codex30={}",
                i + 1,
                t.elapsed().as_millis(),
                cl.month_tokens,
                co.month_tokens
            );
        }
    }
}

#[test]
#[ignore = "live installed providers, read-only quota and activity checks"]
fn office_connection_test() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let settings = AppSettings {
            show_service_api: false,
            ..AppSettings::default()
        };
        let dashboard = fetch_dashboard(
            &build_http_client(),
            &ProviderCache::default(),
            &settings,
            false,
            None,
        )
        .await;
        for item in dashboard.providers {
            println!(
                "SIGNAL {} {} {} {} {}",
                item.id,
                item.status,
                item.source,
                item.windows.len(),
                item.windows
                    .iter()
                    .filter(|w| w
                        .resets_at
                        .as_ref()
                        .is_none_or(|t| chrono::DateTime::parse_from_rfc3339(t)
                            .is_ok_and(|v| v > Utc::now())))
                    .count()
            );
        }
        let active = activity::scan_all_live_activities(
            &settings.enabled_providers,
            &mut crate::desk::Batch::default(),
        );
        for act in active.values() {
            println!(
                "TASK {} {} {} teams={}",
                act.provider_id,
                act.state,
                act.sessions.len(),
                act.sessions
                    .iter()
                    .filter(|s| s.session_name.starts_with("협업 "))
                    .count()
            );
        }
    });
}

fn renew_due(id: &'static str) -> bool {
    static LAST: std::sync::LazyLock<Mutex<HashMap<&'static str, Instant>>> =
        std::sync::LazyLock::new(Default::default);
    let Ok(mut last) = LAST.lock() else {
        return false;
    };
    if last
        .get(id)
        .is_some_and(|at| at.elapsed() < Duration::from_secs(900))
    {
        return false;
    }
    last.insert(id, Instant::now());
    true
}
