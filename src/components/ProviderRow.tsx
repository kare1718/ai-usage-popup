import { QuotaLink } from "./QuotaNews";
import { nickname, stateFor } from "../utils/office";
import { useState } from "react";
import {
  AlertCircle,
  Check,
  ChevronDown,
  Copy,
  RefreshCw,
  Terminal,
} from "lucide-react";
import type { AppSettings, ProviderUsage, ProviderActivity } from "../types";
import { isTauriRuntime, launchCliSetup } from "../api/tauri";
import { Avatar } from "./Brand";
import {
  currentLimit,
  formatResetCountdown,
  formatTokens,
  formatUsd,
  formatRelativeTime,
} from "../utils/format";
import {
  modeName,
  pctLabel,
  percent,
  resetTime,
  statusLabel,
  tone,
  windowKey,
} from "../utils/quota";
import { getCliQuickGuide } from "../utils/cli";

export function Connect({
  id,
  expired = false,
}: {
  id: string;
  expired?: boolean;
}) {
  const [msg, setMsg] = useState("");
  const { step, command } = getCliQuickGuide(
    id,
    expired ? "expired" : "not_configured",
  );
  const [busy, setBusy] = useState(false);
  async function action(run: boolean) {
    setBusy(true);
    try {
      if (run) {
        if (!isTauriRuntime()) {
          setMsg("데스크톱 앱에서 연결할 수 있습니다.");
          return;
        }
        await launchCliSetup(id);
        setMsg("연결을 마치면 사용량을 새로고침하세요.");
      } else {
        await navigator.clipboard.writeText(command);
        setMsg("명령어를 복사했습니다.");
      }
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }
  if (!command) return null;
  return (
    <div className="connection">
      <div>{step}</div>
      <code>{command}</code>
      <div className="inline">
        <button
          className="secondary"
          disabled={busy}
          onClick={() => void action(true)}
        >
          <Terminal size={13} />
          설치·로그인 열기
        </button>
        <button
          className="text-action"
          disabled={busy}
          onClick={() => void action(false)}
        >
          <Copy size={13} />
          명령어 복사
        </button>
      </div>
      {msg && <p role="status">{msg}</p>}
    </div>
  );
}

export function ProviderRow({
  p,
  s,
  live,
  open,
  toggle,
  now,
  refresh,
  previous,
  retrying,
  cancel,
  busy,
  pin,
  onPin,
}: {
  p: ProviderUsage;
  s: AppSettings;
  live?: ProviderActivity;
  open: boolean;
  toggle: () => void;
  now: number;
  refresh: (id: string, retryOnly?: boolean) => void;
  previous?: ProviderUsage;
  retrying: boolean;
  busy: boolean;
  cancel?: () => void;
  pin: string | null;
  onPin: (key: string | null) => void;
}) {
  const windows = p.windows.filter((w) => currentLimit(w, now));
  const waitingReset = p.windows.length > windows.length;
  const highest = Math.max(0, ...windows.map((w) => w.usedPercent));
  const status = tone(highest, s);
  const state = stateFor(p, live, s.showLiveActivity, now);
  const working = state === "work";
  const dim = p.status === "not_configured" && !working;
  const mood =
    state === "sleep"
      ? "sleep"
      : p.status === "expired" || p.status === "error"
        ? "critical"
        : status === "ok"
          ? "happy"
          : status;
  const refreshable =
    (p.id === "claude" && p.status === "expired") || p.id === "antigravity";
  const showGuide =
    p.status === "not_configured" ||
    p.status === "expired" ||
    (!windows.length && p.status !== "ok" && p.status !== "loading");
  const mode = s.displayMode;
  const metrics = [
    ["오늘", p.todayTokens, p.todayCostUsd],
    ["7일", p.weekTokens, p.weekCostUsd],
    ["30일", p.monthTokens, p.monthCostUsd],
  ] as const;
  return (
    <section
      className={"provider " + p.id + (open ? " open" : "")}
      aria-label={nickname(p.id, s) + " · " + p.name}
    >
      <button
        className="provider-summary"
        aria-expanded={open}
        onClick={toggle}
      >
        <span className="provider-head">
          <Avatar
            id={p.id}
            dots={s.showMascots}
            mood={mood}
            size={27}
            working={working}
          />
          <b className="friend-name">{nickname(p.id, s)}</b>
          <span className="provider-name">{p.name}</span>
          {p.plan && <span className="plan">{p.plan}</span>}
          <span className="spacer" />
          {working && (
            <span className="running">
              <i />
              작업 중
            </span>
          )}
          {state === "sleep" && <span className="nap-label">한도 소진</span>}
          {p.status !== "ok" && (
            <span className={"connection-status " + (dim ? "muted" : "")}>
              {p.source === "Antigravity 통합"
                ? "통합 한도"
                : statusLabel[p.status]}
            </span>
          )}
          <ChevronDown size={15} className="chev" />
        </span>
        {windows.map((w, i) => {
          const due = formatResetCountdown(w.resetsAt, now);
          const pct = percent(w.usedPercent, mode);
          const current = tone(w.usedPercent, s);
          return (
            <span
              className={"limit " + current}
              key={w.label + i}
              title={
                w.label +
                " · " +
                modeName(mode) +
                " " +
                pctLabel(w.usedPercent, mode) +
                (due ? " · " + resetTime(w.resetsAt) + " 초기화" : "")
              }
            >
              <span className="label">{w.label}</span>
              <span className="track" aria-hidden>
                <i style={{ width: pct + "%" }} />
              </span>
              <strong>{pctLabel(w.usedPercent, mode)}</strong>
              <span className="due">{due || "시간 미제공"}</span>
            </span>
          );
        })}
        {waitingReset && (
          <span className="no-window">
            초기화 시각이 지났어요 · 새 한도 확인 중
          </span>
        )}
        {!windows.length && !waitingReset && (
          <span className="no-window">
            {p.id === "grok" && p.status === "ok"
              ? "Grok 연결됨 · 사용률 미제공"
              : p.todayTokens > 0
                ? "오늘 " + formatTokens(p.todayTokens) + " 토큰 · 한도 미제공"
                : dim
                  ? "연결 방법 보기"
                  : p.status === "expired"
                    ? "다시 로그인하세요"
                    : "한도 정보가 없습니다"}
          </span>
        )}
      </button>
      {open && (
        <div className="drawer">
          {windows.map((w, i) => {
            const key = windowKey(
              p.source === "Antigravity 통합" ? "antigravity" : p.id,
              w,
            );
            return (
              <div className="breakrow" key={key + i}>
                <span>
                  {w.label}
                  <small>
                    {resetTime(w.resetsAt)
                      ? resetTime(w.resetsAt) + " 초기화"
                      : "초기화 시각 미제공"}
                  </small>
                </span>
                <button
                  className="secondary"
                  aria-pressed={pin === key}
                  onClick={() => onPin(pin === key ? null : key)}
                >
                  {pin === key ? (
                    <>
                      <Check size={13} />
                      고정 해제
                    </>
                  ) : (
                    "상단에 고정"
                  )}
                </button>
              </div>
            );
          })}
          {metrics.some(([, n, usd]) => n > 0 || usd != null) && (
            <>
              <div className="stats">
                {metrics.map(([period, n, usd]) => (
                  <div key={period}>
                    <small>{period}</small>
                    <b>{formatTokens(n)}</b>
                    <small>{usd != null ? formatUsd(usd) : "—"}</small>
                  </div>
                ))}
              </div>
              <p className="note">
                {p.todayRequests > 0 &&
                  "오늘 " +
                    p.todayRequests.toLocaleString("ko-KR") +
                    "회 요청 · "}
                토큰 수와 API 단가 환산액입니다. 실제 청구액은 다를 수 있습니다.
              </p>
            </>
          )}
          {live?.sessions.map((a) => (
            <div className="activity-detail" key={a.id}>
              <b>{a.state === "working" ? "진행" : "완료"}</b>
              <span>{a.sessionName}</span>
            </div>
          ))}
          <p className="note">
            {p.source} · {formatRelativeTime(p.fetchedAt, now)} 조회
          </p>
          {p.detail && <p className="note">{p.detail}</p>}
          {p.id === "claude" && (
            <QuotaLink url="https://claude.ai/settings/usage">
              Claude 공식 한도·리셋권 확인
            </QuotaLink>
          )}
          {p.id === "codex" && (
            <QuotaLink url="https://chatgpt.com/codex/settings/usage">
              Codex 공식 사용량 확인
            </QuotaLink>
          )}
          {s.autoReconnect &&
            ["expired", "error", "rate_limited", "not_configured"].includes(
              p.status,
            ) && (
              <p className="note">
                {p.status === "rate_limited"
                  ? "조회 제한이 끝나면 다시 확인합니다."
                  : p.status === "error"
                    ? "연결이 끊겨 자동으로 다시 시도합니다."
                    : "로그인을 마치면 조교실이 자동으로 연결을 확인합니다."}
              </p>
            )}
          {!s.autoReconnect && p.status === "error" && (
            <p className="note">
              <AlertCircle size={13} /> 새로고침 후에도 오류가 있으면 연결
              상태를 확인하세요.
            </p>
          )}
          {["error", "rate_limited"].includes(p.status) &&
            previous?.windows.some((w) => currentLimit(w, now)) && (
              <p className="note">
                마지막 성공 · {formatRelativeTime(previous.fetchedAt, now)}
                <br />
                {previous.windows
                  .filter((w) => currentLimit(w, now))
                  .map(
                    (w) =>
                      w.label +
                      " " +
                      pctLabel(w.usedPercent, mode) +
                      (mode === "remaining" ? " 남음" : " 사용"),
                  )
                  .join(" · ")}
              </p>
            )}
          {p.status !== "loading" && (
            <button
              className="secondary"
              onClick={() =>
                refresh(
                  p.source === "Antigravity 통합" &&
                    s.enabledProviders.antigravity
                    ? "antigravity"
                    : p.id,
                  true,
                )
              }
              disabled={busy}
            >
              <RefreshCw size={13} className={retrying ? "spin" : ""} />
              {retrying
                ? "조회 중"
                : p.source === "Antigravity 통합"
                  ? "통합 한도 다시 조회"
                  : nickname(p.id, s) + "만 다시 조회"}
            </button>
          )}
          {refreshable &&
            (cancel ? (
              <button className="secondary" onClick={cancel}>
                조회 취소
              </button>
            ) : (
              <button
                className="secondary"
                onClick={() => refresh(p.id)}
                disabled={busy}
              >
                <RefreshCw size={13} />
                {p.id === "claude" ? "Claude 인증 갱신" : "agy로 한도 조회"}
              </button>
            ))}
          {showGuide && <Connect id={p.id} expired={p.status === "expired"} />}
        </div>
      )}
    </section>
  );
}
