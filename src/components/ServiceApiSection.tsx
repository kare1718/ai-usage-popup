import { useState } from "react";
import { Wallet, Settings2 } from "lucide-react";
import type { ServiceApiUsage } from "../types";
import {
  formatKrw,
  formatTokens,
  formatUsd,
  formatRelativeTime,
} from "../utils/format";
export function ServiceApiSection({
  usage,
  now,
  onOpenSettings,
}: {
  usage: ServiceApiUsage;
  now: number;
  onOpenSettings: () => void;
}) {
  const [usd, setUsd] = useState(false);
  const partial =
    usage.status === "partial" ||
    (usage.mode === "provider_admin" &&
      usage.status === "ok" &&
      !!usage.detail);
  const ok = usage.configured && (usage.status === "ok" || partial);
  const admin = usage.mode === "provider_admin";
  const rows = [...usage.breakdown].sort((a, b) => b.costUsd - a.costUsd);
  return (
    <section className="cost" aria-label="API 비용">
      <div className="section-title">
        <strong>API 비용 장부</strong>
        <button className="text-action" onClick={onOpenSettings}>
          <Settings2 size={14} />
          연결 설정
        </button>
      </div>
      {!ok ? (
        <div className="empty">
          <Wallet size={27} />
          <h2>
            {usage.status === "loading"
              ? "비용 조회 중"
              : usage.status === "error"
                ? "비용을 불러오지 못했습니다"
                : "아직 연결된 비용 내역이 없어요"}
          </h2>
          <p>
            {usage.detail ||
              "자체 서버나 관리자 API를 연결하면 기간별 금액과 호출 수를 확인할 수 있습니다."}
          </p>
          <button className="primary" onClick={onOpenSettings}>
            비용 연결 설정
          </button>
        </div>
      ) : (
        <>
          {partial && (
            <p className="partial-note" role="status">
              {usage.detail || "모든 항목을 확인하지 못했습니다."}
            </p>
          )}
          <div className="bill">
            <div className="between">
              <span>
                {usage.periodLabel}{" "}
                {partial && <b className="partial">일부만 집계</b>}
              </span>
              <button className="currency" onClick={() => setUsd(!usd)}>
                {usd ? "원화로 보기" : "달러로 보기"}
              </button>
            </div>
            <strong>
              {usd
                ? formatUsd(usage.totalCostUsd)
                : formatKrw(usage.totalCostKrw)}
            </strong>
            <small>
              {usd
                ? formatKrw(usage.totalCostKrw)
                : formatUsd(usage.totalCostUsd)}{" "}
              · 1달러 {formatKrw(usage.fxRate)}
            </small>
            <div className="bill-meta">
              <span>
                호출{" "}
                {admin || usage.totalCalls == null
                  ? "미제공"
                  : usage.totalCalls.toLocaleString("ko-KR") + "회"}
              </span>
              <span>
                토큰{" "}
                {admin || usage.totalTokens == null
                  ? "미제공"
                  : formatTokens(usage.totalTokens)}
              </span>
            </div>
          </div>
          {rows.length > 0 && <h3>항목별 비용</h3>}
          {rows.map((r, i) => {
            const ratio =
              usage.totalCostUsd > 0 ? r.costUsd / usage.totalCostUsd : 0;
            return (
              <div key={r.label + i} className="cost-item">
                <div className="between">
                  <span>{r.label}</span>
                  <b>{usd ? formatUsd(r.costUsd) : formatKrw(r.costKrw)}</b>
                </div>
                <div className="track">
                  <i
                    style={{
                      width: Math.min(100, Math.max(0, ratio * 100)) + "%",
                    }}
                  />
                </div>
                <small>
                  {!admin && r.calls != null
                    ? r.calls.toLocaleString("ko-KR") + "회 · "
                    : ""}
                  {Math.round(ratio * 100)}%
                </small>
              </div>
            );
          })}
          <p className="note">
            {!partial && usage.detail}{" "}
            {formatRelativeTime(usage.fetchedAt, now)} 조회 · 연결한 API에서
            집계한 내역입니다. 구독 서비스의 토큰 환산액은 더하지 않습니다.
          </p>
        </>
      )}
    </section>
  );
}
