export interface QuotaWindow {
  label: string;
  usedPercent: number;
  resetsAt?: string | null;
  windowMinutes?: number | null;
}

export type ProviderStatus =
  | "ok"
  | "local_only"
  | "expired"
  | "not_configured"
  | "rate_limited"
  | "error";

export interface ProviderUsage {
  id: "claude" | "codex" | "gemini" | string;
  name: string;
  status: ProviderStatus;
  source: string;
  plan?: string | null;
  windows: QuotaWindow[];
  todayTokens: number;
  todayCostUsd?: number | null;
  todayRequests: number;
  monthTokens: number;
  monthCostUsd?: number | null;
  detail?: string | null;
  fetchedAt: string;
}

export interface CostBreakdownItem {
  label: string;
  calls: number;
  costUsd: number;
  costKrw: number;
}

export interface ServiceApiUsage {
  configured: boolean;
  mode: "none" | "custom_server" | "provider_admin" | string;
  status: "ok" | "not_configured" | "error" | string;
  periodLabel: string;
  totalCalls: number;
  totalTokens: number;
  totalCostUsd: number;
  totalCostKrw: number;
  fxRate: number;
  breakdown: CostBreakdownItem[];
  detail?: string | null;
  fetchedAt: string;
}

export interface UsageDashboard {
  providers: ProviderUsage[];
  serviceApi: ServiceApiUsage;
  fetchedAt: string;
}

export interface EnabledProviders {
  claude: boolean;
  codex: boolean;
  gemini: boolean;
}

export interface ServiceApiConfig {
  mode: "none" | "custom_server" | "provider_admin";
  customServerUrl: string;
  customServerPeriod: "1d" | "7d" | "30d";
  customAuthHeaderName: string;
  hasCustomAuthSecret: boolean;
  hasAnthropicAdminKey: boolean;
  hasOpenaiAdminKey: boolean;
}

export interface AppSettings {
  alwaysOnTop: boolean;
  opacity: number;
  compactMode: boolean;
  pollIntervalSec: number;
  warnThreshold: number;
  criticalThreshold: number;
  notificationsEnabled: boolean;
  autostart: boolean;
  shortcut: string;
  fxRate: number;
  showServiceApi: boolean;
  enabledProviders: EnabledProviders;
  serviceApiConfig: ServiceApiConfig;
}

export const DEFAULT_SETTINGS: AppSettings = {
  alwaysOnTop: true,
  opacity: 0.94,
  compactMode: false,
  pollIntervalSec: 180,
  warnThreshold: 75,
  criticalThreshold: 90,
  notificationsEnabled: true,
  autostart: false,
  shortcut: "CommandOrControl+Shift+U",
  fxRate: 1380,
  showServiceApi: true,
  enabledProviders: {
    claude: true,
    codex: true,
    gemini: true,
  },
  serviceApiConfig: {
    mode: "none",
    customServerUrl: "",
    customServerPeriod: "30d",
    customAuthHeaderName: "Authorization",
    hasCustomAuthSecret: false,
    hasAnthropicAdminKey: false,
    hasOpenaiAdminKey: false,
  },
};

export function createPreviewDashboard(): UsageDashboard {
  const now = new Date();
  const in2h = new Date(now.getTime() + 135 * 60 * 1000).toISOString();
  const in3d = new Date(now.getTime() + 76 * 3600 * 1000).toISOString();
  const in4h = new Date(now.getTime() + 245 * 60 * 1000).toISOString();

  return {
    fetchedAt: now.toISOString(),
    providers: [
      {
        id: "claude",
        name: "Claude Code",
        status: "ok",
        source: "OAuth API",
        plan: "Max",
        windows: [
          { label: "5시간", usedPercent: 42, resetsAt: in2h, windowMinutes: 300 },
          { label: "주간", usedPercent: 78, resetsAt: in3d, windowMinutes: 10080 },
        ],
        todayTokens: 1_840_000,
        todayCostUsd: 3.62,
        todayRequests: 48,
        monthTokens: 34_200_000,
        monthCostUsd: 64.8,
        detail: null,
        fetchedAt: now.toISOString(),
      },
      {
        id: "codex",
        name: "OpenAI Codex",
        status: "ok",
        source: "Codex API",
        plan: "Plus",
        windows: [
          { label: "5시간", usedPercent: 24, resetsAt: in4h, windowMinutes: 300 },
          { label: "주간", usedPercent: 51, resetsAt: in3d, windowMinutes: 10080 },
        ],
        todayTokens: 920_000,
        todayCostUsd: 1.45,
        todayRequests: 19,
        monthTokens: 12_700_000,
        monthCostUsd: 21.1,
        detail: null,
        fetchedAt: now.toISOString(),
      },
      {
        id: "gemini",
        name: "Gemini CLI",
        status: "local_only",
        source: "로컬 세션",
        plan: null,
        windows: [],
        todayTokens: 410_000,
        todayCostUsd: 0.19,
        todayRequests: 14,
        monthTokens: 6_300_000,
        monthCostUsd: 2.95,
        detail: "~/.gemini/tmp 로컬 세션 토큰 집계 기준",
        fetchedAt: now.toISOString(),
      },
    ],
    serviceApi: {
      configured: true,
      mode: "custom_server",
      status: "ok",
      periodLabel: "최근 30일",
      totalCalls: 1420,
      totalTokens: 3_850_000,
      totalCostUsd: 24.51,
      totalCostKrw: 33827,
      fxRate: 1380,
      breakdown: [
        { label: "qna_deep_answer", calls: 510, costUsd: 14.2, costKrw: 19596 },
        { label: "question_gen", calls: 320, costUsd: 6.1, costKrw: 8418 },
        { label: "sms_assist", calls: 590, costUsd: 4.21, costKrw: 5813 },
      ],
      detail: null,
      fetchedAt: now.toISOString(),
    },
  };
}
