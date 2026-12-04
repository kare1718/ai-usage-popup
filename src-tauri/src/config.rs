use std::fs;
use std::path::PathBuf;

use crate::models::AppSettings;

const SERVICE_NAME: &str = "ai-usage-popup";
pub const SECRET_CUSTOM_AUTH: &str = "custom_server_auth";
pub const SECRET_ANTHROPIC_ADMIN: &str = "anthropic_admin_key";
pub const SECRET_OPENAI_ADMIN: &str = "openai_admin_key";

fn settings_file_path() -> Option<PathBuf> {
    let dir = dirs::config_dir()?.join("ai-usage-popup");
    Some(dir.join("settings.json"))
}

pub fn load_settings() -> AppSettings {
    let mut settings = match settings_file_path().and_then(|p| fs::read_to_string(p).ok()) {
        Some(raw) => serde_json::from_str::<AppSettings>(&raw).unwrap_or_default(),
        None => AppSettings::default(),
    };
    sanitize_settings(&mut settings);
    populate_secret_flags(&mut settings);
    settings
}

pub fn save_settings(settings: &AppSettings) -> Result<AppSettings, String> {
    let mut cleaned = settings.clone();
    sanitize_settings(&mut cleaned);

    // Never persist secret presence flags as ground truth; always derive from OS keyring.
    let mut to_disk = cleaned.clone();
    to_disk.service_api_config.has_custom_auth_secret = false;
    to_disk.service_api_config.has_anthropic_admin_key = false;
    to_disk.service_api_config.has_openai_admin_key = false;

    let path = settings_file_path().ok_or_else(|| "설정 경로를 찾을 수 없습니다.".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("설정 폴더 생성 실패: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&to_disk)
        .map_err(|e| format!("설정 직렬화 실패: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("설정 파일 저장 실패: {e}"))?;

    populate_secret_flags(&mut cleaned);
    Ok(cleaned)
}

fn sanitize_settings(s: &mut AppSettings) {
    s.opacity = s.opacity.clamp(0.60, 1.0);
    s.poll_interval_sec = s.poll_interval_sec.clamp(60, 3600);
    s.warn_threshold = s.warn_threshold.clamp(50.0, 95.0);
    s.critical_threshold = s.critical_threshold.clamp(s.warn_threshold + 5.0, 100.0);
    if !s.fx_rate.is_finite() || s.fx_rate <= 100.0 || s.fx_rate > 10000.0 {
        s.fx_rate = 1380.0;
    }
    if !matches!(
        s.service_api_config.mode.as_str(),
        "none" | "custom_server" | "provider_admin"
    ) {
        s.service_api_config.mode = "none".to_string();
    }
    if !matches!(
        s.service_api_config.custom_server_period.as_str(),
        "1d" | "7d" | "30d"
    ) {
        s.service_api_config.custom_server_period = "30d".to_string();
    }
    if s.service_api_config.custom_auth_header_name.trim().is_empty() {
        s.service_api_config.custom_auth_header_name = "Authorization".to_string();
    }
    if !matches!(s.docked_edge.as_str(), "none" | "left" | "right") {
        s.docked_edge = "none".to_string();
    }
    if !matches!(s.display_mode.as_str(), "used" | "remaining") {
        s.display_mode = "used".to_string();
    }
    if !matches!(s.font_size.as_str(), "normal" | "large") {
        s.font_size = "normal".to_string();
    }
}

pub fn populate_secret_flags(settings: &mut AppSettings) {
    settings.service_api_config.has_custom_auth_secret = get_secret(SECRET_CUSTOM_AUTH).is_some();
    settings.service_api_config.has_anthropic_admin_key =
        get_secret(SECRET_ANTHROPIC_ADMIN).is_some();
    settings.service_api_config.has_openai_admin_key = get_secret(SECRET_OPENAI_ADMIN).is_some();
}

pub fn validate_secret_key(key: &str) -> Result<&'static str, String> {
    match key {
        SECRET_CUSTOM_AUTH => Ok(SECRET_CUSTOM_AUTH),
        SECRET_ANTHROPIC_ADMIN => Ok(SECRET_ANTHROPIC_ADMIN),
        SECRET_OPENAI_ADMIN => Ok(SECRET_OPENAI_ADMIN),
        _ => Err("허용되지 않은 시크릿 키 이름입니다.".to_string()),
    }
}

pub fn set_secret(key: &str, value: &str) -> Result<(), String> {
    let valid_key = validate_secret_key(key)?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return delete_secret(valid_key);
    }
    let entry = keyring::Entry::new(SERVICE_NAME, valid_key)
        .map_err(|e| format!("OS 자격 증명 관리자 초기화 실패: {e}"))?;
    entry
        .set_password(trimmed)
        .map_err(|e| format!("OS 자격 증명 저장 실패: {e}"))
}

pub fn get_secret(key: &str) -> Option<String> {
    let valid_key = validate_secret_key(key).ok()?;
    let entry = keyring::Entry::new(SERVICE_NAME, valid_key).ok()?;
    match entry.get_password() {
        Ok(val) if !val.trim().is_empty() => Some(val),
        _ => None,
    }
}

pub fn delete_secret(key: &str) -> Result<(), String> {
    let valid_key = validate_secret_key(key)?;
    let entry = keyring::Entry::new(SERVICE_NAME, valid_key)
        .map_err(|e| format!("OS 자격 증명 관리자 초기화 실패: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("OS 자격 증명 삭제 실패: {e}")),
    }
}
