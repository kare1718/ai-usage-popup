//! Public announcements only. Never include local account, project or session data.
use crate::AppState;
use serde::Serialize;
use std::time::Duration;

const SOURCES: [(&str, &str, &str); 6] = [
    (
        "claude",
        "https://support.claude.com/en/?q=usage%20promotion",
        "https://support.claude.com/en/articles/",
    ),
    (
        "codex",
        "https://help.openai.com/en/?q=usage%20reset",
        "https://help.openai.com/en/articles/",
    ),
    (
        "antigravity",
        "https://antigravity.google/sitemap.xml",
        "https://antigravity.google/blog/",
    ),
    (
        "gemini",
        "https://blog.google/technology/ai/rss/",
        "https://blog.google/",
    ),
    (
        "grok",
        "https://x.ai/sitemap.xml",
        "https://spacexsi.com/news/",
    ),
    (
        "copilot",
        "https://github.blog/changelog/feed/",
        "https://blog.github.com/changelog/",
    ),
];

#[derive(Serialize, Clone)]
struct Post {
    provider: String,
    url: String,
    title: String,
}
#[derive(Serialize)]
pub struct Report {
    checked: Vec<String>,
    posts: Vec<Post>,
}

fn scan(source: (&str, &str, &str), body: &str) -> Option<Vec<Post>> {
    let (id, _, prefix) = source;
    let articles = prefix.ends_with("/articles/");
    let (start, end) = if articles {
        ("href=\"/en/articles/", "\"")
    } else if body.contains("<loc>") {
        ("<loc>", "</loc>")
    } else {
        ("<link>", "</link>")
    };
    let mut count = 0;
    let mut posts = Vec::new();
    for tag in body.split(start).skip(1) {
        let Some((part, _)) = tag.split_once(end) else {
            continue;
        };
        let Some(slug) = (if articles {
            Some(part)
        } else {
            part.strip_prefix(prefix)
        }) else {
            continue;
        };
        count += 1;
        if slug.len() > 200
            || !slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b))
        {
            continue;
        }
        let label = slug.trim_end_matches('/').rsplit('/').next()?;
        let offer = [
            "limit-reset",
            "usage-reset",
            "reset-in-codex",
            "resets-work-in-codex",
            "resets-in-work",
            "usage-promotion",
            "double-usage",
            "bonus-credits",
            "free-credits",
            "extra-credits",
            "2x-usage",
            "double-rate-limits",
            "limit-increase",
            "increased-limits",
            "higher-usage",
            "quota-reset",
            "bonus-usage",
            "usage-boost",
            "usage-offer",
            "2x-limits",
            "limits-promotion",
            "rate-limit-boost",
            "launch-offer",
        ]
        .iter()
        .any(|t| label.contains(t));
        if !offer
            || (id == "copilot" && !label.contains("copilot"))
            || (id == "gemini" && !label.contains("gemini"))
            || (id == "codex" && !label.contains("codex") && !label.contains("chatgpt"))
        {
            continue;
        }
        let url = format!("{prefix}{slug}");
        if posts.iter().any(|p: &Post| p.url == url) {
            continue;
        }
        let title = match label {
            l if l.starts_with("19096155-") => "Claude 연말 사용량 2배 혜택과 리셋권".to_string(),
            l if l.starts_with("20001498-") => "Codex 보관 리셋권 사용 조건".to_string(),
            l if l.starts_with("20001596-") => "Codex 자동 초기화와 보관 리셋권의 차이".to_string(),
            l if l.starts_with("17007452-") => "Claude 리셋권 종류와 사용 방법".to_string(),
            _ => label
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
                .replace('-', " "),
        };
        posts.push(Post {
            provider: id.into(),
            url,
            title,
        });
        if posts.len() == 4 {
            break;
        }
    }
    (count > 0 || (body.contains("<urlset") && body.contains(prefix))).then_some(posts)
}

#[tauri::command]
pub async fn quota_news(state: tauri::State<'_, AppState>) -> Result<Report, String> {
    let enabled = state
        .settings
        .lock()
        .map_err(|_| "설정을 읽지 못했습니다.")?
        .enabled_providers
        .clone();
    let client = state.client.clone();
    let mut jobs = tokio::task::JoinSet::new();
    for source in SOURCES {
        if !enabled.includes(source.0) {
            continue;
        }
        let client = client.clone();
        jobs.spawn(async move {
            let mut res = client
                .get(source.1)
                .header("User-Agent", "KanginOffice/1.0 (public announcements)")
                .timeout(Duration::from_secs(9))
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?;
            let mut buf = Vec::new();
            while let Some(bytes) = res.chunk().await.ok()? {
                if buf.len() + bytes.len() > 2_000_000 {
                    return None;
                }
                buf.extend_from_slice(&bytes);
            }
            Some((source.0, scan(source, &String::from_utf8_lossy(&buf))?))
        });
    }
    let mut report = Report {
        checked: vec![],
        posts: vec![],
    };
    while let Some(result) = jobs.join_next().await {
        if let Ok(Some((id, rows))) = result {
            report.checked.push(id.into());
            report.posts.extend(rows);
        }
    }
    report
        .posts
        .sort_by_key(|p| SOURCES.iter().position(|s| s.0 == p.provider));
    Ok(report)
}

fn public_target(url: &str) -> bool {
    url == "https://claude.ai/settings/usage"
        || url == "https://chatgpt.com/codex/settings/usage"
        || SOURCES.iter().any(|(_, _, prefix)| {
            url.strip_prefix(prefix).is_some_and(|slug| {
                !slug.is_empty()
                    && slug.len() <= 200
                    && slug
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b))
            })
        })
}
#[tauri::command]
pub fn open_quota_notice(url: String) -> Result<(), String> {
    if !public_target(&url) {
        return Err("공식 공지 주소를 확인할 수 없습니다.".into());
    }
    crate::desk::open(&url)
}

#[test]
fn only_quota_articles_on_provider_sites() {
    let hits=scan(SOURCES[0],r#"<a href="/en/articles/19-usage-promotion">x</a><a href="/en/articles/15-password-reset"></a>"#).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(public_target(&hits[0].url));
    assert!(!public_target(
        "https://support.claude.com.invalid/en/articles/19-usage-promotion"
    ));
    assert!(!public_target(
        "https://support.claude.com/en/articles/../abc"
    ));
    assert!(scan(SOURCES[2], "<html>Access denied</html>").is_none());
}
