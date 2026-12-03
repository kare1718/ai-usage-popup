import { ChevronDown, ChevronRight, Server, Settings } from "lucide-react";
import type { ServiceApiUsage } from "../types";
import { formatKrw, formatTokens, formatUsd } from "../utils/format";

interface ServiceApiSectionProps {
  usage: ServiceApiUsage;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onOpenSettings: () => void;
}

export function ServiceApiSection({
  usage,
  collapsed,
  onToggleCollapse,
  onOpenSettings,
}: ServiceApiSectionProps) {
  const maxCost =
    usage.breakdown.length > 0
      ? Math.max(...usage.breakdown.map((b) => b.costUsd), 0.0001)
      : 1;

  return (
    <section className="service-section" aria-label="운영 API 비용">
      <button
        type="button"
        className="service-header"
        onClick={onToggleCollapse}
        aria-expanded={!collapsed}
      >
        <div className="service-title-group">
          <Server size={12} className="service-icon" />
          <span className="service-title">운영 API 비용</span>
          {usage.configured && <span className="period-chip">{usage.periodLabel}</span>}
        </div>
        <div className="service-header-right">
          {usage.configured && usage.status === "ok" && (
            <span className="service-total-krw">{formatKrw(usage.totalCostKrw)}</span>
          )}
          <span className="expand-chevron" aria-hidden="true">
            {collapsed ? <ChevronRight size={13} /> : <ChevronDown size={13} />}
          </span>
        </div>
      </button>

      {!collapsed && (
        <div className="service-body">
          {!usage.configured ? (
            <div className="service-empty">
              <span className="muted-note">
                서버 리포트 또는 Admin API를 연결해 비용을 함께 확인하세요.
              </span>
              <button
                type="button"
                className="inline-link-btn"
                onClick={onOpenSettings}
              >
                <Settings size={11} />
                연결 설정
              </button>
            </div>
          ) : usage.status === "error" ? (
            <div className="service-error">
              <p className="detail-hint is-warn">
                {usage.detail || "운영 API 비용을 불러오지 못했습니다."}
              </p>
              <button
                type="button"
                className="inline-link-btn"
                onClick={onOpenSettings}
              >
                설정 확인
              </button>
            </div>
          ) : (
            <>
              <div className="service-kpi-row">
                <div className="service-kpi-main">
                  <span className="kpi-krw">{formatKrw(usage.totalCostKrw)}</span>
                  <span className="kpi-usd">{formatUsd(usage.totalCostUsd)}</span>
                </div>
                <div className="service-kpi-meta">
                  {usage.totalCalls > 0 && (
                    <span>{usage.totalCalls.toLocaleString("ko-KR")}회</span>
                  )}
                  {usage.totalTokens > 0 && (
                    <span>{formatTokens(usage.totalTokens)} tok</span>
                  )}
                </div>
              </div>

              {usage.breakdown.length > 0 && (
                <div className="breakdown-list">
                  {usage.breakdown.slice(0, 4).map((item) => {
                    const widthPct = Math.max(
                      4,
                      Math.min(100, (item.costUsd / maxCost) * 100),
                    );
                    return (
                      <div className="breakdown-row" key={item.label}>
                        <div className="breakdown-top">
                          <span className="breakdown-label" title={item.label}>
                            {item.label}
                          </span>
                          <span className="breakdown-cost">
                            {formatKrw(item.costKrw)}
                          </span>
                        </div>
                        <div className="breakdown-track">
                          <div
                            className="breakdown-fill"
                            style={{ width: `${widthPct}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              {usage.detail && <p className="detail-hint is-warn">{usage.detail}</p>}
            </>
          )}
        </div>
      )}
    </section>
  );
}
