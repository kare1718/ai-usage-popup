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

fn read_settings(path: &std::path::Path) -> Option<AppSettings> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}
fn read_with_backup(path: &std::path::Path) -> Option<AppSettings> {
    read_settings(path).or_else(|| read_settings(&path.with_extension("bak")))
}
pub fn load_settings() -> AppSettings {
    let mut settings = settings_file_path()
        .as_deref()
        .and_then(read_with_backup)
        .unwrap_or_default();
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
    let json =
        serde_json::to_string_pretty(&to_disk).map_err(|e| format!("설정 직렬화 실패: {e}"))?;
    atomic_save(&path, &json).map_err(|e| format!("설정 파일 저장 실패: {e}"))?;

    populate_secret_flags(&mut cleaned);
    Ok(cleaned)
}

fn atomic_save(path: &std::path::Path, json: &str) -> std::io::Result<()> {
    atomic_save_if_valid(path, json, read_settings(path).is_some())
}
pub(crate) fn atomic_save_if_valid(
    path: &std::path::Path,
    json: &str,
    valid: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = path.with_extension("json.tmp");
    {
        let mut out = fs::File::create(&tmp)?;
        out.write_all(json.as_bytes())?;
        out.sync_all()?;
    }
    if valid {
        let backup = path.with_extension("bak.tmp");
        fs::copy(path, &backup)?;
        fs::rename(backup, path.with_extension("bak"))?;
    }
    fs::rename(tmp, path)
}

pub fn server_url(cfg: &crate::models::ServiceApiConfig) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(cfg.custom_server_url.trim())
        .map_err(|_| "리포트 주소를 확인해 주세요.")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err("인증 정보가 없는 HTTPS 리포트 주소를 입력하세요.".into());
    }
    if !matches!(
        cfg.custom_auth_header_name.as_str(),
        "Authorization" | "Cookie" | "X-API-Key"
    ) {
        return Err("인증 헤더를 다시 선택해 주세요.".into());
    }
    Ok(url)
}

pub fn wrap_server_secret(
    cfg: &crate::models::ServiceApiConfig,
    value: &str,
) -> Result<String, String> {
    let url = server_url(cfg)?;
    Ok(serde_json::json!({"endpoint":url.as_str(),"header":cfg.custom_auth_header_name,"value":value.trim()}).to_string())
}
fn matching_secret(cfg: &crate::models::ServiceApiConfig, raw: &str) -> Option<String> {
    let credential: serde_json::Value = serde_json::from_str(raw).ok()?;
    if credential["endpoint"] != server_url(cfg).ok()?.as_str()
        || credential["header"] != cfg.custom_auth_header_name
    {
        return None;
    }
    credential["value"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
pub fn server_secret(cfg: &crate::models::ServiceApiConfig) -> Option<String> {
    matching_secret(cfg, &get_secret(SECRET_CUSTOM_AUTH)?)
}
fn sanitize_settings(s: &mut AppSettings) {
    if !matches!(s.character_motion.as_str(), "system" | "on" | "off") {
        s.character_motion = "system".into();
    }
    s.nicknames.retain(|id, name| {
        *name = name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(6)
            .collect();
        matches!(
            id.as_str(),
            "claude" | "codex" | "antigravity" | "gemini" | "grok" | "copilot"
        ) && !name.is_empty()
    });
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
    if s.service_api_config
        .custom_auth_header_name
        .trim()
        .is_empty()
    {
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
    settings.service_api_config.has_custom_auth_secret =
        server_secret(&settings.service_api_config).is_some();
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

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn only_original_https_endpoint_matches() {
        let mut cfg = crate::models::ServiceApiConfig::default();
        cfg.custom_server_url = "http://example.invalid/test".into();
        assert!(server_url(&cfg).is_err());
        cfg.custom_server_url = "https://example.invalid/one".into();
        let encoded = wrap_server_secret(&cfg, "sample").unwrap();
        assert_eq!(matching_secret(&cfg, &encoded).as_deref(), Some("sample"));
        cfg.custom_server_url = "https://example.invalid/two".into();
        assert_eq!(matching_secret(&cfg, &encoded), None);
        assert_eq!(matching_secret(&cfg, "old"), None);
    }
    #[test]
    fn corrupt_file_does_not_replace_valid_backup() {
        let path = std::env::temp_dir().join(format!(
            "office-cfg-{}.json",
            chrono::Utc::now().timestamp_micros()
        ));
        let mut a = AppSettings::default();
        a.poll_interval_sec = 120;
        let first = serde_json::to_string(&a).unwrap();
        atomic_save(&path, &first).unwrap();
        a.poll_interval_sec = 600;
        let next = serde_json::to_string(&a).unwrap();
        atomic_save(&path, &next).unwrap();
        fs::write(&path, "{").unwrap();
        assert_eq!(read_with_backup(&path).unwrap().poll_interval_sec, 120);
        atomic_save(&path, &next).unwrap();
        assert_eq!(
            read_settings(&path.with_extension("bak"))
                .unwrap()
                .poll_interval_sec,
            120
        );
        fs::remove_file(path.with_extension("bak")).unwrap();
        fs::remove_file(path).unwrap();
    }
}
