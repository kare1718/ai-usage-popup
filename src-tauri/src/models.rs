use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_docked_edge() -> String {
    "right".to_string()
}

fn default_display_mode() -> String {
    "used".to_string()
}

fn default_character_motion() -> String {
    "system".into()
}

fn default_font_size() -> String {
    "normal".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub label: String,
    pub used_percent: f64,
    pub resets_at: Option<String>,
    pub window_minutes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsage {
    pub id: String,
    pub name: String,
    /// ok | local_only | expired | not_configured | rate_limited | error
    pub status: String,
    pub source: String,
    pub plan: Option<String>,
    pub windows: Vec<QuotaWindow>,
    pub today_tokens: u64,
    pub today_cost_usd: Option<f64>,
    pub today_requests: u64,
    #[serde(default)]
    pub week_tokens: u64,
    #[serde(default)]
    pub week_cost_usd: Option<f64>,
    pub month_tokens: u64,
    pub month_cost_usd: Option<f64>,
    pub detail: Option<String>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostBreakdownItem {
    pub label: String,
    pub calls: Option<u64>,
    pub cost_usd: f64,
    pub cost_krw: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceApiUsage {
    pub configured: bool,
    /// none | custom_server | provider_admin
    pub mode: String,
    /// ok | not_configured | error
    pub status: String,
    pub period_label: String,
    pub total_calls: Option<u64>,
    pub total_tokens: Option<u64>,
    pub total_cost_usd: f64,
    pub total_cost_krw: i64,
    pub fx_rate: f64,
    pub breakdown: Vec<CostBreakdownItem>,
    pub detail: Option<String>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDashboard {
    pub providers: Vec<ProviderUsage>,
    pub service_api: ServiceApiUsage,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnabledProviders {
    #[serde(default = "default_true")]
    pub claude: bool,
    #[serde(default = "default_true")]
    pub codex: bool,
    #[serde(default = "default_true")]
    pub antigravity: bool,
    #[serde(default = "default_true")]
    pub gemini: bool,
    #[serde(default = "default_true")]
    pub grok: bool,
    #[serde(default = "default_true")]
    pub copilot: bool,
}

impl EnabledProviders {
    pub fn includes(&self, id: &str) -> bool {
        match id {
            "claude" => self.claude,
            "codex" => self.codex,
            "antigravity" => self.antigravity,
            "gemini" => self.gemini,
            "grok" => self.grok,
            "copilot" => self.copilot,
            _ => false,
        }
    }
}

impl Default for EnabledProviders {
    fn default() -> Self {
        Self {
            claude: true,
            codex: true,
            antigravity: true,
            gemini: true,
            grok: true,
            copilot: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceApiConfig {
    /// none | custom_server | provider_admin
    pub mode: String,
    pub custom_server_url: String,
    /// 1d | 7d | 30d
    pub custom_server_period: String,
    /// Authorization | Cookie | X-API-Key
    pub custom_auth_header_name: String,
    /// Flags computed from OS keyring (secrets are never sent to frontend)
    #[serde(default)]
    pub has_custom_auth_secret: bool,
    #[serde(default)]
    pub has_anthropic_admin_key: bool,
    #[serde(default)]
    pub has_openai_admin_key: bool,
}

impl Default for ServiceApiConfig {
    fn default() -> Self {
        Self {
            mode: "none".to_string(),
            custom_server_url: String::new(),
            custom_server_period: "30d".to_string(),
            custom_auth_header_name: "Authorization".to_string(),
            has_custom_auth_secret: false,
            has_anthropic_admin_key: false,
            has_openai_admin_key: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionActivity {
    /// Stable session key: "<provider_id>:<session_id>"
    pub id: String,
    /// working | done
    pub state: String,
    pub project: Option<String>,
    /// Official session name / title (세션명)
    pub session_name: String,
    pub updated_at: String,
    /// Unique marker for completed turn deduplication
    #[serde(default)]
    pub completion_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderActivity {
    pub provider_id: String,
    /// working | done
    pub state: String,
    pub sessions: Vec<SessionActivity>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCompletedEvent {
    pub provider_id: String,
    pub provider_name: String,
    pub project: Option<String>,
    pub session_name: String,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub always_on_top: bool,
    pub opacity: f64,
    pub compact_mode: bool,
    pub poll_interval_sec: u64,
    pub warn_threshold: f64,
    pub critical_threshold: f64,
    pub notifications_enabled: bool,
    pub autostart: bool,
    pub shortcut: String,
    pub fx_rate: f64,
    pub show_service_api: bool,
    #[serde(default = "default_true")]
    pub snap_to_edges: bool,
    #[serde(default)]
    pub edge_auto_hide: bool,
    #[serde(default = "default_docked_edge")]
    pub docked_edge: String,
    /// used | remaining
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    /// normal | large
    #[serde(default = "default_font_size")]
    pub font_size: String,
    #[serde(default = "default_true")]
    pub show_mascots: bool,
    #[serde(default = "default_character_motion")]
    pub character_motion: String,
    #[serde(default)]
    pub nicknames: std::collections::BTreeMap<String, String>,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_true")]
    pub auto_reconnect: bool,
    #[serde(default = "default_true")]
    pub show_live_activity: bool,
    #[serde(default = "default_true")]
    pub show_system_monitor: bool,
    #[serde(default = "default_true")]
    pub notify_task_complete: bool,
    #[serde(default = "default_true")]
    pub notification_titles: bool,
    #[serde(default)]
    pub hide_unconfigured: bool,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default)]
    pub enabled_providers: EnabledProviders,
    #[serde(default)]
    pub service_api_config: ServiceApiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessUsageItem {
    pub key: String,
    pub display_name: String,
    pub raw_name: String,
    pub process_count: u32,
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_percent: f64,
    pub is_ai_assistant: bool,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResourceSnapshot {
    pub cpu_percent: f64,
    pub logical_cores: u32,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub memory_percent: f64,
    pub total_processes: u32,
    pub ai_cpu_percent: f64,
    pub ai_memory_bytes: u64,
    pub top_cpu_processes: Vec<ProcessUsageItem>,
    pub top_mem_processes: Vec<ProcessUsageItem>,
    pub ai_processes: Vec<ProcessUsageItem>,
    pub sampled_at: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            always_on_top: true,
            opacity: 0.94,
            compact_mode: false,
            poll_interval_sec: 180,
            warn_threshold: 75.0,
            critical_threshold: 90.0,
            notifications_enabled: true,
            autostart: false,
            shortcut: "CommandOrControl+Shift+U".to_string(),
            fx_rate: 1380.0,
            show_service_api: true,
            snap_to_edges: true,
            edge_auto_hide: false,
            docked_edge: "right".to_string(),
            display_mode: "remaining".to_string(),
            font_size: "normal".to_string(),
            show_mascots: true,
            character_motion: default_character_motion(),
            nicknames: Default::default(),
            auto_update: true,
            auto_reconnect: true,
            show_live_activity: true,
            show_system_monitor: true,
            notify_task_complete: true,
            notification_titles: true,
            hide_unconfigured: false,
            window_x: None,
            window_y: None,
            enabled_providers: EnabledProviders::default(),
            service_api_config: ServiceApiConfig::default(),
        }
    }
}

impl AppSettings {
    pub fn assistant_name<'a>(&'a self, id: &str, fallback: &'a str) -> &'a str {
        if let Some(custom) = self
            .nicknames
            .get(id)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            return custom;
        }
        match id {
            "claude" => "클짱이",
            "codex" => "코덱이",
            "antigravity" => "둥실이",
            "gemini" => "젬이",
            "grok" => "그록이",
            "copilot" => "파일이",
            _ => fallback,
        }
    }
}
#[cfg(test)]
mod office_tests {
    use super::*;

    #[test]
    fn animation_choice_survives_reload() {
        for choice in ["on", "off", "system"] {
            let mut settings = AppSettings::default();
            settings.character_motion = choice.into();
            let json = serde_json::to_value(&settings).unwrap();
            assert_eq!(json["characterMotion"], choice);
            let decoded: AppSettings = serde_json::from_value(json).unwrap();
            assert_eq!(decoded.character_motion, choice);
        }
    }

    #[test]
    fn old_profiles_keep_preferences_and_pick_up_names() {
        let mut old = serde_json::to_value(AppSettings::default()).unwrap();
        old.as_object_mut().unwrap().remove("nicknames");
        old.as_object_mut().unwrap().remove("characterMotion");
        old["displayMode"] = serde_json::json!("used");
        let mut settings: AppSettings = serde_json::from_value(old).unwrap();
        assert_eq!(settings.display_mode, "used");
        assert_eq!(settings.character_motion, "system");
        assert_eq!(settings.assistant_name("claude", ""), "클짱이");
        assert_eq!(settings.assistant_name("codex", ""), "코덱이");
        settings.nicknames.insert("codex".into(), "  콩이 ".into());
        let saved = serde_json::to_string(&settings).unwrap();
        let next: AppSettings = serde_json::from_str(&saved).unwrap();
        assert_eq!(next.assistant_name("codex", ""), "콩이");
    }
}
