use serde::{Deserialize, Serialize};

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
    pub month_tokens: u64,
    pub month_cost_usd: Option<f64>,
    pub detail: Option<String>,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostBreakdownItem {
    pub label: String,
    pub calls: u64,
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
    pub total_calls: u64,
    pub total_tokens: u64,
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
    pub claude: bool,
    pub codex: bool,
    pub gemini: bool,
}

impl Default for EnabledProviders {
    fn default() -> Self {
        Self {
            claude: true,
            codex: true,
            gemini: true,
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
    pub enabled_providers: EnabledProviders,
    pub service_api_config: ServiceApiConfig,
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
            enabled_providers: EnabledProviders::default(),
            service_api_config: ServiceApiConfig::default(),
        }
    }
}
