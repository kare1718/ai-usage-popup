import type { AppSettings, ProviderActivity, ProviderUsage } from "../types";
import { focusQuota, providers, quotas } from "./quota.ts";

export const friends: Record<string, string> = {
  claude: "클짱이",
  codex: "코덱이",
  antigravity: "둥실이",
  gemini: "젬이",
  grok: "그록이",
  copilot: "파일이",
};
export const nickname = (
  id: string,
  settings?: Pick<AppSettings, "nicknames">,
) => settings?.nicknames?.[id]?.trim() || friends[id] || id;
export const stationLabel = {
  work: "작업 중",
  sleep: "쿨쿨",
  play: "게임",
  read: "독서",
  music: "음악",
  off: "미연결",
  error: "확인 필요",
  standby: "대기",
};
export type Station = keyof typeof stationLabel;
export function running(activity?: ProviderActivity) {
  return (
    activity?.state === "working" ||
    !!activity?.sessions.some((t) => t.state === "working")
  );
}
export type TypingPace = "steady" | "quick" | "rush";

// Stay quick across two 5-second watcher polls. Ignore completed sessions
// (a completion can be newer than any work still in progress).
export function typingPace(
  activity: ProviderActivity | undefined,
  now: number,
): {
  pace: TypingPace;
  until: number;
} {
  const working = activity?.sessions.filter((t) => t.state === "working") ?? [];
  if (!working.length) return { pace: "steady", until: 0 };
  if (working.length >= 3) return { pace: "rush", until: 0 };
  let until = 0;
  for (const session of working) {
    const at = Date.parse(session.updatedAt);
    if (at <= now && at + 12_000 > now) until = Math.max(until, at + 12_000);
  }
  if (working.length === 2) return { pace: until ? "rush" : "quick", until };
  return { pace: until ? "quick" : "steady", until };
}
export function stateFor(
  p: ProviderUsage,
  live: ProviderActivity | undefined,
  enabled: boolean,
  now: number,
): Station {
  if (enabled && running(live)) return "work";
  if (p.status === "loading") return "standby";
  if (p.status === "not_configured") return "off";
  if (p.status !== "ok" && p.status !== "local_only") return "error";
  const windows = p.windows.filter((w) => Number.isFinite(w.usedPercent));
  const exhausted = windows.filter((w) => {
    if (w.usedPercent < 100) return false;
    const reset = w.resetsAt ? Date.parse(w.resetsAt) : NaN;
    return !Number.isFinite(reset) || reset > now;
  });
  // A model-specific cap does not exhaust other available models.
  if (
    exhausted.length &&
    (exhausted.length === windows.length ||
      exhausted.some((w) =>
        /^(?:5시간|주간|월간|일간|전체|5h|weekly|daily)(?:\s*(?:한도|전체|크레딧))?$/i.test(
          w.label.trim(),
        ),
      ))
  )
    return "sleep";
  if (!enabled || (p.id === "copilot" && !live)) return "standby";
  if (p.id === "gemini" || p.id === "claude") return "read";
  if (p.id === "antigravity" || p.id === "grok") return "music";
  return "play";
}
export function primaryLimit(p: ProviderUsage) {
  return focusQuota(quotas([p]), null);
}

// The live watcher does not depend on the much slower usage scans.
// These placeholders are never sent to the clipboard or used as measured quotas.
export const pendingProviders: ProviderUsage[] = providers.map(
  ([id, name]) => ({
    id,
    name,
    status: "loading",
    source: "",
    windows: [],
    todayTokens: 0,
    weekTokens: 0,
    monthTokens: 0,
    todayRequests: 0,
    fetchedAt: "",
  }),
);

// Display the Gemini portion of the shared allowance in both cards. Totals,
// pinned limits, history and notifications still use the original source.
export function linkedCards(list: ProviderUsage[]): ProviderUsage[] {
  const ag = list.find((p) => p.id === "antigravity");
  return list.map((p) => {
    if (
      p.id !== "gemini" ||
      p.source !== "Antigravity 통합" ||
      p.windows.length
    )
      return p;
    const windows = (ag?.windows ?? []).filter((w) => /gemini/i.test(w.label));
    return {
      ...p,
      status: "local_only" as const,
      windows,
      detail: windows.length
        ? "둥실이의 Gemini 한도와 같은 수치입니다. 중복 집계하지 않습니다."
        : "이 계정의 한도는 Antigravity에서 관리합니다. 둥실이에서 사용량을 조회하세요.",
    };
  });
}
