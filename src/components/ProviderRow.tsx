import { ChevronDown, ChevronRight, AlertTriangle, RefreshCw } from "lucide-react";
import type { ProviderUsage } from "../types";
import {
  formatResetCountdown,
  formatTokens,
  formatUsd,
  getProviderAccent,
  getThresholdTone,
} from "../utils/format";

interface ProviderRowProps {
  provider: ProviderUsage;
  warnThreshold: number;
  criticalThreshold: number;
  expanded: boolean;
  onToggleExpand: () => void;
  onRefreshToken?: (providerId: string) => void;
  refreshingToken?: boolean;
  nowMs: number;
}

function statusBadgeLabel(status: ProviderUsage["status"], source: string): string {
  switch (status) {
    case "ok":
      return source;
    case "local_only":
      return source || "로컬";
    case "expired":
      return "토큰 만료";
    case "rate_limited":
      return "일시 제한";
    case "not_configured":
      return source || "대기 중";
    default:
      return "오류";
  }
}

export function ProviderRow({
  provider,
  warnThreshold,
  criticalThreshold,
  expanded,
  onToggleExpand,
  onRefreshToken,
  refreshingToken = false,
  nowMs,
}: ProviderRowProps) {
  const accent = getProviderAccent(provider.id);
  const isWarningStatus =
    provider.status === "expired" ||
    provider.status === "rate_limited" ||
    provider.status === "error";

  const canRefreshToken =
    Boolean(onRefreshToken) &&
    ((provider.id === "claude" && provider.status === "expired") ||
      (provider.id === "gemini" &&
        (provider.source === "수동 조회" || provider.source === "agy CLI")));

  const actionLabel = provider.id === "claude" ? "갱신" : "조회";
  const actionBusyLabel = provider.id === "claude" ? "갱신 중" : "조회 중";
  const actionTitle =
    provider.id === "claude"
      ? "Claude CLI로 OAuth 토큰을 안전하게 갱신합니다"
      : "공식 agy CLI로 Antigravity 한도를 수동 조회합니다";

  const highestPct =
    provider.windows.length > 0
      ? Math.max(...provider.windows.map((w) => w.usedPercent))
      : null;

  const showTodayTokenLine =
    provider.todayTokens > 0 ||
    provider.todayRequests > 0 ||
    provider.id !== "gemini";

  return (
    <section className="provider-row" aria-label={provider.name}>
      <div className="provider-header-wrap">
        <button
          type="button"
          className="provider-header"
          onClick={onToggleExpand}
          aria-expanded={expanded}
        >
          <div className="provider-title-group">
            <span
              className="provider-dot"
              style={{ backgroundColor: accent }}
              aria-hidden="true"
            />
            <span className="provider-name">{provider.name}</span>
            {provider.plan && <span className="plan-tag">{provider.plan}</span>}
          </div>

          <div className="provider-meta-right">
            <span
              className={`source-chip ${isWarningStatus ? "is-warn" : ""} ${
                provider.status === "not_configured" ? "is-muted" : ""
              }`}
            >
              {isWarningStatus && <AlertTriangle size={10} />}
              {statusBadgeLabel(provider.status, provider.source)}
            </span>
            <span className="expand-chevron" aria-hidden="true">
              {expanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
            </span>
          </div>
        </button>

        {canRefreshToken && (
          <button
            type="button"
            className="token-refresh-btn"
            disabled={refreshingToken}
            onClick={(e) => {
              e.stopPropagation();
              onRefreshToken?.(provider.id);
            }}
            title={actionTitle}
          >
            <RefreshCw size={10} className={refreshingToken ? "spin" : ""} />
            {refreshingToken ? actionBusyLabel : actionLabel}
          </button>
        )}
      </div>

      {provider.windows.length > 0 ? (
        <div className="quota-list">
          {provider.windows.map((win) => {
            const pct = Math.min(100, Math.max(0, Math.round(win.usedPercent)));
            const tone = getThresholdTone(win.usedPercent, warnThreshold, criticalThreshold);
            const countdown = formatResetCountdown(win.resetsAt, nowMs);
            return (
              <div className="quota-item" key={win.label}>
                <div className="quota-labels">
                  <span className="quota-window-name">{win.label}</span>
                  <div className="quota-right-meta">
                    {countdown && <span className="quota-reset">{countdown}</span>}
                    <span className={`quota-pct tone-${tone}`}>{pct}%</span>
                  </div>
                </div>
                <div
                  className="progress-track"
                  role="progressbar"
                  aria-valuenow={pct}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-label={`${provider.name} ${win.label}`}
                >
                  <div
                    className={`progress-fill tone-${tone}`}
                    style={{ width: `${pct}%` }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="provider-inline-summary">
          {provider.status === "not_configured" ? (
            <span className="muted-note">
              {provider.detail || "로컬 CLI 로그인 후 자동 표시됩니다."}
            </span>
          ) : (
            <div className="local-stat-strip">
              <span>
                오늘 <strong>{formatTokens(provider.todayTokens)}</strong> tok
                {provider.todayRequests > 0 ? ` · ${provider.todayRequests}회` : ""}
              </span>
              {provider.todayCostUsd != null && provider.todayCostUsd > 0 && (
                <span className="mono-dim">약 {formatUsd(provider.todayCostUsd)}</span>
              )}
            </div>
          )}
        </div>
      )}

      {provider.windows.length > 0 && showTodayTokenLine && (
        <div className="provider-subline">
          <span>
            오늘 {formatTokens(provider.todayTokens)} tok
            {provider.todayRequests > 0 ? ` (${provider.todayRequests}회)` : ""}
          </span>
          {provider.todayCostUsd != null && provider.todayCostUsd > 0 && (
            <span className="mono-dim">약 {formatUsd(provider.todayCostUsd)}</span>
          )}
        </div>
      )}

      {expanded && (
        <div className="provider-detail-drawer">
          {(provider.monthTokens > 0 || provider.monthCostUsd != null) && (
            <div className="detail-grid">
              <div className="detail-cell">
                <span className="detail-key">최근 30일 토큰 (캐시 포함)</span>
                <span className="detail-val">{formatTokens(provider.monthTokens)}</span>
              </div>
              <div className="detail-cell">
                <span className="detail-key">30일 추정(API 환산)</span>
                <span className="detail-val">
                  {provider.monthCostUsd != null ? formatUsd(provider.monthCostUsd) : "-"}
                </span>
              </div>
            </div>
          )}
          {highestPct !== null && highestPct >= warnThreshold && (
            <p className="detail-hint is-warn">
              {highestPct >= criticalThreshold
                ? "한도 임박 상태입니다. 리셋 시간까지 다른 도구 전환을 권장합니다."
                : "주의 구간에 진입했습니다."}
            </p>
          )}
          {provider.detail && <p className="detail-hint">{provider.detail}</p>}
        </div>
      )}
    </section>
  );
}
