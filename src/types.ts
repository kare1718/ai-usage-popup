export interface QuotaWindow {
  label: string;
  usedPercent: number;
  resetsAt?: string | null;
  windowMinutes?: number | null;
}

export type ProviderStatus =
  | "loading"
  | "ok"
  | "local_only"
  | "expired"
  | "not_configured"
  | "rate_limited"
  | "error";

export interface ProviderUsage {
  id:
    "claude" | "codex" | "antigravity" | "gemini" | "grok" | "copilot" | string;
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
  calls: number | null;
  costUsd: number;
  costKrw: number;
}

export interface ServiceApiUsage {
  configured: boolean;
  mode: "none" | "custom_server" | "provider_admin" | string;
  status: "ok" | "not_configured" | "error" | string;
  periodLabel: string;
  totalCalls: number | null;
  totalTokens: number | null;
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
  antigravity: boolean;
  gemini: boolean;
  grok: boolean;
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

export interface SessionActivity {
  id: string;
  state: "working" | "done" | string;
  project?: string | null;
  sessionName: string;
  updatedAt: string;
  completionToken?: string | null;
}

export interface ProviderActivity {
  providerId: string;
  state: "working" | "done" | string;
  sessions: SessionActivity[];
  updatedAt: string;
}

export interface TaskCompletedEvent {
  providerId: string;
  providerName: string;
  project?: string | null;
  sessionName: string;
  completedAt: string;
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
  showMascots: boolean;
  characterMotion: "system" | "on" | "off";
  nicknames?: Record<string, string>;
  autoUpdate: boolean;
  autoReconnect: boolean;
  showLiveActivity: boolean;
  showSystemMonitor: boolean;
  notifyTaskComplete: boolean;
  notificationTitles: boolean;
  hideUnconfigured: boolean;
  windowX?: number | null;
  windowY?: number | null;
  enabledProviders: EnabledProviders;
  serviceApiConfig: ServiceApiConfig;
}

export const APP_VERSION = "1.0.3";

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
  displayMode: "remaining",
  fontSize: "normal",
  showMascots: true,
  characterMotion: "system",
  nicknames: {},
  autoUpdate: true,
  autoReconnect: true,
  showLiveActivity: true,
  showSystemMonitor: true,
  notifyTaskComplete: true,
  notificationTitles: true,
  hideUnconfigured: false,
  windowX: null,
  windowY: null,
  enabledProviders: {
    claude: true,
    codex: true,
    antigravity: true,
    gemini: true,
    grok: true,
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
          {
            label: "5시간",
            usedPercent: 42,
            resetsAt: in2h,
            windowMinutes: 300,
          },
          {
            label: "주간",
            usedPercent: 68,
            resetsAt: in3d,
            windowMinutes: 10080,
          },
        ],
        todayTokens: 3_200_000,
        todayCostUsd: 5.8,
        todayRequests: 20,
        weekTokens: 48_500_000,
        weekCostUsd: 89.2,
        monthTokens: 192_000_000,
        monthCostUsd: 342.5,
        detail:
          "인증 소스: 자격 증명 관리자 · 토큰 집계는 프롬프트 캐시 읽기 포함",
        fetchedAt: now.toISOString(),
      },
      {
        id: "codex",
        name: "OpenAI Codex",
        status: "ok",
        source: "Codex API",
        plan: "Pro",
        windows: [
          {
            label: "주간",
            usedPercent: 18,
            resetsAt: in6d,
            windowMinutes: 10080,
          },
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
        id: "antigravity",
        name: "Antigravity",
        status: "ok",
        source: "agy CLI",
        plan: "Pro",
        windows: [
          {
            label: "Gemini 5시간",
            usedPercent: 28,
            resetsAt: in2h,
            windowMinutes: 300,
          },
          {
            label: "Gemini 주간",
            usedPercent: 44,
            resetsAt: in3d,
            windowMinutes: 10080,
          },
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
        id: "gemini",
        name: "Gemini",
        status: "ok",
        source: "Gemini API",
        plan: "Workspace",
        windows: [
          {
            label: "Pro 한도",
            usedPercent: 35,
            resetsAt: in2h,
            windowMinutes: 1440,
          },
          {
            label: "Flash 한도",
            usedPercent: 12,
            resetsAt: in2h,
            windowMinutes: 1440,
          },
        ],
        todayTokens: 410_000,
        todayCostUsd: 0.32,
        todayRequests: 11,
        weekTokens: 2_900_000,
        weekCostUsd: 2.1,
        monthTokens: 11_400_000,
        monthCostUsd: 8.4,
        detail: "Gemini CLI OAuth 실시간 한도 조회",
        fetchedAt: now.toISOString(),
      },
      {
        id: "grok",
        name: "Grok",
        status: "ok",
        source: "Grok CLI API",
        plan: "SuperGrok",
        windows: [
          {
            label: "주간 크레딧",
            usedPercent: 78,
            resetsAt: in3d,
            windowMinutes: 10080,
          },
        ],
        todayTokens: 640_000,
        todayCostUsd: 0.9,
        todayRequests: 9,
        weekTokens: 4_800_000,
        weekCostUsd: 6.4,
        monthTokens: 14_200_000,
        monthCostUsd: 19.8,
        detail: "Grok Build 58% · Grok Chat 20% · 충전 잔액 $14.46",
        fetchedAt: now.toISOString(),
      },
      {
        id: "copilot",
        name: "GitHub Copilot",
        status: "ok",
        source: "Copilot API",
        plan: "Pro",
        windows: [
          {
            label: "프리미엄(월간)",
            usedPercent: 31,
            resetsAt: in6d,
            windowMinutes: 43200,
          },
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
        { label: "질문 답변", calls: 510, costUsd: 14.2, costKrw: 19596 },
        { label: "문항 생성", calls: 320, costUsd: 6.1, costKrw: 8418 },
        { label: "문자 작성", calls: 590, costUsd: 4.21, costKrw: 5813 },
      ],
      detail: null,
      fetchedAt: now.toISOString(),
    },
  };
}

export interface ProcessUsageItem {
  key: string;
  displayName: string;
  rawName: string;
  processCount: number;
  cpuPercent: number;
  memoryBytes: number;
  memoryPercent: number;
  isAiAssistant: boolean;
  isSelf: boolean;
}

export interface SystemResourceSnapshot {
  cpuPercent: number;
  logicalCores: number;
  memoryUsedBytes: number;
  memoryTotalBytes: number;
  memoryPercent: number;
  totalProcesses: number;
  aiCpuPercent: number;
  aiMemoryBytes: number;
  topCpuProcesses: ProcessUsageItem[];
  topMemProcesses: ProcessUsageItem[];
  aiProcesses: ProcessUsageItem[];
  sampledAt: string;
}
