import { useCallback, useEffect, useRef, useState } from "react";
import {
  Maximize2,
  Minimize2,
  Minus,
  Pin,
  PinOff,
  RefreshCw,
  Settings,
} from "lucide-react";
import {
  fetchAllUsage,
  getSettings,
  hideToTray,
  isTauriRuntime,
  refreshProviderToken,
  saveSettings,
  setAlwaysOnTop,
  setWindowSize,
  subscribeTrayEvents,
} from "./api/tauri";
import { ProviderRow } from "./components/ProviderRow";
import { ServiceApiSection } from "./components/ServiceApiSection";
import { SettingsPanel } from "./components/SettingsPanel";
import {
  type AppSettings,
  DEFAULT_SETTINGS,
  type UsageDashboard,
} from "./types";
import {
  formatCompactKrw,
  formatRelativeTime,
  formatTokens,
  getProviderAccent,
  getProviderShortCode,
  getThresholdTone,
} from "./utils/format";

const FULL_WIDTH = 344;
const COMPACT_WIDTH = 292;
const COMPACT_HEIGHT = 44;

export default function App() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [dashboard, setDashboard] = useState<UsageDashboard | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [serviceCollapsed, setServiceCollapsed] = useState(false);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [refreshingTokenId, setRefreshingTokenId] = useState<string | null>(null);

  const shellRef = useRef<HTMLDivElement | null>(null);
  const inTauri = isTauriRuntime();

  const handleRefreshToken = useCallback(async (providerId: string) => {
    setRefreshingTokenId(providerId);
    setErrorMsg(null);
    try {
      const data = await refreshProviderToken(providerId);
      setDashboard(data);
      setNowMs(Date.now());
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setRefreshingTokenId(null);
    }
  }, []);

  const loadUsage = useCallback(async (force = false) => {
    setRefreshing(true);
    setErrorMsg(null);
    try {
      const data = await fetchAllUsage(force);
      setDashboard(data);
      setNowMs(Date.now());
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setLoading(false);
      setRefreshing(false);
    }
  }, []);

  // Initial load: settings first, then usage
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const s = await getSettings();
        if (!active) return;
        setSettings(s);
      } catch {
        // Use defaults
      }
      if (active) {
        await loadUsage(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [loadUsage]);

  // Auto-poll usage
  useEffect(() => {
    const intervalMs = Math.max(60, settings.pollIntervalSec) * 1000;
    const timer = window.setInterval(() => {
      void loadUsage(false);
    }, intervalMs);
    return () => window.clearInterval(timer);
  }, [settings.pollIntervalSec, loadUsage]);

  // Local clock tick for countdowns & relative update labels (every 30s)
  useEffect(() => {
    const tick = window.setInterval(() => setNowMs(Date.now()), 30_000);
    return () => window.clearInterval(tick);
  }, []);

  // Listen for system tray menu events
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void subscribeTrayEvents(
      () => void loadUsage(true),
      (updated) => setSettings(updated),
    ).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [loadUsage]);

  // Dynamically fit the frameless Tauri window to the rendered card size
  useEffect(() => {
    if (!inTauri) return;
    if (settings.compactMode && !showSettings) {
      void setWindowSize(COMPACT_WIDTH, COMPACT_HEIGHT);
      return;
    }
    const node = shellRef.current;
    if (!node) return;

    const syncSize = () => {
      const rect = node.getBoundingClientRect();
      const targetHeight = Math.min(640, Math.max(120, Math.ceil(rect.height) + 2));
      void setWindowSize(FULL_WIDTH, targetHeight);
    };

    syncSize();
    const observer = new ResizeObserver(() => syncSize());
    observer.observe(node);
    return () => observer.disconnect();
  }, [inTauri, settings.compactMode, showSettings, dashboard, expandedId, serviceCollapsed]);

  async function handleTogglePin() {
    const next = !settings.alwaysOnTop;
    setSettings((prev) => ({ ...prev, alwaysOnTop: next }));
    try {
      await setAlwaysOnTop(next);
    } catch {
      // Revert if OS call failed
      setSettings((prev) => ({ ...prev, alwaysOnTop: !next }));
    }
  }

  async function handleToggleCompact() {
    const nextSettings: AppSettings = {
      ...settings,
      compactMode: !settings.compactMode,
    };
    setSettings(nextSettings);
    try {
      await saveSettings(nextSettings);
    } catch {
      // Non-fatal
    }
  }

  async function handleSaveSettings(next: AppSettings) {
    const saved = await saveSettings(next);
    setSettings(saved);
    await loadUsage(true);
  }

  // Overall health indicator dot
  const overallTone = (() => {
    if (!dashboard) return "ok";
    let worst: "ok" | "warn" | "critical" = "ok";
    for (const p of dashboard.providers) {
      for (const w of p.windows) {
        const t = getThresholdTone(
          w.usedPercent,
          settings.warnThreshold,
          settings.criticalThreshold,
        );
        if (t === "critical") return "critical";
        if (t === "warn") worst = "warn";
      }
    }
    return worst;
  })();

  const shellStyle = {
    "--hud-opacity": settings.opacity,
  } as React.CSSProperties;

  // Compact Strip Mode (always-on-top mini bar)
  if (settings.compactMode && !showSettings) {
    return (
      <div className={`app-viewport ${inTauri ? "" : "is-browser-preview"}`}>
        <div
          ref={shellRef}
          className="hud-shell is-compact"
          style={shellStyle}
          onDoubleClick={handleToggleCompact}
        >
          <div className="compact-drag-area" data-tauri-drag-region>
            <span className={`live-dot tone-${overallTone}`} />
            <div className="compact-items" data-tauri-drag-region>
              {(dashboard?.providers ?? []).map((p) => {
                const topPct =
                  p.windows.length > 0
                    ? Math.round(Math.max(...p.windows.map((w) => w.usedPercent)))
                    : null;
                const tone =
                  topPct !== null
                    ? getThresholdTone(
                        topPct,
                        settings.warnThreshold,
                        settings.criticalThreshold,
                      )
                    : "ok";
                return (
                  <span
                    className="compact-metric"
                    key={p.id}
                    title={`${p.name}${topPct !== null ? `: ${topPct}%` : ""}`}
                    data-tauri-drag-region
                  >
                    <span
                      className="compact-code"
                      style={{ color: getProviderAccent(p.id) }}
                      data-tauri-drag-region
                    >
                      {getProviderShortCode(p.id)}
                    </span>
                    <span className={`compact-val tone-${tone}`} data-tauri-drag-region>
                      {topPct !== null
                        ? `${topPct}%`
                        : p.todayTokens > 0
                          ? formatTokens(p.todayTokens)
                          : "-"}
                    </span>
                  </span>
                );
              })}

              {settings.showServiceApi &&
                dashboard?.serviceApi.configured &&
                dashboard.serviceApi.status === "ok" && (
                  <span className="compact-metric" data-tauri-drag-region>
                    <span className="compact-divider" />
                    <span className="compact-val" data-tauri-drag-region>
                      {formatCompactKrw(dashboard.serviceApi.totalCostKrw)}
                    </span>
                  </span>
                )}
            </div>
          </div>

          <div className="compact-actions">
            <button
              type="button"
              className="icon-btn"
              onClick={() => void loadUsage(true)}
              title="새로고침"
            >
              <RefreshCw size={11} className={refreshing ? "spin" : ""} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={handleToggleCompact}
              title="펼치기"
            >
              <Maximize2 size={11} />
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className={`app-viewport ${inTauri ? "" : "is-browser-preview"}`}>
      <main ref={shellRef} className="hud-shell" style={shellStyle}>
        {showSettings ? (
          <SettingsPanel
            settings={settings}
            onSave={handleSaveSettings}
            onSettingsChanged={setSettings}
            onClose={() => setShowSettings(false)}
          />
        ) : (
          <>
            <header className="hud-titlebar">
              <div
                className="titlebar-drag-zone"
                data-tauri-drag-region
                onDoubleClick={handleToggleCompact}
              >
                <span className={`live-dot tone-${overallTone}`} />
                <h1 className="hud-title" data-tauri-drag-region>
                  AI USAGE
                </h1>
                {dashboard?.fetchedAt && (
                  <span className="sync-time" data-tauri-drag-region>
                    {formatRelativeTime(dashboard.fetchedAt, nowMs)}
                  </span>
                )}
                {!inTauri && <span className="preview-tag">미리보기</span>}
              </div>

              <div className="titlebar-actions">
                <button
                  type="button"
                  className="icon-btn"
                  onClick={handleToggleCompact}
                  title="미니 바 모드 (더블클릭)"
                >
                  <Minimize2 size={12} />
                </button>
                <button
                  type="button"
                  className={`icon-btn ${settings.alwaysOnTop ? "is-active" : ""}`}
                  onClick={handleTogglePin}
                  title={settings.alwaysOnTop ? "항상 위 고정됨" : "항상 위 해제됨"}
                >
                  {settings.alwaysOnTop ? <Pin size={12} /> : <PinOff size={12} />}
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => void loadUsage(true)}
                  disabled={refreshing}
                  title="지금 새로고침"
                >
                  <RefreshCw size={12} className={refreshing ? "spin" : ""} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => setShowSettings(true)}
                  title="설정"
                >
                  <Settings size={12} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => void hideToTray()}
                  title="트레이로 숨기기 (Ctrl+Shift+U)"
                >
                  <Minus size={12} />
                </button>
              </div>
            </header>

            <div className="hud-content">
              {loading && !dashboard ? (
                <div className="loading-state">사용량 정보를 불러오는 중...</div>
              ) : errorMsg ? (
                <div className="error-banner">{errorMsg}</div>
              ) : (
                <>
                  <div className="providers-stack">
                    {(dashboard?.providers ?? []).length === 0 ? (
                      <div className="empty-state">
                        활성화된 프로바이더가 없습니다. 설정에서 AI를 켜주세요.
                      </div>
                    ) : (
                      (dashboard?.providers ?? []).map((provider) => (
                        <ProviderRow
                          key={provider.id}
                          provider={provider}
                          warnThreshold={settings.warnThreshold}
                          criticalThreshold={settings.criticalThreshold}
                          expanded={expandedId === provider.id}
                          onToggleExpand={() =>
                            setExpandedId((prev) =>
                              prev === provider.id ? null : provider.id,
                            )
                          }
                          onRefreshToken={(id) => void handleRefreshToken(id)}
                          refreshingToken={refreshingTokenId === provider.id}
                          nowMs={nowMs}
                        />
                      ))
                    )}
                  </div>

                  {settings.showServiceApi && dashboard?.serviceApi && (
                    <ServiceApiSection
                      usage={dashboard.serviceApi}
                      collapsed={serviceCollapsed}
                      onToggleCollapse={() => setServiceCollapsed((v) => !v)}
                      onOpenSettings={() => setShowSettings(true)}
                    />
                  )}
                </>
              )}
            </div>

            <footer className="hud-footer" data-tauri-drag-region>
              <span data-tauri-drag-region>토글 Ctrl+Shift+U</span>
              <span data-tauri-drag-region>
                {Math.round(settings.pollIntervalSec / 60)}분 자동 갱신
              </span>
            </footer>
          </>
        )}
      </main>
    </div>
  );
}
