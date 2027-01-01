import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bell, ChevronDown, ExternalLink, RefreshCw } from "lucide-react";
import type { AppSettings } from "../types";
import { isTauriRuntime } from "../api/tauri";
import { nickname } from "../utils/office";

type Item = { provider: string; url: string; title: string };
type Report = { checked: string[]; posts: Item[]; at: number; scope: string };
const holiday =
  "https://support.claude.com/en/articles/19096155-holiday-2026-usage-promotion";
const hours = 6 * 60 * 60 * 1000;
const cacheKey = "office.news.v1";
function cached(): Report | null {
  try {
    return JSON.parse(localStorage.getItem(cacheKey) || "null");
  } catch {
    return null;
  }
}
export function QuotaLink({
  url,
  children,
}: {
  url: string;
  children: React.ReactNode;
}) {
  const [fail, setFail] = useState(false);
  return (
    <>
      <button
        className="notice-link"
        onClick={() => {
          if (!isTauriRuntime()) {
            setFail(true);
            return;
          }
          void invoke("open_quota_notice", { url }).catch(() => setFail(true));
        }}
      >
        {children}
        <ExternalLink size={12} />
      </button>
      {fail && (
        <small style={{ userSelect: "text", overflowWrap: "anywhere" }}>
          {url}
        </small>
      )}
    </>
  );
}
export function QuotaNews({
  settings,
  now,
}: {
  settings: AppSettings;
  now: number;
}) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<Report | null>(cached);
  const [error, setError] = useState(false);
  const active = useRef(false);
  const enabled = Object.keys(settings.enabledProviders).filter(
    (k) =>
      settings.enabledProviders[k as keyof AppSettings["enabledProviders"]],
  );
  const key = enabled.join(",");
  async function check(manual = false) {
    if (!isTauriRuntime() || active.current || !enabled.length) return;
    const prior = cached();
    if (
      !manual &&
      prior &&
      Date.now() - prior.at >= 0 &&
      Date.now() - prior.at < hours &&
      prior.scope === key
    ) {
      setReport(prior);
      return;
    }
    active.current = true;
    setBusy(true);
    try {
      const result = await invoke<Report>("quota_news");
      if (!result.checked.length) throw Error();
      const found = { ...result, at: Date.now(), scope: key };
      setReport(found);
      setError(false);
      try {
        localStorage.setItem(cacheKey, JSON.stringify(found));
      } catch {}
    } catch {
      setError(true);
    } finally {
      setBusy(false);
      active.current = false;
    }
  }
  useEffect(() => {
    void check();
    const t = setInterval(() => void check(), hours);
    return () => clearInterval(t);
  }, [key]);
  const posts = (report?.posts || []).filter((p) =>
    enabled.includes(p.provider),
  );
  const promo =
    enabled.includes("claude") &&
    now >= Date.parse("2026-12-21T19:00:00Z") &&
    now < Date.parse("2027-01-04T00:00:00Z");
  if (!enabled.length) return null;
  const others = posts.filter((p) => !p.url.includes("19096155-"));
  const count =
    report?.checked.filter((id) => enabled.includes(id)).length ?? 0;
  return (
    <section className="quota-news">
      <button aria-expanded={open} onClick={() => setOpen(!open)}>
        <Bell size={14} />
        <strong>한도 소식</strong>
        <span>
          {promo
            ? "Claude 2배 · 1월 4일 오전 9시까지"
            : busy
              ? "공식 공지 확인 중"
              : error
                ? "조회 실패 · 다시 확인"
                : others.length
                  ? "리셋·혜택 관련 글 " + others.length + "건"
                  : "리셋권·초기화 공지 확인"}
        </span>
        <ChevronDown size={13} />
      </button>
      {open && (
        <div className="news-body">
          {promo && (
            <div className="news-special">
              <QuotaLink url={holiday}>Claude 연말 혜택</QuotaLink>
              <p>
                대상 계정은 한국 시간 1월 4일 오전 9시까지 사용량이 절반만
                차감됩니다. 별도 리셋권은 12월 25일 오후 4시 59분에
                만료됐습니다.
              </p>
            </div>
          )}
          <small>
            공식 공지와 도움말입니다. 내 리셋권 수와 기한은 계정에서 확인하세요.
          </small>
          <div className="news-accounts">
            {enabled.includes("claude") && (
              <QuotaLink url="https://claude.ai/settings/usage">
                Claude 사용량
              </QuotaLink>
            )}
            {enabled.includes("codex") && (
              <QuotaLink url="https://chatgpt.com/codex/settings/usage">
                Codex 사용량
              </QuotaLink>
            )}
          </div>
          {others.map((p) => (
            <QuotaLink key={p.url} url={p.url}>
              {nickname(p.provider, settings)} · {p.title}
            </QuotaLink>
          ))}
          {error ? (
            <p>인터넷 조회 실패{report ? " · 직전 결과를 표시합니다." : ""}</p>
          ) : null}
          <div className="news-status">
            <small>
              {report
                ? new Date(report.at).toLocaleString("ko-KR", {
                    month: "numeric",
                    day: "numeric",
                    hour: "2-digit",
                    minute: "2-digit",
                  }) +
                  " · " +
                  count +
                  "/" +
                  enabled.length +
                  "곳 확인"
                : "공식 공지 6시간마다 확인"}
            </small>
            <button
              className="text-action"
              disabled={busy}
              onClick={() => void check(true)}
            >
              <RefreshCw size={12} className={busy ? "spin" : ""} />
              {busy ? "조회 중" : "다시 확인"}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
