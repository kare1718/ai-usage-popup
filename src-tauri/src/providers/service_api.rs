use chrono::{Duration, Utc};
use serde_json::Value;

use crate::config::{
    get_secret, SECRET_ANTHROPIC_ADMIN, SECRET_CUSTOM_AUTH, SECRET_OPENAI_ADMIN,
};
use crate::models::{AppSettings, CostBreakdownItem, ServiceApiUsage};
use crate::providers::now_iso;

pub fn unconfigured_snapshot(settings: &AppSettings) -> ServiceApiUsage {
    ServiceApiUsage {
        configured: false,
        mode: settings.service_api_config.mode.clone(),
        status: "not_configured".to_string(),
        period_label: period_to_korean(&settings.service_api_config.custom_server_period),
        total_calls: 0,
        total_tokens: 0,
        total_cost_usd: 0.0,
        total_cost_krw: 0,
        fx_rate: settings.fx_rate,
        breakdown: vec![],
        detail: Some("설정에서 서버 또는 Admin API 키를 연결할 수 있습니다.".to_string()),
        fetched_at: now_iso(),
    }
}

fn period_to_korean(period: &str) -> String {
    match period {
        "1d" => "오늘(24h)".to_string(),
        "7d" => "최근 7일".to_string(),
        _ => "최근 30일".to_string(),
    }
}

fn period_to_days(period: &str) -> i64 {
    match period {
        "1d" => 1,
        "7d" => 7,
        _ => 30,
    }
}

pub async fn fetch_service_api_usage(
    client: &reqwest::Client,
    settings: &AppSettings,
) -> ServiceApiUsage {
    match settings.service_api_config.mode.as_str() {
        "custom_server" => fetch_custom_server(client, settings).await,
        "provider_admin" => fetch_provider_admin_costs(client, settings).await,
        _ => unconfigured_snapshot(settings),
    }
}

async fn fetch_custom_server(
    client: &reqwest::Client,
    settings: &AppSettings,
) -> ServiceApiUsage {
    let cfg = &settings.service_api_config;
    let raw_url = cfg.custom_server_url.trim();
    if raw_url.is_empty()
        || (!raw_url.starts_with("https://") && !raw_url.starts_with("http://"))
    {
        return ServiceApiUsage {
            configured: false,
            mode: "custom_server".to_string(),
            status: "not_configured".to_string(),
            period_label: period_to_korean(&cfg.custom_server_period),
            total_calls: 0,
            total_tokens: 0,
            total_cost_usd: 0.0,
            total_cost_krw: 0,
            fx_rate: settings.fx_rate,
            breakdown: vec![],
            detail: Some("유효한 http(s) 서버 URL을 입력해 주세요.".to_string()),
            fetched_at: now_iso(),
        };
    }

    let url = if raw_url.contains("period=") {
        raw_url.to_string()
    } else if raw_url.contains('?') {
        format!("{raw_url}&period={}", cfg.custom_server_period)
    } else {
        format!("{raw_url}?period={}", cfg.custom_server_period)
    };

    let mut req = client.get(&url).header("Accept", "application/json");
    if let Some(secret) = get_secret(SECRET_CUSTOM_AUTH) {
        let header_name = cfg.custom_auth_header_name.trim();
        let header_val = if header_name.eq_ignore_ascii_case("authorization")
            && !secret.contains(' ')
        {
            format!("Bearer {secret}")
        } else {
            secret
        };
        req = req.header(header_name, header_val);
    }

    match req.send().await {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(json) => parse_custom_server_overview(&json, settings),
            Err(e) => error_snapshot("custom_server", settings, format!("JSON 파싱 실패: {e}")),
        },
        Ok(r) => {
            let code = r.status().as_u16();
            let msg = if code == 401 || code == 403 {
                format!("인증 실패(HTTP {code}) — 설정에서 인증 토큰/쿠키를 확인하세요.")
            } else {
                format!("서버 오류(HTTP {code})")
            };
            error_snapshot("custom_server", settings, msg)
        }
        Err(e) => error_snapshot("custom_server", settings, format!("연결 실패: {e}")),
    }
}

/// Parses both `academy-manager` `/api/superadmin/usage-report/overview` and generic JSON payloads.
pub fn parse_custom_server_overview(json: &Value, settings: &AppSettings) -> ServiceApiUsage {
    let fx_rate = json
        .get("fxRate")
        .and_then(Value::as_f64)
        .filter(|v| *v > 100.0)
        .unwrap_or(settings.fx_rate);

    let summary = json.get("summary").unwrap_or(json);
    let total_calls = summary
        .get("totalAiCalls")
        .or_else(|| summary.get("totalCalls"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let tokens_in = summary
        .get("totalAiTokensIn")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let tokens_out = summary
        .get("totalAiTokensOut")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let total_tokens = summary
        .get("totalTokens")
        .and_then(Value::as_u64)
        .unwrap_or(tokens_in + tokens_out);

    let total_cost_usd = summary
        .get("totalAiCostUsd")
        .or_else(|| summary.get("totalCostUsd"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);

    let total_cost_krw = summary
        .get("totalAiCostKrw")
        .or_else(|| summary.get("totalCostKrw"))
        .and_then(Value::as_i64)
        .unwrap_or_else(|| (total_cost_usd * fx_rate).round() as i64);

    let mut breakdown = Vec::new();
    if let Some(arr) = json
        .get("byPurpose")
        .or_else(|| json.get("breakdown"))
        .and_then(Value::as_array)
    {
        for item in arr.iter().take(5) {
            let label = item
                .get("purpose")
                .or_else(|| item.get("label"))
                .or_else(|| item.get("provider"))
                .and_then(Value::as_str)
                .unwrap_or("기타")
                .to_string();
            let calls = item.get("calls").and_then(Value::as_u64).unwrap_or(0);
            let cost_usd = item
                .get("cost_usd")
                .or_else(|| item.get("costUsd"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let cost_krw = item
                .get("cost_krw")
                .or_else(|| item.get("costKrw"))
                .and_then(Value::as_i64)
                .unwrap_or_else(|| (cost_usd * fx_rate).round() as i64);
            breakdown.push(CostBreakdownItem {
                label,
                calls,
                cost_usd,
                cost_krw,
            });
        }
    }

    let period_raw = json
        .get("period")
        .and_then(Value::as_str)
        .unwrap_or(&settings.service_api_config.custom_server_period);

    ServiceApiUsage {
        configured: true,
        mode: "custom_server".to_string(),
        status: "ok".to_string(),
        period_label: period_to_korean(period_raw),
        total_calls,
        total_tokens,
        total_cost_usd,
        total_cost_krw,
        fx_rate,
        breakdown,
        detail: None,
        fetched_at: now_iso(),
    }
}

async fn fetch_provider_admin_costs(
    client: &reqwest::Client,
    settings: &AppSettings,
) -> ServiceApiUsage {
    let anth_key = get_secret(SECRET_ANTHROPIC_ADMIN);
    let oai_key = get_secret(SECRET_OPENAI_ADMIN);

    if anth_key.is_none() && oai_key.is_none() {
        return ServiceApiUsage {
            configured: false,
            mode: "provider_admin".to_string(),
            status: "not_configured".to_string(),
            period_label: period_to_korean(&settings.service_api_config.custom_server_period),
            total_calls: 0,
            total_tokens: 0,
            total_cost_usd: 0.0,
            total_cost_krw: 0,
            fx_rate: settings.fx_rate,
            breakdown: vec![],
            detail: Some("Anthropic 또는 OpenAI Admin 키를 설정에 저장해 주세요.".to_string()),
            fetched_at: now_iso(),
        };
    }

    let days = period_to_days(&settings.service_api_config.custom_server_period);
    let now = Utc::now();
    let start = now - Duration::days(days);
    let fx_rate = settings.fx_rate;

    let mut breakdown = Vec::new();
    let mut errors = Vec::new();

    if let Some(key) = anth_key {
        let url = format!(
            "https://api.anthropic.com/v1/organizations/cost_report?starting_at={}&ending_at={}&bucket_width=1d",
            start.format("%Y-%m-%dT%H:%M:%SZ"),
            now.format("%Y-%m-%dT%H:%M:%SZ")
        );
        match client
            .get(&url)
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                if let Ok(json) = r.json::<Value>().await {
                    let usd = sum_anthropic_cost_usd(&json);
                    breakdown.push(CostBreakdownItem {
                        label: "Anthropic API".to_string(),
                        calls: 0,
                        cost_usd: usd,
                        cost_krw: (usd * fx_rate).round() as i64,
                    });
                } else {
                    errors.push("Anthropic 응답 파싱 실패".to_string());
                }
            }
            Ok(r) => errors.push(format!("Anthropic HTTP {}", r.status().as_u16())),
            Err(e) => errors.push(format!("Anthropic 오류: {e}")),
        }
    }

    if let Some(key) = oai_key {
        let url = format!(
            "https://api.openai.com/v1/organization/costs?start_time={}&bucket_width=1d&limit=31",
            start.timestamp()
        );
        match client
            .get(&url)
            .header("Authorization", format!("Bearer {key}"))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                if let Ok(json) = r.json::<Value>().await {
                    let usd = sum_openai_cost_usd(&json);
                    breakdown.push(CostBreakdownItem {
                        label: "OpenAI API".to_string(),
                        calls: 0,
                        cost_usd: usd,
                        cost_krw: (usd * fx_rate).round() as i64,
                    });
                } else {
                    errors.push("OpenAI 응답 파싱 실패".to_string());
                }
            }
            Ok(r) => errors.push(format!("OpenAI HTTP {}", r.status().as_u16())),
            Err(e) => errors.push(format!("OpenAI 오류: {e}")),
        }
    }

    let total_usd: f64 = breakdown.iter().map(|b| b.cost_usd).sum();
    let total_krw = (total_usd * fx_rate).round() as i64;
    let status = if breakdown.is_empty() && !errors.is_empty() {
        "error"
    } else {
        "ok"
    };

    ServiceApiUsage {
        configured: true,
        mode: "provider_admin".to_string(),
        status: status.to_string(),
        period_label: period_to_korean(&settings.service_api_config.custom_server_period),
        total_calls: 0,
        total_tokens: 0,
        total_cost_usd: total_usd,
        total_cost_krw: total_krw,
        fx_rate,
        breakdown,
        detail: if errors.is_empty() {
            None
        } else {
            Some(errors.join(" · "))
        },
        fetched_at: now_iso(),
    }
}

fn sum_anthropic_cost_usd(json: &Value) -> f64 {
    let mut cents_total = 0.0;
    if let Some(buckets) = json.get("data").and_then(Value::as_array) {
        for bucket in buckets {
            if let Some(results) = bucket.get("results").and_then(Value::as_array) {
                for r in results {
                    // Anthropic cost_report returns amount as USD cents string (e.g. "123.45").
                    if let Some(amount_str) = r.get("amount").and_then(Value::as_str) {
                        if let Ok(v) = amount_str.parse::<f64>() {
                            cents_total += v;
                        }
                    } else if let Some(v) = r.get("amount").and_then(Value::as_f64) {
                        cents_total += v;
                    }
                }
            }
        }
    }
    cents_total / 100.0
}

fn sum_openai_cost_usd(json: &Value) -> f64 {
    let mut usd_total = 0.0;
    if let Some(buckets) = json.get("data").and_then(Value::as_array) {
        for bucket in buckets {
            if let Some(results) = bucket.get("results").and_then(Value::as_array) {
                for r in results {
                    if let Some(amount) = r.get("amount") {
                        if let Some(v) = amount.get("value").and_then(Value::as_f64) {
                            usd_total += v;
                        } else if let Some(s) = amount.get("value").and_then(Value::as_str) {
                            if let Ok(v) = s.parse::<f64>() {
                                usd_total += v;
                            }
                        }
                    }
                }
            }
        }
    }
    usd_total
}

fn error_snapshot(mode: &str, settings: &AppSettings, detail: String) -> ServiceApiUsage {
    ServiceApiUsage {
        configured: true,
        mode: mode.to_string(),
        status: "error".to_string(),
        period_label: period_to_korean(&settings.service_api_config.custom_server_period),
        total_calls: 0,
        total_tokens: 0,
        total_cost_usd: 0.0,
        total_cost_krw: 0,
        fx_rate: settings.fx_rate,
        breakdown: vec![],
        detail: Some(detail),
        fetched_at: now_iso(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_academy_manager_overview_shape() {
        let sample = json!({
            "period": "30d",
            "fxRate": 1380,
            "summary": {
                "totalAiCalls": 1420,
                "totalAiTokensIn": 3200000,
                "totalAiTokensOut": 650000,
                "totalAiCostUsd": 24.5123,
                "totalAiCostKrw": 33827
            },
            "byPurpose": [
                { "purpose": "qna_deep_answer", "calls": 510, "cost_usd": 14.2, "cost_krw": 19596 },
                { "purpose": "question_gen", "calls": 320, "cost_usd": 6.1, "cost_krw": 8418 }
            ]
        });
        let settings = AppSettings::default();
        let parsed = parse_custom_server_overview(&sample, &settings);
        assert_eq!(parsed.status, "ok");
        assert_eq!(parsed.total_calls, 1420);
        assert_eq!(parsed.total_tokens, 3_850_000);
        assert_eq!(parsed.total_cost_krw, 33827);
        assert_eq!(parsed.breakdown.len(), 2);
        assert_eq!(parsed.breakdown[0].label, "qna_deep_answer");
    }

    #[test]
    fn sums_provider_admin_costs() {
        let anth = json!({
            "data": [{ "results": [{ "amount": "1250.5" }, { "amount": "249.5" }] }]
        });
        assert!((sum_anthropic_cost_usd(&anth) - 15.0).abs() < 0.001);

        let oai = json!({
            "data": [{ "results": [{ "amount": { "value": 8.25, "currency": "usd" } }] }]
        });
        assert!((sum_openai_cost_usd(&oai) - 8.25).abs() < 0.001);
    }
}
