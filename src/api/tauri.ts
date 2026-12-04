import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  type AppSettings,
  DEFAULT_SETTINGS,
  type ProviderActivity,
  type TaskCompletedEvent,
  type UsageDashboard,
  createPreviewDashboard,
} from "../types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

let previewSettings: AppSettings = { ...DEFAULT_SETTINGS };

export async function fetchAllUsage(force = false): Promise<UsageDashboard> {
  if (!isTauriRuntime()) {
    return createPreviewDashboard();
  }
  return invoke<UsageDashboard>("fetch_all_usage", { force });
}

export async function refreshProviderToken(providerId: string): Promise<UsageDashboard> {
  if (!isTauriRuntime()) {
    return createPreviewDashboard();
  }
  return invoke<UsageDashboard>("refresh_provider_token", { providerId });
}

export async function getSettings(): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    return previewSettings;
  }
  return invoke<AppSettings>("get_settings");
}

export async function saveSettings(settings: AppSettings): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    previewSettings = { ...settings };
    return previewSettings;
  }
  return invoke<AppSettings>("save_settings", { settings });
}

export async function saveSecret(
  keyName: "custom_server_auth" | "anthropic_admin_key" | "openai_admin_key",
  value: string,
): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    const cfg = { ...previewSettings.serviceApiConfig };
    if (keyName === "custom_server_auth") cfg.hasCustomAuthSecret = value.trim().length > 0;
    if (keyName === "anthropic_admin_key") cfg.hasAnthropicAdminKey = value.trim().length > 0;
    if (keyName === "openai_admin_key") cfg.hasOpenaiAdminKey = value.trim().length > 0;
    previewSettings = { ...previewSettings, serviceApiConfig: cfg };
    return previewSettings;
  }
  return invoke<AppSettings>("save_secret", { keyName, value });
}

export async function deleteSecret(
  keyName: "custom_server_auth" | "anthropic_admin_key" | "openai_admin_key",
): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    return saveSecret(keyName, "");
  }
  return invoke<AppSettings>("delete_secret", { keyName });
}

export async function setAlwaysOnTop(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    previewSettings = { ...previewSettings, alwaysOnTop: enabled };
    return;
  }
  await invoke("set_always_on_top", { enabled });
}

export async function setWindowSize(width: number, height: number): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("set_window_size", { width, height });
}

export async function dockToEdge(edge: "left" | "right" | "bottom_right"): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    const dockedEdge = edge === "left" ? "left" : "right";
    previewSettings = { ...previewSettings, dockedEdge };
    return previewSettings;
  }
  return invoke<AppSettings>("dock_to_edge", { edge });
}

export async function setEdgePeek(
  peeking: boolean,
  fullWidth: number,
  fullHeight: number,
): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("set_edge_peek", { peeking, fullWidth, fullHeight });
}

export async function hideToTray(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("hide_to_tray");
}

export async function sendTestNotification(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("send_test_notification");
}

export async function launchCliSetup(providerId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("launch_cli_setup", { providerId });
}

export async function fetchLiveActivities(): Promise<Record<string, ProviderActivity>> {
  if (!isTauriRuntime()) {
    const now = new Date().toISOString();
    return {
      claude: {
        providerId: "claude",
        state: "working",
        sessions: [
          {
            id: "claude:sess-1",
            state: "working",
            project: "academy-manager",
            sessionName: "로그인 화면 개선 및 버그 수정",
            updatedAt: now,
          },
          {
            id: "claude:sess-2",
            state: "done",
            project: "ai-usage-popup",
            sessionName: "자동 업데이트 기능 구현",
            updatedAt: now,
          },
        ],
        updatedAt: now,
      },
      codex: {
        providerId: "codex",
        state: "working",
        sessions: [
          {
            id: "codex:thread-1",
            state: "working",
            project: "space-scheduler",
            sessionName: "예약 충돌 검사 리팩터링",
            updatedAt: now,
          },
        ],
        updatedAt: now,
      },
      antigravity: {
        providerId: "antigravity",
        state: "done",
        sessions: [
          {
            id: "antigravity:conv-1",
            state: "done",
            project: null,
            sessionName: "도트 캐릭터 및 팀 강인 로고 적용",
            updatedAt: now,
          },
        ],
        updatedAt: now,
      },
    };
  }
  return invoke<Record<string, ProviderActivity>>("fetch_live_activities");
}

export interface AvailableUpdate {
  version: string;
  body?: string;
  handle: Update;
}

export async function checkForAppUpdate(): Promise<AvailableUpdate | null> {
  if (!isTauriRuntime()) return null;
  const update = await check();
  if (!update) return null;
  return {
    version: update.version,
    body: update.body ?? undefined,
    handle: update,
  };
}

export async function installAppUpdate(
  update: AvailableUpdate,
  onProgress?: (percent: number | null) => void,
): Promise<void> {
  if (!isTauriRuntime()) return;
  let downloaded = 0;
  let total = 0;
  await update.handle.downloadAndInstall((event) => {
    if (event.event === "Started") {
      total = event.data.contentLength ?? 0;
      onProgress?.(0);
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      if (total > 0) {
        onProgress?.(Math.min(99, Math.round((downloaded / total) * 100)));
      } else {
        onProgress?.(null);
      }
    } else if (event.event === "Finished") {
      onProgress?.(100);
    }
  });
  await relaunch();
}

export async function subscribeTrayEvents(
  onRefresh: () => void,
  onSettingsUpdated: (settings: AppSettings) => void,
  onCheckUpdate: () => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlistenRefresh = await listen("usage:refresh", () => onRefresh());
  const unlistenSettings = await listen<AppSettings>("settings:updated", (e) => {
    if (e.payload) onSettingsUpdated(e.payload);
  });
  const unlistenUpdate = await listen("app:check-update", () => onCheckUpdate());
  return () => {
    unlistenRefresh();
    unlistenSettings();
    unlistenUpdate();
  };
}

export async function subscribeActivityEvents(
  onUpdated: (activities: Record<string, ProviderActivity>) => void,
  onCompleted: (event: TaskCompletedEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlistenUpdated = await listen<Record<string, ProviderActivity>>(
    "activity:updated",
    (e) => {
      if (e.payload) onUpdated(e.payload);
    },
  );
  const unlistenCompleted = await listen<TaskCompletedEvent>("activity:completed", (e) => {
    if (e.payload) onCompleted(e.payload);
  });
  return () => {
    unlistenUpdated();
    unlistenCompleted();
  };
}
