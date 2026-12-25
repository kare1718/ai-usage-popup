import type { SystemResourceSnapshot, UsageDashboard } from "../types";

export function formatTokens(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0";
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(n >= 100_000 ? 0 : 1)}K`;
  return String(Math.round(n));
}

export function formatMemoryBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0MB";
  const gib = bytes / (1024 * 1024 * 1024);
  if (gib >= 1) {
    return `${gib.toFixed(gib >= 10 ? 1 : 2)}GB`;
  }
  const mib = bytes / (1024 * 1024);
  return `${Math.max(1, Math.round(mib))}MB`;
}

export function formatMemoryPairGb(usedBytes: number, totalBytes: number): string {
  if (!Number.isFinite(totalBytes) || totalBytes <= 0) return "0 / 0GB";
  const gib = 1024 * 1024 * 1024;
  return `${(usedBytes / gib).toFixed(1)} / ${(totalBytes / gib).toFixed(0)}GB`;
}

export function formatUsd(amount: number): string {
  if (!Number.isFinite(amount) || amount <= 0) return "$0.00";
  if (amount < 0.01) return "<$0.01";
  const digits = amount >= 1000 ? 0 : amount >= 100 ? 1 : 2;
  return `$${amount.toLocaleString("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })}`;
}

export function formatKrw(amount: number): string {
  if (!Number.isFinite(amount) || amount <= 0) return "₩0";
  return `₩${Math.round(amount).toLocaleString("ko-KR")}`;
}

export function formatCompactKrw(amount: number): string {
  if (!Number.isFinite(amount) || amount <= 0) return "₩0";
  if (amount >= 10_000) {
    return `₩${(amount / 10_000).toFixed(1)}만`;
  }
  return `₩${Math.round(amount).toLocaleString("ko-KR")}`;
}

export function formatResetCountdown(iso?: string | null, nowMs = Date.now()): string {
  if (!iso) return "";
  const target = Date.parse(iso);
  if (!Number.isFinite(target)) return "";
  const diffSec = Math.floor((target - nowMs) / 1000);
  if (diffSec <= 0) return "곧 리셋";

  const days = Math.floor(diffSec / 86400);
  const hours = Math.floor((diffSec % 86400) / 3600);
  const mins = Math.floor((diffSec % 3600) / 60);

  if (days > 0) {
    return `${days}일 ${hours}시간 후`;
  }
  if (hours > 0) {
    return mins > 0 ? `${hours}시간 ${mins}분 후` : `${hours}시간 후`;
  }
  return `${Math.max(1, mins)}분 후`;
}

export function formatRelativeTime(iso?: string | null, nowMs = Date.now()): string {
  if (!iso) return "";
  const ts = Date.parse(iso);
  if (!Number.isFinite(ts)) return "";
  const diffSec = Math.max(0, Math.floor((nowMs - ts) / 1000));
  if (diffSec < 30) return "방금";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}분 전`;
  return `${Math.floor(diffSec / 3600)}시간 전`;
}

export type Tone = "ok" | "warn" | "critical";

export function getThresholdTone(
  usedPercent: number,
  warnThreshold: number,
  criticalThreshold: number,
): Tone {
  if (usedPercent >= criticalThreshold) return "critical";
  if (usedPercent >= warnThreshold) return "warn";
  return "ok";
}

export function getProviderAccent(id: string): string {
  switch (id) {
    case "claude":
      return "#D97757";
    case "codex":
      return "#10B981";
    case "antigravity":
      return "#3182F6";
    case "gemini":
      return "#60A5FA";
    case "grok":
      return "#F97316";
    case "copilot":
      return "#06B6D4";
    default:
      return "#94A3B8";
  }
}

export function getProviderShortCode(id: string): string {
  switch (id) {
    case "claude":
      return "C";
    case "codex":
      return "X";
    case "antigravity":
      return "A";
    case "gemini":
      return "Gm";
    case "grok":
      return "Gk";
    case "copilot":
      return "Cp";
    default:
      return id.slice(0, 1).toUpperCase();
  }
}

export function buildClipboardSummary(
  dashboard: UsageDashboard,
  displayMode: "used" | "remaining",
  systemResources?: SystemResourceSnapshot | null,
): string {
  const lines = ["[TEAM 강인 AI 조교들 사용량 현황]"];
  if (systemResources) {
    lines.push(
      `• PC 리소스: CPU ${Math.round(systemResources.cpuPercent)}% / RAM ${Math.round(systemResources.memoryPercent)}% (${formatMemoryPairGb(systemResources.memoryUsedBytes, systemResources.memoryTotalBytes)})`,
    );
  }
  for (const p of dashboard.providers) {
    if (p.windows.length > 0) {
      const parts = p.windows.map((w) => {
        const val =
          displayMode === "remaining"
            ? `${Math.max(0, Math.round(100 - w.usedPercent))}% 남음`
            : `${Math.round(w.usedPercent)}%`;
        return `${w.label} ${val}`;
      });
      lines.push(`• ${p.name}${p.plan ? ` (${p.plan})` : ""}: ${parts.join(" / ")}`);
    } else if (p.todayTokens > 0) {
      lines.push(`• ${p.name}: 오늘 ${formatTokens(p.todayTokens)} tok`);
    }
  }
  if (dashboard.serviceApi.configured && dashboard.serviceApi.status === "ok") {
    lines.push(
      `• 운영 API (${dashboard.serviceApi.periodLabel}): ${formatKrw(dashboard.serviceApi.totalCostKrw)} (${formatUsd(dashboard.serviceApi.totalCostUsd)})`,
    );
  }
  return lines.join("\n");
}
