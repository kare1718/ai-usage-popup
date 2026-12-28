use chrono::{Duration, Utc};
use serde_json::Value;

use crate::config::{
    get_secret, server_secret, server_url, SECRET_ANTHROPIC_ADMIN, SECRET_OPENAI_ADMIN,
};
use crate::models::{AppSettings, CostBreakdownItem, ServiceApiUsage};
use crate::providers::now_iso;

pub fn unconfigured_snapshot(settings: &AppSettings) -> ServiceApiUsage {
    ServiceApiUsage {
        configured: false,
        mode: settings.service_api_config.mode.clone(),
        status: "not_configured".to_string(),
        period_label: period_to_korean(&settings.service_api_config.custom_server_period),
        total_calls: None,
        total_tokens: None,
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
        "1d" => "최근 24시간".to_string(),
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

async fn fetch_custom_server(_client: &reqwest::Client, settings: &AppSettings) -> ServiceApiUsage {
    let cfg = &settings.service_api_config;
    let mut url = match server_url(cfg) {
        Ok(url) => url,
        Err(e) => return error_snapshot("custom_server", settings, e),
    };
    let query: Vec<_> = url
        .query_pairs()
        .filter(|(k, _)| k != "period")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.query_pairs_mut()
        .clear()
        .extend_pairs(query)
        .append_pair("period", &cfg.custom_server_period);
    // No cross-site redirects of private report headers.
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return error_snapshot("custom_server", settings, "연결 준비 실패".into());
    };
    let mut req = client.get(url).header("Accept", "application/json");
    if let Some(secret) = server_secret(cfg) {
        let header_name = cfg.custom_auth_header_name.trim();
        let header_val =
            if header_name.eq_ignore_ascii_case("authorization") && !secret.contains(' ') {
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
        Err(_) => error_snapshot(
            "custom_server",
            settings,
            "리포트에 연결할 수 없습니다.".into(),
        ),
    }
}

fn amount(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|v| v.is_finite())
}
fn read_cost(value: &Value, usd: &str, krw: &str, fx: f64) -> Option<(f64, i64)> {
    let dollars = amount(&value[usd]);
    let won = amount(&value[krw]);
    let dollars = dollars.or_else(|| won.map(|x| x / fx))?;
    Some((dollars, won.unwrap_or(dollars * fx).round() as i64))
}

pub fn parse_custom_server_overview(json: &Value, settings: &AppSettings) -> ServiceApiUsage {
    let error = |text: &str| error_snapshot("custom_server", settings, text.into());
    if json["ok"] == false
        || json["success"] == false
        || (!json["error"].is_null() && json["error"] != false)
    {
        return error("서버가 비용 조회에 실패했습니다.");
    }
    let fx_rate = amount(&json["fxRate"])
        .filter(|v| *v > 100. && *v <= 10000.)
        .unwrap_or(settings.fx_rate);
    let summary = json.get("summary").unwrap_or(json);
    let Some((total_cost_usd, total_cost_krw)) =
        read_cost(summary, "totalAiCostUsd", "totalAiCostKrw", fx_rate)
            .or_else(|| read_cost(summary, "totalCostUsd", "totalCostKrw", fx_rate))
    else {
        return error("응답에 유효한 총비용이 없습니다. 리포트 형식을 확인해 주세요.");
    };
    let total_calls = summary["totalAiCalls"]
        .as_u64()
        .or_else(|| summary["totalCalls"].as_u64());
    let total_tokens = summary["totalTokens"].as_u64().or_else(|| {
        summary["totalAiTokensIn"]
            .as_u64()?
            .checked_add(summary["totalAiTokensOut"].as_u64()?)
    });
    let period = &settings.service_api_config.custom_server_period;
    if json["period"].as_str().is_some_and(|v| v != period) {
        return error("요청한 기간과 응답 기간이 다릅니다.");
    }
    let mut breakdown = Vec::new();
    let mut incomplete = false;
    if let Some(rows) = json
        .get("byPurpose")
        .or_else(|| json.get("breakdown"))
        .and_then(Value::as_array)
    {
        for row in rows {
            let Some((cost_usd, cost_krw)) = read_cost(row, "cost_usd", "cost_krw", fx_rate)
                .or_else(|| read_cost(row, "costUsd", "costKrw", fx_rate))
            else {
                incomplete = true;
                continue;
            };
            let label = ["purpose", "label", "provider"]
                .iter()
                .find_map(|k| row[*k].as_str())
                .unwrap_or("기타")
                .to_string();
            breakdown.push(CostBreakdownItem {
                label,
                calls: row["calls"].as_u64(),
                cost_usd,
                cost_krw,
            });
        }
    }
    breakdown.sort_by(|a, b| b.cost_usd.total_cmp(&a.cost_usd));
    let many = breakdown.len() > 5;
    let original_sum: f64 = breakdown.iter().map(|row| row.cost_usd).sum();
    incomplete |= original_sum > total_cost_usd + 0.01;
    if many || (!breakdown.is_empty() && total_cost_usd > original_sum + 0.01) {
        let rest = breakdown.split_off(breakdown.len().min(5));
        let sum: f64 = breakdown.iter().map(|x| x.cost_usd).sum();
        let krw: i64 = breakdown.iter().map(|x| x.cost_krw).sum();
        let calls = total_calls.and_then(|total| {
            total.checked_sub(
                breakdown
                    .iter()
                    .try_fold(0u64, |n, r| n.checked_add(r.calls?))?,
            )
        });
        breakdown.push(CostBreakdownItem {
            label: "기타".into(),
            calls,
            cost_usd: if incomplete {
                rest.iter().map(|r| r.cost_usd).sum()
            } else {
                total_cost_usd - sum
            },
            cost_krw: if incomplete {
                rest.iter().map(|r| r.cost_krw).sum()
            } else {
                total_cost_krw - krw
            },
        });
    }
    ServiceApiUsage {
        configured: true,
        mode: "custom_server".into(),
        status: if incomplete { "partial" } else { "ok" }.into(),
        period_label: period_to_korean(period),
        total_calls,
        total_tokens,
        total_cost_usd,
        total_cost_krw,
        fx_rate,
        breakdown,
        detail: incomplete.then(|| "일부 항목과 총액을 대조할 수 없습니다.".to_owned()),
        fetched_at: now_iso(),
    }
}

#[derive(Clone, Copy)]
enum Billing {
    Anthropic,
    OpenAi,
}
impl Billing {
    fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic",
            Self::OpenAi => "OpenAI",
        }
    }
    fn page(self, json: &Value) -> Result<(f64, Option<String>), String> {
        let mut usd = 0.;
        for bucket in json["data"].as_array().ok_or("비용 목록 누락")? {
            for row in bucket["results"].as_array().ok_or("비용 결과 누락")? {
                let (v, unit) = match self {
                    Self::Anthropic => (amount(&row["amount"]).map(|x| x / 100.), &row["currency"]),
                    Self::OpenAi => (amount(&row["amount"]["value"]), &row["amount"]["currency"]),
                };
                if unit
                    .as_str()
                    .is_some_and(|x| !x.eq_ignore_ascii_case("usd"))
                {
                    return Err("통화 단위 확인 필요".into());
                }
                usd += v.ok_or("금액 확인 필요")?;
            }
        }
        let next = json["next_page"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if json["has_more"] == true && next.is_none() {
            return Err("다음 페이지 누락".into());
        }
        Ok((usd, next))
    }
    async fn total(
        self,
        client: &reqwest::Client,
        key: &str,
        start: chrono::DateTime<Utc>,
        end: chrono::DateTime<Utc>,
    ) -> Result<f64, String> {
        let mut total = 0.;
        let mut pages = std::collections::HashSet::new();
        let mut page: Option<String> = None;
        loop {
            let mut request = match self {
                Self::Anthropic => client
                    .get("https://api.anthropic.com/v1/organizations/cost_report")
                    .header("x-api-key", key)
                    .header("anthropic-version", "2023-06-01")
                    .query(&[
                        (
                            "starting_at",
                            start.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
                        ),
                        ("ending_at", end.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
                    ]),
                Self::OpenAi => client
                    .get("https://api.openai.com/v1/organization/costs")
                    .bearer_auth(key)
                    .query(&[
                        ("start_time", start.timestamp()),
                        ("end_time", end.timestamp()),
                    ]),
            }
            .query(&[("bucket_width", "1d"), ("limit", "31")]);
            if let Some(ref token) = page {
                request = request.query(&[("page", token)]);
            }
            let response = request.send().await.map_err(|_| "연결 실패")?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status().as_u16()));
            }
            let json = response
                .json::<Value>()
                .await
                .map_err(|_| "응답 형식 오류")?;
            let (subtotal, next) = self.page(&json)?;
            total += subtotal;
            let Some(token) = next else { return Ok(total) };
            if !pages.insert(token.clone()) || pages.len() > 64 {
                return Err("페이지 확인 필요".into());
            }
            page = Some(token);
        }
    }
}

async fn fetch_provider_admin_costs(
    client: &reqwest::Client,
    settings: &AppSettings,
) -> ServiceApiUsage {
    let period = &settings.service_api_config.custom_server_period;
    let end = Utc::now();
    let start = end - Duration::days(period_to_days(period));
    let fx_rate = settings.fx_rate;
    let mut errors = vec![];
    let mut breakdown = vec![];
    for (provider, id) in [
        (Billing::Anthropic, SECRET_ANTHROPIC_ADMIN),
        (Billing::OpenAi, SECRET_OPENAI_ADMIN),
    ] {
        let Some(key) = get_secret(id) else { continue };
        match tokio::time::timeout(
            std::time::Duration::from_secs(25),
            provider.total(client, &key, start, end),
        )
        .await
        {
            Ok(Ok(cost_usd)) => breakdown.push(CostBreakdownItem {
                label: format!("{} API", provider.name()),
                calls: None,
                cost_usd,
                cost_krw: (cost_usd * fx_rate).round() as i64,
            }),
            Ok(Err(msg)) => errors.push(format!("{} · {msg}", provider.name())),
            Err(_) => errors.push(format!("{} · 시간 초과", provider.name())),
        }
    }
    if breakdown.is_empty() {
        if errors.is_empty() {
            let mut u = unconfigured_snapshot(settings);
            u.detail = Some("관리자 키를 연결해 주세요.".into());
            return u;
        }
        return error_snapshot("provider_admin", settings, errors.join(" · "));
    }
    let total_cost_usd: f64 = breakdown.iter().map(|x| x.cost_usd).sum();
    ServiceApiUsage {
        configured: true,
        mode: "provider_admin".into(),
        status: if errors.is_empty() { "ok" } else { "partial" }.into(),
        period_label: period_to_korean(period),
        total_calls: None,
        total_tokens: None,
        total_cost_usd,
        total_cost_krw: (total_cost_usd * fx_rate).round() as i64,
        fx_rate,
        breakdown,
        detail: (!errors.is_empty()).then(|| errors.join(" · ")),
        fetched_at: now_iso(),
    }
}

fn error_snapshot(mode: &str, settings: &AppSettings, detail: String) -> ServiceApiUsage {
    ServiceApiUsage {
        configured: true,
        mode: mode.to_string(),
        status: "error".to_string(),
        period_label: period_to_korean(&settings.service_api_config.custom_server_period),
        total_calls: None,
        total_tokens: None,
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
        assert_eq!(parsed.total_calls, Some(1420));
        assert_eq!(parsed.total_tokens, Some(3_850_000));
        assert_eq!(parsed.total_cost_krw, 33827);
        assert_eq!(parsed.breakdown.len(), 3);
        assert_eq!(parsed.breakdown[0].label, "qna_deep_answer");
    }

    #[test]
    fn sums_provider_admin_costs() {
        let anth = json!({
            "data": [{ "results": [{ "amount": "1250.5" }, { "amount": "249.5" }] }]
        });
        assert!((Billing::Anthropic.page(&anth).unwrap().0 - 15.0).abs() < 0.001);

        let oai = json!({
            "data": [{ "results": [{ "amount": { "value": 8.25, "currency": "usd" } }] }]
        });
        assert!((Billing::OpenAi.page(&oai).unwrap().0 - 8.25).abs() < 0.001);
    }

    #[test]
    fn zero_is_different_from_invalid() {
        let parse = |j| parse_custom_server_overview(&j, &AppSettings::default());
        assert_eq!(parse(json!({"ok":false,"totalCostUsd":0})).status, "error");
        assert_eq!(parse(json!({})).status, "error");
        assert_eq!(parse(json!({"totalCostUsd":0})).status, "ok");
        assert_eq!(parse(json!({"totalCostKrw":0})).total_calls, None);
    }
    #[test]
    fn top_five_then_remainder() {
        let rows: Vec<_> = [1, 1, 1, 1, 1, 100]
            .into_iter()
            .map(|x| json!({"costUsd":x}))
            .collect();
        let r = parse_custom_server_overview(
            &json!({"totalCostUsd":105,"breakdown":rows}),
            &AppSettings::default(),
        );
        assert_eq!(r.breakdown[0].cost_usd, 100.);
        assert_eq!(r.breakdown.last().unwrap().label, "기타");
        assert_eq!(r.breakdown.iter().map(|x| x.cost_usd).sum::<f64>(), 105.);
    }
    #[test]
    fn require_all_billing_pages() {
        let b = Billing::Anthropic;
        assert!(b.page(&json!({"data":[],"has_more":true})).is_err());
        assert_eq!(
            b.page(&json!({"data":[],"has_more":true,"next_page":"page2"}))
                .unwrap()
                .1
                .as_deref(),
            Some("page2")
        );
        assert!(b
            .page(&json!({"data":[{"results":[{"currency":"eur","amount":"10"}]}]}))
            .is_err());
        assert!(b.page(&json!({"error":true})).is_err());
    }
}
