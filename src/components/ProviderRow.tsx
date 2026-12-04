import { useState } from "react";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  RefreshCw,
  Terminal,
} from "lucide-react";
import type { ProviderActivity, ProviderUsage } from "../types";
import { launchCliSetup } from "../api/tauri";
import { type MascotMood, PixelMascot } from "./PixelMascot";
import {
  formatResetCountdown,
  formatTokens,
  formatUsd,
  getProviderAccent,
  getThresholdTone,
} from "../utils/format";

interface ProviderRowProps {
  provider: ProviderUsage;
  activity?: ProviderActivity;
  warnThreshold: number;
  criticalThreshold: number;
  displayMode: "used" | "remaining";
  showMascots: boolean;
  expanded: boolean;
  onToggleExpand: () => void;
  onRefreshToken?: (providerId: string) => void;
  refreshingToken?: boolean;
  nowMs: number;
}

interface CliQuickGuide {
  step: string;
  command: string;
}

function getCliQuickGuide(providerId: string, status: ProviderUsage["status"]): CliQuickGuide {
  switch (providerId) {
    case "claude":
      return status === "expired"
        ? { step: "토큰 재로그인 (PowerShell)", command: "claude" }
        : { step: "설치 후 claude 실행 → /login", command: "irm https://claude.ai/install.ps1 | iex" };
    case "codex":
      return { step: "설치 후 브라우저 로그인", command: "npm i -g @openai/codex && codex login" };
    case "antigravity":
      return {
        step: "Antigravity CLI 설치 후 agy 실행 → Google 로그인",
        command: "irm https://antigravity.google/cli/install.ps1 | iex",
      };
    case "gemini":
      return {
        step: "Gemini CLI 설치 후 로그인 (개인 AI Pro는 위 Antigravity 사용)",
        command: "npm i -g @google/gemini-cli && gemini",
      };
    case "grok":
      return status === "expired"
        ? { step: "Grok 토큰 재로그인", command: "grok login" }
        : {
            step: "Grok Build CLI 설치 후 grok login",
            command: "irm https://x.ai/cli/install.ps1 | iex",
          };
    case "copilot":
      return { step: "GitHub CLI 로그인 (또는 VS Code Copilot 로그인)", command: "gh auth login" };
    default:
      return { step: "로컬 CLI 로그인", command: "" };
  }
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
  activity,
  warnThreshold,
  criticalThreshold,
  displayMode,
  showMascots,
  expanded,
  onToggleExpand,
  onRefreshToken,
  refreshingToken = false,
  nowMs,
}: ProviderRowProps) {
  const [copiedCmd, setCopiedCmd] = useState(false);

  const accent = getProviderAccent(provider.id);
  const isWorking = activity?.state === "working";
  const isWarningStatus =
    provider.status === "expired" ||
    provider.status === "rate_limited" ||
    provider.status === "error";

  const canRefreshToken =
    Boolean(onRefreshToken) &&
    ((provider.id === "claude" && provider.status === "expired") ||
      (provider.id === "antigravity" &&
        (provider.source === "수동 조회" || provider.source === "agy CLI")));

  const actionLabel = provider.id === "claude" ? "갱신" : "조회";
  const actionBusyLabel = provider.id === "claude" ? "갱신 중" : "조회 중";
  const actionTitle =
    provider.id === "claude"
      ? "Claude CLI로 OAuth 토큰을 안전하게 갱신합니다"
      : "공식 agy CLI로 Antigravity 한도를 조회합니다";

  const highestPct =
    provider.windows.length > 0
      ? Math.max(...provider.windows.map((w) => w.usedPercent))
      : null;

  const mascotMood: MascotMood = (() => {
    if (provider.status === "not_configured" && !isWorking) return "sleep";
    if (provider.status === "expired" || provider.status === "error") return "critical";
    if (highestPct !== null) {
      if (highestPct >= criticalThreshold) return "critical";
      if (highestPct >= warnThreshold) return "warn";
    }
    if (provider.status === "rate_limited") return "warn";
    return "happy";
  })();

  const showTodayTokenLine =
    provider.todayTokens > 0 ||
    provider.todayRequests > 0 ||
    (provider.id !== "antigravity" && provider.id !== "copilot");

  const cliGuide = getCliQuickGuide(provider.id, provider.status);
  const showCliGuideInDrawer =
    provider.status === "not_configured" ||
    provider.status === "expired" ||
    provider.windows.length === 0;

  async function handleCopyCommand(cmd: string) {
    if (!cmd) return;
    try {
      await navigator.clipboard.writeText(cmd);
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 1600);
    } catch {
      // Clipboard unavailable
    }
  }

  return (
    <section
      className={`provider-row ${expanded ? "is-expanded" : ""} ${
        isWorking ? "is-working-card" : ""
      }`}
      aria-label={provider.name}
    >
      <div className="provider-header-wrap">
        <button
          type="button"
          className="provider-header"
          onClick={onToggleExpand}
          aria-expanded={expanded}
        >
          <div className="provider-title-group">
            {showMascots ? (
              <PixelMascot
                providerId={provider.id}
                mood={mascotMood}
                size={24}
                className={isWorking ? "is-working" : ""}
              />
            ) : (
              <span
                className="provider-dot"
                style={{ backgroundColor: accent }}
                aria-hidden="true"
              />
            )}
            <span className="provider-name">{provider.name}</span>
            {provider.plan && <span className="plan-tag">{provider.plan}</span>}
          </div>

          <div className="provider-meta-right">
            <span
              className={`source-chip ${isWarningStatus ? "is-warn" : ""} ${
                provider.status === "not_configured" ? "is-muted" : ""
              }`}
            >
              {isWarningStatus && <AlertTriangle size={11} />}
              {statusBadgeLabel(provider.status, provider.source)}
            </span>
            <span className="expand-chevron" aria-hidden="true">
              {expanded ? <ChevronDown size={15} /> : <ChevronRight size={15} />}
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
            <RefreshCw size={11} className={refreshingToken ? "spin" : ""} />
            {refreshingToken ? actionBusyLabel : actionLabel}
          </button>
        )}
      </div>

      {activity && activity.sessions.length > 0 && (
        <div className="activity-list">
          {activity.sessions.map((session) => {
            const sessionWorking = session.state === "working";
            const tooltip = `${sessionWorking ? "작업 중" : "완료"}${
              session.project ? ` · [${session.project}]` : ""
            } ${session.sessionName}`;
            return (
              <div
                key={session.id}
                className={`activity-strip ${sessionWorking ? "is-working" : "is-done"}`}
                title={tooltip}
              >
                {sessionWorking ? (
                  <span className="activity-pulse is-working" />
                ) : (
                  <Check size={11} className="activity-done-icon" />
                )}
                <span className="activity-badge">
                  {sessionWorking ? "작업 중" : "완료"}
                </span>
                {session.project && (
                  <span className="activity-project">{session.project}</span>
                )}
                <span className="activity-summary">{session.sessionName}</span>
              </div>
            );
          })}
        </div>
      )}

      {provider.windows.length > 0 ? (
        <div className="quota-list">
          {provider.windows.map((win) => {
            const usedPct = Math.min(100, Math.max(0, Math.round(win.usedPercent)));
            const shownPct = displayMode === "remaining" ? 100 - usedPct : usedPct;
            const tone = getThresholdTone(win.usedPercent, warnThreshold, criticalThreshold);
            const countdown = formatResetCountdown(win.resetsAt, nowMs);
            return (
              <div className="quota-item" key={win.label}>
                <div className="quota-labels">
                  <span className="quota-window-name">{win.label}</span>
                  <div className="quota-right-meta">
                    {countdown && <span className="quota-reset">{countdown}</span>}
                    <span className={`quota-pct tone-${tone}`}>
                      {shownPct}%{displayMode === "remaining" ? " 남음" : ""}
                    </span>
                  </div>
                </div>
                <div
                  className="progress-track"
                  role="progressbar"
                  aria-valuenow={shownPct}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-label={`${provider.name} ${win.label}`}
                >
                  <div
                    className={`progress-fill tone-${tone}`}
                    style={{ width: `${shownPct}%` }}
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
              {provider.detail || "로컬 CLI 로그인 후 자동 표시됩니다."} (클릭 시 연결법)
            </span>
          ) : (
            <div className="local-stat-strip">
              <span>
                오늘 <strong>{formatTokens(provider.todayTokens)}</strong>
                {provider.weekTokens > 0
                  ? ` · 주간 ${formatTokens(provider.weekTokens)}`
                  : ""}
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
          {(provider.weekTokens > 0 || provider.monthTokens > 0) && (
            <div className="detail-grid">
              <div className="detail-cell">
                <span className="detail-key">최근 7일 (캐시 포함)</span>
                <span className="detail-val">
                  {formatTokens(provider.weekTokens)}
                  {provider.weekCostUsd != null && provider.weekCostUsd > 0
                    ? ` · ${formatUsd(provider.weekCostUsd)}`
                    : ""}
                </span>
              </div>
              <div className="detail-cell">
                <span className="detail-key">최근 30일 (API 환산)</span>
                <span className="detail-val">
                  {formatTokens(provider.monthTokens)}
                  {provider.monthCostUsd != null && provider.monthCostUsd > 0
                    ? ` · ${formatUsd(provider.monthCostUsd)}`
                    : ""}
                </span>
              </div>
            </div>
          )}
          {highestPct !== null && highestPct >= warnThreshold && (
            <p className="detail-hint is-warn">
              {highestPct >= criticalThreshold
                ? "한도 임박 상태입니다. 리셋 시간까지 다른 조교로 전환을 권장합니다."
                : "주의 구간에 진입했습니다."}
            </p>
          )}
          {provider.detail && <p className="detail-hint">{provider.detail}</p>}

          {showCliGuideInDrawer && cliGuide.command && (
            <div className="cli-guide-box">
              <div className="cli-guide-label">
                <Terminal size={11} />
                <span>{cliGuide.step}</span>
              </div>
              <div className="cli-cmd-row">
                <code className="cli-cmd-code">{cliGuide.command}</code>
                <div className="cli-btn-group">
                  <button
                    type="button"
                    className="cli-run-btn"
                    onClick={() => void launchCliSetup(provider.id)}
                    title="PowerShell을 열어 설치·로그인을 자동 실행합니다"
                  >
                    자동 연결
                  </button>
                  <button
                    type="button"
                    className="cli-copy-btn"
                    onClick={() => void handleCopyCommand(cliGuide.command)}
                    title="명령어 복사"
                  >
                    {copiedCmd ? <Check size={10} /> : <Copy size={10} />}
                    {copiedCmd ? "복사됨" : "복사"}
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
