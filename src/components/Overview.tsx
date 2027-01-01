import { Avatar } from "./Brand";
import type { AppSettings, ProviderUsage } from "../types";
import { nickname, primaryLimit } from "../utils/office";
import { percent, pctLabel, tone, statusLabel } from "../utils/quota";
import {
  formatTokens,
  formatResetCountdown,
  formatRelativeTime,
} from "../utils/format";
export function Overview({
  list,
  settings: s,
  open,
  now,
}: {
  list: ProviderUsage[];
  settings: AppSettings;
  open: (id: string) => void;
  now: number;
}) {
  if (!list.length) return null;
  return (
    <div
      className="overview"
      style={{
        gridTemplateColumns:
          "repeat(" + Math.min(list.length, 3) + ",minmax(0,1fr))",
      }}
    >
      {list.map((p) => {
        const q = primaryLimit(p),
          mode = s.displayMode;
        const expired = !q && p.windows.length > 0;
        const detail = q
          ? q.w.label + " · " + formatResetCountdown(q.w.resetsAt, now)
          : statusLabel[p.status];
        return (
          <button
            key={p.id}
            data-limit={p.id}
            className={
              "overview-item " +
              p.id +
              (nickname(p.id, s).length > 4 ? " long-name" : "") +
              (q ? " " + tone(q.w.usedPercent, s) : "")
            }
            aria-label={
              nickname(p.id, s) +
              " · " +
              (q
                ? q.w.label +
                  " " +
                  pctLabel(q.w.usedPercent, mode) +
                  (mode === "remaining" ? " 남음" : " 사용")
                : expired
                  ? "초기화 확인 중"
                  : statusLabel[p.status]) +
              " · 한도 상세"
            }
            title={
              nickname(p.id, s) +
              " · " +
              p.name +
              " · " +
              detail +
              (p.fetchedAt
                ? " · " + formatRelativeTime(p.fetchedAt, now) + " 조회"
                : "")
            }
            onClick={() => open(p.id)}
          >
            <span className="overview-top">
              <Avatar
                id={p.id}
                size={17}
                dots={s.showMascots}
                mood={q && q.w.usedPercent >= 100 ? "sleep" : "happy"}
              />
              <b>{nickname(p.id, s)}</b>
              {q && (
                <strong className={tone(q.w.usedPercent, s)}>
                  {pctLabel(q.w.usedPercent, mode)}
                </strong>
              )}
            </span>
            <small>
              {q
                ? q.w.label
                : expired
                  ? "초기화 확인 중"
                  : ["expired", "error", "rate_limited"].includes(p.status)
                    ? statusLabel[p.status]
                    : p.todayTokens > 0
                      ? "오늘 " + formatTokens(p.todayTokens) + " 토큰"
                      : statusLabel[p.status]}
            </small>
            {q ? (
              <span className={"track " + tone(q.w.usedPercent, s)}>
                <i style={{ width: percent(q.w.usedPercent, mode) + "%" }} />
              </span>
            ) : (
              <span className="no-limit" />
            )}
          </button>
        );
      })}
    </div>
  );
}
