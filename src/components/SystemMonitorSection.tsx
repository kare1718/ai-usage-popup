import { useState } from "react";
import { ChevronDown, ChevronRight, Cpu } from "lucide-react";
import type { ProcessUsageItem, SystemResourceSnapshot } from "../types";
import {
  formatMemoryBytes,
  formatMemoryPairGb,
  getThresholdTone,
} from "../utils/format";

interface SystemMonitorSectionProps {
  snapshot: SystemResourceSnapshot | null;
  warnThreshold: number;
  criticalThreshold: number;
  collapsed: boolean;
  onToggleCollapse: () => void;
}

type ScopeMode = "all" | "ai";
type SortMode = "cpu" | "mem";

export function SystemMonitorSection({
  snapshot,
  warnThreshold,
  criticalThreshold,
  collapsed,
  onToggleCollapse,
}: SystemMonitorSectionProps) {
  const [scope, setScope] = useState<ScopeMode>("all");
  const [sortBy, setSortBy] = useState<SortMode>("cpu");

  const cpuPct = snapshot ? Math.min(100, Math.max(0, snapshot.cpuPercent)) : 0;
  const memPct = snapshot ? Math.min(100, Math.max(0, snapshot.memoryPercent)) : 0;
  const cpuTone = getThresholdTone(cpuPct, warnThreshold, criticalThreshold);
  const memTone = getThresholdTone(memPct, warnThreshold, criticalThreshold);

  const visibleProcesses: ProcessUsageItem[] = (() => {
    if (!snapshot) return [];
    if (scope === "ai") {
      const list = [...snapshot.aiProcesses];
      list.sort((a, b) =>
        sortBy === "mem"
          ? b.memoryBytes - a.memoryBytes || b.cpuPercent - a.cpuPercent
          : b.cpuPercent - a.cpuPercent || b.memoryBytes - a.memoryBytes,
      );
      return list.slice(0, 5);
    }
    return (sortBy === "mem" ? snapshot.topMemProcesses : snapshot.topCpuProcesses).slice(
      0,
      5,
    );
  })();

  const maxBarMetric = (() => {
    if (visibleProcesses.length === 0) return 1;
    if (sortBy === "mem") {
      return Math.max(...visibleProcesses.map((p) => p.memoryBytes), 1);
    }
    return Math.max(...visibleProcesses.map((p) => p.cpuPercent), 1);
  })();

  return (
    <section className="sysmon-section" aria-label="PC 프로세스 점유율">
      <button
        type="button"
        className="sysmon-header"
        onClick={onToggleCollapse}
        aria-expanded={!collapsed}
      >
        <div className="sysmon-title-group">
          <Cpu size={14} className="sysmon-icon" />
          <span className="sysmon-title">PC 프로세스 점유율</span>
        </div>

        <div className="sysmon-header-right">
          {snapshot && (
            <div className="sysmon-header-pills">
              <span className={`sysmon-mini-pill tone-${cpuTone}`}>
                CPU {Math.round(cpuPct)}%
              </span>
              <span className={`sysmon-mini-pill tone-${memTone}`}>
                RAM {Math.round(memPct)}%
              </span>
            </div>
          )}
          <span className="expand-chevron" aria-hidden="true">
            {collapsed ? <ChevronRight size={15} /> : <ChevronDown size={15} />}
          </span>
        </div>
      </button>

      {!collapsed && (
        <div className="sysmon-body">
          {!snapshot ? (
            <div className="muted-note">PC 리소스 측정 중...</div>
          ) : (
            <>
              <div className="sysmon-gauges">
                <div className="sysmon-gauge-card">
                  <div className="sysmon-gauge-top">
                    <span className="sysmon-gauge-label">
                      CPU <small>{snapshot.logicalCores}코어</small>
                    </span>
                    <span className={`sysmon-gauge-val tone-${cpuTone}`}>
                      {cpuPct.toFixed(1)}%
                    </span>
                  </div>
                  <div
                    className="progress-track is-thin"
                    role="progressbar"
                    aria-valuenow={Math.round(cpuPct)}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-label="전체 CPU 점유율"
                  >
                    <div
                      className={`progress-fill tone-${cpuTone}`}
                      style={{ width: `${Math.max(2, cpuPct)}%` }}
                    />
                  </div>
                </div>

                <div className="sysmon-gauge-card">
                  <div className="sysmon-gauge-top">
                    <span className="sysmon-gauge-label">
                      메모리{" "}
                      <small>
                        {formatMemoryPairGb(
                          snapshot.memoryUsedBytes,
                          snapshot.memoryTotalBytes,
                        )}
                      </small>
                    </span>
                    <span className={`sysmon-gauge-val tone-${memTone}`}>
                      {memPct.toFixed(0)}%
                    </span>
                  </div>
                  <div
                    className="progress-track is-thin"
                    role="progressbar"
                    aria-valuenow={Math.round(memPct)}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-label="전체 메모리 점유율"
                  >
                    <div
                      className={`progress-fill tone-${memTone}`}
                      style={{ width: `${Math.max(2, memPct)}%` }}
                    />
                  </div>
                </div>
              </div>

              <div className="sysmon-toolbar">
                <div className="sysmon-seg-group" role="tablist" aria-label="프로세스 범위">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={scope === "all"}
                    className={`sysmon-seg-btn ${scope === "all" ? "is-active" : ""}`}
                    onClick={() => setScope("all")}
                  >
                    전체 상위
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={scope === "ai"}
                    className={`sysmon-seg-btn ${scope === "ai" ? "is-active" : ""}`}
                    onClick={() => setScope("ai")}
                  >
                    AI 조교 ({snapshot.aiProcesses.length})
                  </button>
                </div>

                <div className="sysmon-seg-group" role="tablist" aria-label="정렬 기준">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={sortBy === "cpu"}
                    className={`sysmon-seg-btn ${sortBy === "cpu" ? "is-active" : ""}`}
                    onClick={() => setSortBy("cpu")}
                  >
                    CPU순
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={sortBy === "mem"}
                    className={`sysmon-seg-btn ${sortBy === "mem" ? "is-active" : ""}`}
                    onClick={() => setSortBy("mem")}
                  >
                    메모리순
                  </button>
                </div>
              </div>

              {visibleProcesses.length === 0 ? (
                <div className="muted-note">실행 중인 AI 조교 프로세스가 없습니다.</div>
              ) : (
                <div className="sysmon-proc-list">
                  {visibleProcesses.map((proc) => {
                    const metric = sortBy === "mem" ? proc.memoryBytes : proc.cpuPercent;
                    const fillWidth = Math.min(
                      100,
                      Math.max(4, Math.round((metric / maxBarMetric) * 100)),
                    );
                    const procTone = getThresholdTone(
                      proc.cpuPercent,
                      warnThreshold,
                      criticalThreshold,
                    );
                    return (
                      <div
                        className="sysmon-proc-row"
                        key={proc.key}
                        title={`${proc.displayName} (${proc.rawName}${
                          proc.processCount > 1 ? ` · ${proc.processCount}개 프로세스` : ""
                        }) — CPU ${proc.cpuPercent.toFixed(1)}% / RAM ${formatMemoryBytes(
                          proc.memoryBytes,
                        )} (${proc.memoryPercent.toFixed(1)}%)`}
                      >
                        <div
                          className={`sysmon-proc-fill ${
                            proc.isAiAssistant ? "is-ai" : ""
                          }`}
                          style={{ width: `${fillWidth}%` }}
                        />
                        <div className="sysmon-proc-left">
                          <span className="sysmon-proc-name">{proc.displayName}</span>
                          {proc.processCount > 1 && (
                            <span className="sysmon-proc-count">
                              ×{proc.processCount}
                            </span>
                          )}
                          {proc.isSelf ? (
                            <span className="sysmon-proc-tag is-self">팝업</span>
                          ) : proc.isAiAssistant && scope === "all" ? (
                            <span className="sysmon-proc-tag is-ai">AI</span>
                          ) : null}
                        </div>

                        <div className="sysmon-proc-metrics">
                          <span
                            className={`sysmon-metric-cpu ${
                              sortBy === "cpu" ? "is-primary" : ""
                            } ${procTone !== "ok" ? `tone-${procTone}` : ""}`}
                          >
                            {proc.cpuPercent.toFixed(1)}%
                          </span>
                          <span
                            className={`sysmon-metric-mem ${
                              sortBy === "mem" ? "is-primary" : ""
                            }`}
                          >
                            {formatMemoryBytes(proc.memoryBytes)}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              <div className="sysmon-footer-meta">
                <span>
                  AI 조교 합계: CPU {snapshot.aiCpuPercent.toFixed(1)}% ·{" "}
                  {formatMemoryBytes(snapshot.aiMemoryBytes)}
                </span>
                <span>총 {snapshot.totalProcesses}개 프로세스</span>
              </div>
            </>
          )}
        </div>
      )}
    </section>
  );
}
