import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  type AppSettings,
  DEFAULT_SETTINGS,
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

export async function hideToTray(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("hide_to_tray");
}

export async function sendTestNotification(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("send_test_notification");
}

export async function subscribeTrayEvents(
  onRefresh: () => void,
  onSettingsUpdated: (settings: AppSettings) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlistenRefresh = await listen("usage:refresh", () => onRefresh());
  const unlistenSettings = await listen<AppSettings>("settings:updated", (e) => {
    if (e.payload) onSettingsUpdated(e.payload);
  });
  return () => {
    unlistenRefresh();
    unlistenSettings();
  };
}
