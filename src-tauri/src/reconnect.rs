//! Retry only disconnected providers. No browser launches or interactive logins.
use crate::models::{AppSettings, EnabledProviders, ProviderUsage};
use crate::providers::{self, CachedRemote, ProviderCache};
use crate::AppState;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub fn failed(p: &ProviderUsage) -> bool {
    matches!(
        p.status.as_str(),
        "error" | "expired" | "rate_limited" | "not_configured"
    ) || (p.status == "local_only"
        && !matches!(
            p.source.as_str(),
            "Antigravity 통합" | "Copilot API" | "GitHub CLI"
        ))
}

pub fn retry_delay(failures: u32) -> Duration {
    Duration::from_secs(match failures {
        0 => 0,
        1 => 30,
        2 => 60,
        3 => 120,
        _ => 300,
    })
}

fn due(entry: &CachedRemote, now: Instant, poll: u64) -> bool {
    if let Some(until) = entry.backoff_until {
        return now >= until;
    }
    let age = now.saturating_duration_since(entry.fetched_at);
    if entry.failures > 0 {
        age >= retry_delay(entry.failures)
    } else {
        // WebView timers may be suspended in the tray. Allow the normal poll to run first.
        let grace = poll.max(60).saturating_add(30);
        age >= Duration::from_secs(if entry.provider.source == "agy CLI" {
            grace.max(900)
        } else {
            grace
        })
    }
}

pub fn subset(settings: &mut AppSettings, include: impl Fn(&str) -> bool) -> bool {
    let enabled = |id: &str| settings.enabled_providers.includes(id) && include(id);
    let next = EnabledProviders {
        claude: enabled("claude"),
        codex: enabled("codex"),
        antigravity: enabled("antigravity"),
        gemini: enabled("gemini"),
        grok: enabled("grok"),
        copilot: enabled("copilot"),
    };
    let any =
        next.claude || next.codex || next.antigravity || next.gemini || next.grok || next.copilot;
    settings.enabled_providers = next;
    settings.show_service_api = false;
    any
}

fn pending(cache: &ProviderCache, mut settings: AppSettings, now: Instant) -> Option<AppSettings> {
    if !settings.auto_reconnect {
        return None;
    }
    let entries = cache.entries.lock().ok()?;
    let poll = settings.poll_interval_sec;
    subset(&mut settings, |id| {
        entries.get(id).is_some_and(|e| due(e, now, poll))
    })
    .then_some(settings)
}

pub async fn watch(app: AppHandle) {
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let state = app.state::<AppState>();
        let Ok(_guard) = state.usage_gate.try_lock() else {
            continue;
        };
        let Some(settings) = state
            .settings
            .lock()
            .ok()
            .and_then(|s| pending(&state.cache, s.clone(), Instant::now()))
        else {
            continue;
        };
        let result =
            providers::fetch_dashboard(&state.client, &state.cache, &settings, false, None).await;
        let Ok(current) = state.settings.lock().map(|s| s.clone()) else {
            continue;
        };
        if !current.auto_reconnect {
            continue;
        }
        for p in &result.providers {
            if current.enabled_providers.includes(&p.id) {
                let _ = app.emit("connection:updated", p);
            }
        }
        crate::check_and_notify_thresholds(&app, &state, &current, &result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn signal(id: &str, status: &str) -> ProviderUsage {
        serde_json::from_value(serde_json::json!({
            "id":id,"status":status,"source":"Grok CLI API","name":"example",
            "windows":[],"todayTokens":0,"todayRequests":0,"weekTokens":0,
            "monthTokens":0,"fetchedAt":"2027-01-01T00:00:00Z"
        }))
        .unwrap()
    }
    #[test]
    fn recovery_respects_preferences_backoff_and_success() {
        let cache = ProviderCache::default();
        let mut settings = AppSettings::default();
        assert!(settings.auto_reconnect);
        let due_at = |s: &AppSettings, secs| {
            pending(
                &cache,
                s.clone(),
                Instant::now() + Duration::from_secs(secs),
            )
        };
        cache.put("grok", signal("grok", "expired"), None);
        cache.put("codex", signal("codex", "ok"), None);
        assert!(due_at(&settings, 29).is_none());
        let target = due_at(&settings, 31).unwrap();
        assert!(target.enabled_providers.grok);
        assert!(!target.enabled_providers.codex && !target.show_service_api);
        settings.enabled_providers.grok = false;
        assert!(due_at(&settings, 31).is_none());
        settings.enabled_providers.grok = true;
        settings.auto_reconnect = false;
        assert!(due_at(&settings, 1200).is_none());
        settings.auto_reconnect = true;
        cache.put("grok", signal("grok", "error"), None);
        assert!(due_at(&settings, 58).is_none());
        assert!(due_at(&settings, 61).is_some());
        cache.put("grok", signal("grok", "rate_limited"), Some(600));
        assert!(!due_at(&settings, 599).unwrap().enabled_providers.grok);
        assert!(due_at(&settings, 601).unwrap().enabled_providers.grok);
        cache.put("grok", signal("grok", "ok"), None);
        assert!(due_at(&settings, 121).is_none());
        cache.put("grok", signal("grok", "error"), None);
        assert!(due_at(&settings, 31).is_some());
        assert!(due_at(&settings, 220).unwrap().enabled_providers.codex);
    }
}
