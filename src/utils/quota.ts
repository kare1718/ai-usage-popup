import type {
  ProviderActivity,
  ProviderUsage,
  QuotaWindow,
  AppSettings,
} from "../types";
import { currentLimit, getThresholdTone } from "./format.ts";

export type Mode = AppSettings["displayMode"];
export const modeName = (mode: Mode) =>
  mode === "remaining" ? "잔여량" : "사용량";
export { percent, pctLabel } from "./format.ts";
export const tone = (used: number, s: AppSettings) =>
  getThresholdTone(used, s.warnThreshold, s.criticalThreshold);
export function resetTime(iso?: string | null) {
  if (!iso || !Number.isFinite(Date.parse(iso))) return "";
  const d = new Date(iso);
  return (
    d.getMonth() +
    1 +
    "월 " +
    d.getDate() +
    "일 " +
    [d.getHours(), d.getMinutes()]
      .map((x) => String(x).padStart(2, "0"))
      .join(":")
  );
}
export function windowKey(id: string, w: QuotaWindow) {
  return JSON.stringify([id, w.label, w.windowMinutes ?? null]);
}
export function quotas(providers: ProviderUsage[], now = Date.now()) {
  return providers.flatMap((p) =>
    p.windows
      .filter((w) => currentLimit(w, now))
      .map((w) => ({
        p,
        w,
        key: windowKey(
          p.source === "Antigravity 통합" ? "antigravity" : p.id,
          w,
        ),
      })),
  );
}
export function focusQuota(all: ReturnType<typeof quotas>, key: string | null) {
  const pinned = all.find(
    (q) =>
      q.key === key && (q.p.status === "ok" || q.p.status === "local_only"),
  );
  if (pinned) return pinned;
  const known = all.filter(
    (q) => q.p.status === "ok" || q.p.status === "local_only",
  );
  return known.reduce<(typeof all)[number] | undefined>(
    (best, q) => (!best || q.w.usedPercent > best.w.usedPercent ? q : best),
    undefined,
  );
}
export function sessions(
  list: ProviderUsage[],
  live: Record<string, ProviderActivity>,
) {
  return list
    .flatMap((p) =>
      (live[p.id]?.sessions ?? []).map((s) => ({ ...s, provider: p })),
    )
    .sort(
      (a, b) =>
        Number(a.state === "done") - Number(b.state === "done") ||
        Number(b.state === "waiting") - Number(a.state === "waiting") ||
        Date.parse(b.updatedAt) - Date.parse(a.updatedAt),
    );
}
export const providers = [
  ["claude", "Claude Code", "5시간·주간 한도와 로컬 사용 기록"],
  ["codex", "OpenAI Codex", "계정 한도와 세션 기록"],
  ["antigravity", "Antigravity", "모델별 한도와 agy 수동 조회"],
  ["gemini", "Gemini", "Workspace의 Pro·Flash 한도"],
  ["grok", "Grok", "주간 크레딧과 잔액"],
  ["copilot", "GitHub Copilot", "월간 프리미엄 요청과 채팅 한도"],
] as const;
export const statusLabel: Record<ProviderUsage["status"], string> = {
  loading: "조회 중",
  ok: "연결됨",
  expired: "로그인 만료",
  error: "조회 실패",
  not_configured: "미연결",
  rate_limited: "조회 제한",
  local_only: "로컬 기록",
};
