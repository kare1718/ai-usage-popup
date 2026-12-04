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
  id: "claude" | "codex" | "gemini" | "copilot" | string;
  name: string;
  status: ProviderStatus;
  source: string;
  plan?: string | null;
  windows: QuotaWindow[];
  todayTokens: number;
  todayCostUsd?: number | null;
  todayRequests: number;
  weekTokens: number;
  weekCostUsd?: number | null;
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
  copilot: boolean;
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
  snapToEdges: boolean;
  edgeAutoHide: boolean;
  dockedEdge: "none" | "left" | "right";
  displayMode: "used" | "remaining";
  fontSize: "normal" | "large";
  hideUnconfigured: boolean;
  windowX?: number | null;
  windowY?: number | null;
  enabledProviders: EnabledProviders;
  serviceApiConfig: ServiceApiConfig;
}

export const APP_VERSION = "0.2.2";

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
  snapToEdges: true,
  edgeAutoHide: false,
  dockedEdge: "right",
  displayMode: "used",
  fontSize: "normal",
  hideUnconfigured: false,
  windowX: null,
  windowY: null,
  enabledProviders: {
    claude: true,
    codex: true,
    gemini: true,
    copilot: true,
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
  const in6d = new Date(now.getTime() + 149 * 3600 * 1000).toISOString();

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
          { label: "주간", usedPercent: 68, resetsAt: in3d, windowMinutes: 10080 },
        ],
        todayTokens: 3_200_000,
        todayCostUsd: 5.8,
        todayRequests: 20,
        weekTokens: 48_500_000,
        weekCostUsd: 89.2,
        monthTokens: 192_000_000,
        monthCostUsd: 342.5,
        detail: "인증 소스: 자격 증명 관리자 · 토큰 집계는 프롬프트 캐시 읽기 포함",
        fetchedAt: now.toISOString(),
      },
      {
        id: "codex",
        name: "OpenAI Codex",
        status: "ok",
        source: "Codex API",
        plan: "Pro",
        windows: [
          { label: "주간", usedPercent: 18, resetsAt: in6d, windowMinutes: 10080 },
        ],
        todayTokens: 920_000,
        todayCostUsd: 1.45,
        todayRequests: 14,
        weekTokens: 6_400_000,
        weekCostUsd: 11.2,
        monthTokens: 18_700_000,
        monthCostUsd: 32.1,
        detail: null,
        fetchedAt: now.toISOString(),
      },
      {
        id: "gemini",
        name: "Antigravity",
        status: "ok",
        source: "agy CLI",
        plan: "Pro",
        windows: [
          { label: "Gemini 5시간", usedPercent: 28, resetsAt: in2h, windowMinutes: 300 },
          { label: "Gemini 주간", usedPercent: 44, resetsAt: in3d, windowMinutes: 10080 },
        ],
        todayTokens: 0,
        todayCostUsd: null,
        todayRequests: 0,
        weekTokens: 0,
        weekCostUsd: null,
        monthTokens: 0,
        monthCostUsd: null,
        detail: "공식 agy CLI 조회 결과 (자동 반복 폴링 미사용)",
        fetchedAt: now.toISOString(),
      },
      {
        id: "copilot",
        name: "GitHub Copilot",
        status: "ok",
        source: "Copilot API",
        plan: "Pro",
        windows: [
          { label: "프리미엄(월간)", usedPercent: 31, resetsAt: in6d, windowMinutes: 43200 },
        ],
        todayTokens: 0,
        todayCostUsd: null,
        todayRequests: 0,
        weekTokens: 0,
        weekCostUsd: null,
        monthTokens: 0,
        monthCostUsd: null,
        detail: "프리미엄 잔여 207/300",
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
