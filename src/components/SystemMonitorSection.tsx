import { useEffect, useState } from "react";
import { ChevronRight, Cpu, X } from "lucide-react";
import type { SystemResourceSnapshot } from "../types";
import { fetchSystemResources } from "../api/tauri";
import { formatMemoryBytes, formatMemoryPairGb } from "../utils/format";

type Status = { snapshot: SystemResourceSnapshot | null; failed: boolean };
const waiting: Status = { snapshot: null, failed: false };

export function useSystemResources(enabled: boolean) {
  const [status, setStatus] = useState<Status>(waiting);
  useEffect(() => {
    if (!enabled) {
      setStatus(waiting);
      return;
    }
    let cancelled = false;
    let busy = false;
    async function sample() {
      if (cancelled || busy || document.hidden) return;
      busy = true;
      try {
        const snapshot = await fetchSystemResources();
        if (!cancelled) setStatus({ snapshot, failed: false });
      } catch {
        if (!cancelled) setStatus({ snapshot: null, failed: true });
      } finally {
        busy = false;
      }
    }
    void sample();
    const timer = window.setInterval(sample, 3000);
    document.addEventListener("visibilitychange", sample);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", sample);
    };
  }, [enabled]);
  return status;
}

const percent = (value: number) => Math.round(value) + "%";
export function SystemButton({
  snapshot: s,
  failed,
  compact,
  selected,
  onClick,
}: Status & { compact?: boolean; selected?: boolean; onClick: () => void }) {
  const label = s
    ? "CPU " + percent(s.cpuPercent) + " · RAM " + percent(s.memoryPercent)
    : failed
      ? "측정 실패"
      : "측정 중";
  return (
    <button
      className={compact ? "chip pc-mini" : "pc-quick"}
      onClick={onClick}
      title={"PC 사용량 · " + label}
      aria-label={"PC 사용량 " + label}
      aria-pressed={selected}
    >
      {compact ? (
        <>
          <Cpu size={13} />
          {s ? percent(s.cpuPercent) : "PC"}
        </>
      ) : s ? (
        <>
          <span>
            CPU <b>{percent(s.cpuPercent)}</b>
          </span>
          <span>
            RAM <b>{percent(s.memoryPercent)}</b>
          </span>
          <ChevronRight size={12} />
        </>
      ) : (
        <>PC {label}</>
      )}
    </button>
  );
}

export function SystemMonitorSection({
  snapshot: s,
  failed,
  onClose,
}: Status & { onClose: () => void }) {
  const [ai, setAi] = useState(false);
  const [byRam, setByRam] = useState(false);
  const rows = !s
    ? []
    : ai
      ? [...s.aiProcesses].sort((a, b) =>
          byRam ? b.memoryBytes - a.memoryBytes : b.cpuPercent - a.cpuPercent,
        )
      : byRam
        ? s.topMemProcesses
        : s.topCpuProcesses;
  return (
    <section
      className="pc-panel"
      aria-label="PC 사용량"
      data-sampled={s?.sampledAt}
    >
      <div className="pc-heading">
        <Cpu size={16} />
        <strong>PC 사용량</strong>
        <small>3초마다 갱신</small>
        <button className="tool" title="사무실로 돌아가기" onClick={onClose}>
          <X size={15} />
        </button>
      </div>
      {!s ? (
        <div className="empty" role="status">
          {failed
            ? "PC 사용량을 읽지 못했어요. 곧 다시 시도합니다."
            : "PC 사용량 측정 중…"}
        </div>
      ) : (
        <>
          <div className="pc-meters">
            {(
              [
                ["CPU", s.cpuPercent, s.logicalCores + "개 논리 프로세서"],
                [
                  "메모리",
                  s.memoryPercent,
                  formatMemoryPairGb(s.memoryUsedBytes, s.memoryTotalBytes),
                ],
              ] as const
            ).map(([label, value, detail]) => (
              <div key={label}>
                <div>
                  {label}
                  <strong>{percent(value)}</strong>
                </div>
                <div className="pc-rail">
                  <i style={{ width: percent(value) }} />
                </div>
                <small>{detail}</small>
              </div>
            ))}
          </div>
          <div className="pc-filter">
            <button aria-pressed={!ai} onClick={() => setAi(false)}>
              전체
            </button>
            <button aria-pressed={ai} onClick={() => setAi(true)}>
              AI만
            </button>
            <span>
              {ai
                ? "CPU " +
                  s.aiCpuPercent +
                  "% · " +
                  formatMemoryBytes(s.aiMemoryBytes)
                : "프로세스 " + s.totalProcesses + "개"}
            </span>
          </div>
          <div className="pc-line pc-sort">
            <span>{ai ? "AI 프로그램" : "사용량 상위 프로그램"}</span>
            <button aria-pressed={!byRam} onClick={() => setByRam(false)}>
              CPU{!byRam ? " ↓" : ""}
            </button>
            <button aria-pressed={byRam} onClick={() => setByRam(true)}>
              메모리{byRam ? " ↓" : ""}
            </button>
          </div>
          {rows.map((p) => (
            <div className="pc-line pc-row" key={p.key}>
              <div>
                <strong title={p.displayName}>{p.displayName}</strong>
                {p.processCount > 1 && <small>×{p.processCount}</small>}
              </div>
              <span>{p.cpuPercent.toFixed(1)}%</span>
              <span>{formatMemoryBytes(p.memoryBytes)}</span>
            </div>
          ))}
          {!rows.length && (
            <div className="empty">표시할 프로그램이 없어요.</div>
          )}
        </>
      )}
    </section>
  );
}
