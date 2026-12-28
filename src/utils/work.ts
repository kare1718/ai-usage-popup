import type { ProviderUsage, QuotaWindow } from "../types";
import { currentLimit } from "./format.ts";
import { windowKey } from "./quota.ts";

export type Decision = "pending" | "approved" | "later" | "revision";
export type Slip = {
  automatic?: boolean;
  key: string;
  sessionId: string;
  providerId: string;
  sessionName: string;
  project?: string | null;
  files: string[];
  question: boolean;
  completedAt: string;
  state: Decision;
  note: string;
};
export const directSession = (id: string) =>
  /^(codex|claude):[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(id);
export const day = (at: number | string) =>
  new Date(at).toLocaleDateString("sv-SE");
export const time = (at: number | string) =>
  new Date(at).toLocaleTimeString("ko-KR", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
export function shortTime(at: number | string, now: number) {
  const d = new Date(at);
  return (
    (day(at) === day(now) ? "" : d.getMonth() + 1 + "/" + d.getDate() + " ") +
    time(at)
  );
}
export const reviewCount = (items: Slip[]) =>
  items.filter((i) => i.state === "pending").length;
export function ordered(items: Slip[], state: Decision) {
  return items
    .filter((i) => i.state === state)
    .sort(
      (a, b) =>
        (state === "pending" ? Number(b.question) - Number(a.question) : 0) ||
        Date.parse(b.completedAt) - Date.parse(a.completedAt),
    );
}
export function todaySummary(
  items: Slip[],
  list: ProviderUsage[],
  now: number,
) {
  const today = items.filter((i) => day(i.completedAt) === day(now));
  return list
    .map((p) => {
      const records = today.filter((i) => i.providerId === p.id);
      return {
        p,
        done: records.length,
        approved: records.filter((r) => r.state === "approved").length,
        tokens:
          p.fetchedAt && day(p.fetchedAt) === day(now) && p.todayTokens > 0
            ? p.todayTokens
            : null,
      };
    })
    .sort((a, b) => b.done - a.done);
}
type Point = [number, number];
export type History = Record<
  string,
  { reset: string; plan: string; points: Point[] }
>;
export function sample(
  old: History,
  list: ProviderUsage[],
  now: number,
): History {
  const next: History = {};
  for (const p of list) {
    for (const w of p.windows) {
      if (
        !currentLimit(w, now) ||
        p.status !== "ok" ||
        w.usedPercent < 0 ||
        w.usedPercent > 100
      )
        continue;
      const at = Date.parse(p.fetchedAt);
      if (!Number.isFinite(at) || at > now + 60000 || now - at > 3600000)
        continue;
      const id = windowKey(p.id, w),
        reset = w.resetsAt ?? "",
        plan = p.plan ?? "";
      const prev = old[id];
      const same =
        prev &&
        prev.plan === plan &&
        prev.reset === reset &&
        Array.isArray(prev.points);
      let points: Point[] = same
        ? prev.points.filter(
            (v) =>
              Array.isArray(v) &&
              Number.isFinite(v[1]) &&
              v[0] >= now - 7200000,
          )
        : [];
      const last = points.at(-1);
      if (last && (at - last[0] > 1800000 || w.usedPercent < last[1]))
        points = [];
      if (!points.length || at > points.at(-1)![0])
        points.push([at, w.usedPercent]);
      next[id] = { reset, plan, points: points.slice(-180) };
    }
    if (p.status !== "ok") {
      for (const [k, h] of Object.entries(old)) {
        if (
          k.startsWith('["' + p.id + '",') &&
          Array.isArray(h?.points) &&
          now - (h.points.at(-1)?.[0] ?? 0) < 1800000
        )
          next[k] = h;
      }
    }
  }
  return next;
}
export function projection(
  history: History,
  p: ProviderUsage,
  w: QuotaWindow,
  now: number,
) {
  const entry = history[windowKey(p.id, w)];
  const points = entry?.points;
  if (
    p.status !== "ok" ||
    !currentLimit(w, now) ||
    !Array.isArray(points) ||
    points.length < 3 ||
    entry.reset !== (w.resetsAt ?? "") ||
    entry.plan !== (p.plan ?? "")
  )
    return null;
  const [end, used] = points[points.length - 1],
    [start, first] = points[0];
  const elapsed = end - start;
  if (
    used !== w.usedPercent ||
    used >= 100 ||
    elapsed < 300000 ||
    used - first < 1 ||
    now - end > 1200000
  )
    return null;
  const eta = end + ((100 - used) * elapsed) / (used - first),
    reset = Date.parse(w.resetsAt ?? "");
  if (eta <= now) return null;
  return {
    eta,
    span: Math.round(elapsed / 60000),
    afterReset: Number.isFinite(reset) && reset <= eta,
  };
}
export function estimateText(
  h: History,
  p: ProviderUsage,
  w: QuotaWindow,
  now: number,
) {
  if (!currentLimit(w, now)) return "초기화 확인 중";
  if (w.usedPercent >= 100) return "한도 소진";
  const x = projection(h, p, w, now);
  if (!x) return "기록 수집 중";
  if (x.afterReset) return "소진 전 초기화 예상";
  if (x.eta - now > 86400000) return "24시간 이상 예상";
  return shortTime(x.eta, now) + " 소진 예상";
}
export function available(list: ProviderUsage[], now: number) {
  return list
    .flatMap((p) => {
      if (
        p.status !== "ok" ||
        !Number.isFinite(Date.parse(p.fetchedAt)) ||
        now - Date.parse(p.fetchedAt) > 1200000 ||
        !p.windows.length ||
        p.windows.some((w) => !currentLimit(w, now))
      )
        return [];
      const left = 100 - Math.max(...p.windows.map((w) => w.usedPercent));
      return left >= 20 ? [{ p, left }] : [];
    })
    .sort((a, b) => b.left - a.left);
}
