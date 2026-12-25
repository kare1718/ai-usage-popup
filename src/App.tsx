import { useCallback, useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
  Cpu,
  Download,
  Maximize2,
  Minimize2,
  Minus,
  PanelLeftClose,
  PanelRightClose,
  Pin,
  PinOff,
  RefreshCw,
  Settings,
  X,
} from "lucide-react";
import {
  type AvailableUpdate,
  checkForAppUpdate,
  dockToEdge,
  fetchAllUsage,
  fetchLiveActivities,
  fetchSystemResources,
  getSettings,
  hideToTray,
  installAppUpdate,
  isTauriRuntime,
  refreshProviderToken,
  saveSettings,
  setAlwaysOnTop,
  setEdgePeek,
  setWindowSize,
  subscribeActivityEvents,
  subscribeSystemEvents,
  subscribeTrayEvents,
} from "./api/tauri";
import teamKanginLogo from "./assets/team-kangin-dark.png";
import { PixelMascot } from "./components/PixelMascot";
import { ProviderRow } from "./components/ProviderRow";
import { ServiceApiSection } from "./components/ServiceApiSection";
import { SettingsPanel } from "./components/SettingsPanel";
import { SystemMonitorSection } from "./components/SystemMonitorSection";
import {
  APP_VERSION,
  type AppSettings,
  DEFAULT_SETTINGS,
  type ProviderActivity,
  type SystemResourceSnapshot,
  type TaskCompletedEvent,
  type UsageDashboard,
} from "./types";
import {
  buildClipboardSummary,
  formatCompactKrw,
  formatMemoryBytes,
  formatMemoryPairGb,
  formatRelativeTime,
  formatTokens,
  getProviderAccent,
  getProviderShortCode,
  getThresholdTone,
} from "./utils/format";

const NORMAL_FULL_WIDTH = 404;
const LARGE_FULL_WIDTH = 436;
const NORMAL_COMPACT_WIDTH = 552;
const LARGE_COMPACT_WIDTH = 596;
const COMPACT_HEIGHT = 48;

export default function App() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [dashboard, setDashboard] = useState<UsageDashboard | null>(null);
  const [activities, setActivities] = useState<Record<string, ProviderActivity>>({});
  const [systemResources, setSystemResources] = useState<SystemResourceSnapshot | null>(null);
  const [completedNotice, setCompletedNotice] = useState<TaskCompletedEvent | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [settingsHeight, setSettingsHeight] = useState<number>(620);
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [serviceCollapsed, setServiceCollapsed] = useState(false);
  const [systemCollapsed, setSystemCollapsed] = useState(false);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [refreshingTokenId, setRefreshingTokenId] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  // Auto-updater state
  const [availableUpdate, setAvailableUpdate] = useState<AvailableUpdate | null>(null);
  const [updatingPct, setUpdatingPct] = useState<number | null>(null);
  const [isUpdating, setIsUpdating] = useState(false);
  const [footerUpdateLabel, setFooterUpdateLabel] = useState<string | null>(null);
  const [checkingFooterUpdate, setCheckingFooterUpdate] = useState(false);

  // Stable refs to keep update callbacks & timers clean
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  const availableUpdateRef = useRef<AvailableUpdate | null>(null);
  const isUpdatingRef = useRef<boolean>(false);
  const autoUpdateAttemptedRef = useRef<string | null>(null);
  const lastActivitiesJsonRef = useRef<string>("{}");
  const completedTimerRef = useRef<number | null>(null);

  // Wall edge auto-hide peek state
  const [isPeeking, setIsPeeking] = useState(false);
  const lastFullHeightRef = useRef<number>(540);
  const peekTimerRef = useRef<number | null>(null);

  const shellRef = useRef<HTMLDivElement | null>(null);
  const inTauri = isTauriRuntime();
  const isLargeText = settings.fontSize === "large";
  const fullWidth = isLargeText ? LARGE_FULL_WIDTH : NORMAL_FULL_WIDTH;
  const compactWidth = isLargeText ? LARGE_COMPACT_WIDTH : NORMAL_COMPACT_WIDTH;

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  useEffect(() => {
    availableUpdateRef.current = availableUpdate;
  }, [availableUpdate]);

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

  const handleInstallUpdate = useCallback(async (target?: AvailableUpdate) => {
    const targetUpdate = target ?? availableUpdateRef.current;
    if (!targetUpdate || isUpdatingRef.current) return;
    isUpdatingRef.current = true;
    setIsUpdating(true);
    setUpdatingPct(0);
    setErrorMsg(null);
    try {
      await installAppUpdate(targetUpdate, (pct) => setUpdatingPct(pct));
    } catch (e) {
      isUpdatingRef.current = false;
      setIsUpdating(false);
      setUpdatingPct(null);
      setErrorMsg(`업데이트 설치 실패: ${String(e)}`);
    }
  }, []);

  const runUpdateCheck = useCallback(
    async (triggerAuto = true): Promise<string> => {
      if (!inTauri) {
        return `현재 최신 버전(v${APP_VERSION})입니다.`;
      }
      try {
        const found = await checkForAppUpdate();
        if (found) {
          availableUpdateRef.current = found;
          setAvailableUpdate(found);
          if (
            triggerAuto &&
            settingsRef.current.autoUpdate &&
            autoUpdateAttemptedRef.current !== found.version
          ) {
            autoUpdateAttemptedRef.current = found.version;
            void handleInstallUpdate(found);
            return `새 버전 v${found.version} 자동 업데이트를 시작합니다...`;
          }
          return `새 버전 v${found.version} 업데이트가 있습니다!`;
        }
        availableUpdateRef.current = null;
        setAvailableUpdate(null);
        return `최신 버전(v${APP_VERSION})을 사용 중입니다.`;
      } catch (e) {
        return `업데이트 확인 오류: ${String(e)}`;
      }
    },
    [inTauri, handleInstallUpdate],
  );

  // Initial load: settings first, then usage
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const s = await getSettings();
        if (!active) return;
        settingsRef.current = s;
        setSettings(s);
      } catch {
        // Defaults
      }
      if (active) {
        await loadUsage(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [loadUsage]);

  // Automatic update check & hands-free install: 4s after startup + every 60 minutes
  useEffect(() => {
    if (!inTauri) return;
    const initTimer = window.setTimeout(() => {
      void runUpdateCheck(true);
    }, 4_000);
    const periodic = window.setInterval(() => {
      void runUpdateCheck(true);
    }, 60 * 60 * 1000);
    return () => {
      window.clearTimeout(initTimer);
      window.clearInterval(periodic);
    };
  }, [inTauri, runUpdateCheck]);

  // Auto-poll usage
  useEffect(() => {
    const intervalMs = Math.max(60, settings.pollIntervalSec) * 1000;
    const timer = window.setInterval(() => {
      void loadUsage(false);
    }, intervalMs);
    return () => window.clearInterval(timer);
  }, [settings.pollIntervalSec, loadUsage]);

  // Live local session list + task completion notifications pushed from Rust background watcher
  useEffect(() => {
    if (!settings.showLiveActivity) {
      if (lastActivitiesJsonRef.current !== "{}") {
        lastActivitiesJsonRef.current = "{}";
        setActivities({});
      }
      return;
    }

    let cancelled = false;
    const applySnapshot = (next: Record<string, ProviderActivity>) => {
      if (cancelled) return;
      const serialized = JSON.stringify(next);
      if (serialized !== lastActivitiesJsonRef.current) {
        lastActivitiesJsonRef.current = serialized;
        setActivities(next);
      }
    };

    void fetchLiveActivities()
      .then(applySnapshot)
      .catch(() => {
        // Ignore transient local file read errors
      });

    let unlisten: (() => void) | undefined;
    void subscribeActivityEvents(applySnapshot, (ev) => {
      if (cancelled) return;
      setCompletedNotice(ev);
      if (completedTimerRef.current) {
        window.clearTimeout(completedTimerRef.current);
      }
      completedTimerRef.current = window.setTimeout(() => {
        setCompletedNotice(null);
      }, 7_000);
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
      if (completedTimerRef.current) {
        window.clearTimeout(completedTimerRef.current);
        completedTimerRef.current = null;
      }
    };
  }, [settings.showLiveActivity]);

  // Live native PC resource & process occupancy stream (3s tick while visible)
  useEffect(() => {
    if (!settings.showSystemMonitor) {
      setSystemResources(null);
      return;
    }

    let cancelled = false;
    void fetchSystemResources()
      .then((snap) => {
        if (!cancelled) setSystemResources(snap);
      })
      .catch(() => {
        // Ignore transient OS query errors
      });

    let unlisten: (() => void) | undefined;
    void subscribeSystemEvents((snap) => {
      if (!cancelled) setSystemResources(snap);
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [settings.showSystemMonitor]);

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
      () => void runUpdateCheck(true),
    ).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [loadUsage, runUpdateCheck]);

  // Exit peek mode automatically when settings open or edgeAutoHide is disabled
  useEffect(() => {
    if (!settings.edgeAutoHide || showSettings) {
      if (peekTimerRef.current) {
        window.clearTimeout(peekTimerRef.current);
        peekTimerRef.current = null;
      }
      if (isPeeking) {
        setIsPeeking(false);
        const w = settings.compactMode && !showSettings ? compactWidth : fullWidth;
        const h =
          settings.compactMode && !showSettings
            ? COMPACT_HEIGHT
            : lastFullHeightRef.current;
        void setEdgePeek(false, w, h);
      }
    }
  }, [settings.edgeAutoHide, settings.compactMode, showSettings, isPeeking, fullWidth, compactWidth]);

  // Dynamically fit the frameless Tauri window to the rendered card size
  // When Settings is open, keep window size completely locked so there is zero jumping across tabs!
  const hasSystemSnapshot = Boolean(systemResources);
  useEffect(() => {
    if (!inTauri || isPeeking) return;
    if (settings.compactMode && !showSettings) {
      void setWindowSize(compactWidth, COMPACT_HEIGHT);
      return;
    }
    if (showSettings) {
      void setWindowSize(fullWidth, Math.min(780, settingsHeight + 2));
      return;
    }
    const node = shellRef.current;
    if (!node) return;

    const syncSize = () => {
      const rect = node.getBoundingClientRect();
      const targetHeight = Math.min(780, Math.max(140, Math.ceil(rect.height) + 2));
      lastFullHeightRef.current = targetHeight;
      void setWindowSize(fullWidth, targetHeight);
    };

    syncSize();
    const observer = new ResizeObserver(() => syncSize());
    observer.observe(node);
    return () => observer.disconnect();
  }, [
    inTauri,
    isPeeking,
    settings.compactMode,
    settings.fontSize,
    settings.showLiveActivity,
    settings.showSystemMonitor,
    fullWidth,
    compactWidth,
    showSettings,
    settingsHeight,
    dashboard,
    activities,
    hasSystemSnapshot,
    systemCollapsed,
    completedNotice,
    expandedId,
    serviceCollapsed,
    availableUpdate,
  ]);

  // Focused keyboard shortcuts (R refresh, M compact mode, Esc hide)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
      if (e.key === "Escape") {
        if (showSettings) {
          setShowSettings(false);
        } else {
          void hideToTray();
        }
      } else if ((e.key === "r" || e.key === "R") && !e.ctrlKey && !e.metaKey) {
        void loadUsage(true);
      } else if ((e.key === "m" || e.key === "M") && !e.ctrlKey && !e.metaKey && !showSettings) {
        void handleToggleCompact();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  function handleMouseLeaveViewport() {
    if (
      !inTauri ||
      !settings.edgeAutoHide ||
      showSettings ||
      isPeeking ||
      (settings.dockedEdge !== "left" && settings.dockedEdge !== "right")
    ) {
      return;
    }
    if (peekTimerRef.current) window.clearTimeout(peekTimerRef.current);
    peekTimerRef.current = window.setTimeout(() => {
      setIsPeeking(true);
      const w = settings.compactMode ? compactWidth : fullWidth;
      const h = settings.compactMode ? COMPACT_HEIGHT : lastFullHeightRef.current;
      void setEdgePeek(true, w, h);
    }, 450);
  }

  function handleMouseEnterViewport() {
    if (peekTimerRef.current) {
      window.clearTimeout(peekTimerRef.current);
      peekTimerRef.current = null;
    }
    if (isPeeking) {
      setIsPeeking(false);
      const w = settings.compactMode ? compactWidth : fullWidth;
      const h = settings.compactMode ? COMPACT_HEIGHT : lastFullHeightRef.current;
      void setEdgePeek(false, w, h);
    }
  }

  async function handleTogglePin() {
    const next = !settings.alwaysOnTop;
    setSettings((prev) => ({ ...prev, alwaysOnTop: next }));
    try {
      await setAlwaysOnTop(next);
    } catch {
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

  async function handleToggleWallAutoHide() {
    const turningOn = !settings.edgeAutoHide;
    let base = settings;
    if (turningOn && settings.dockedEdge === "none") {
      try {
        base = await dockToEdge("right");
      } catch {
        // Keep current
      }
    }
    const next: AppSettings = {
      ...base,
      edgeAutoHide: turningOn,
      snapToEdges: turningOn ? true : base.snapToEdges,
    };
    setSettings(next);
    try {
      await saveSettings(next);
    } catch {
      // Non-fatal
    }
  }

  async function handleCopySummary() {
    if (!dashboard) return;
    try {
      const text = buildClipboardSummary(
        dashboard,
        settings.displayMode,
        settings.showSystemMonitor ? systemResources : null,
      );
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard denied
    }
  }

  async function handleSaveSettings(next: AppSettings) {
    const saved = await saveSettings(next);
    setSettings(saved);
    await loadUsage(true);
  }

  function handleOpenSettings() {
    const measured = shellRef.current
      ? shellRef.current.clientHeight
      : lastFullHeightRef.current - 2;
    const locked = Math.min(776, Math.max(520, measured));
    setSettingsHeight(locked);
    setShowSettings(true);
  }

  async function handleFooterUpdateCheck() {
    if (checkingFooterUpdate || isUpdating) return;
    setCheckingFooterUpdate(true);
    setFooterUpdateLabel("확인 중...");
    try {
      const msg = await runUpdateCheck(true);
      if (msg.includes("최신 버전")) {
        setFooterUpdateLabel("최신 버전 ✓");
      } else if (msg.includes("자동 업데이트")) {
        setFooterUpdateLabel("업데이트 시작");
      } else if (msg.includes("오류")) {
        setFooterUpdateLabel("확인 실패");
      } else {
        setFooterUpdateLabel(null);
      }
      window.setTimeout(() => setFooterUpdateLabel(null), 2600);
    } finally {
      setCheckingFooterUpdate(false);
    }
  }

  const allProviders = dashboard?.providers ?? [];
  const visibleProviders = (() => {
    if (!settings.hideUnconfigured) return allProviders;
    const active = allProviders.filter(
      (p) =>
        p.status !== "not_configured" ||
        p.windows.length > 0 ||
        p.todayTokens > 0 ||
        (settings.showLiveActivity && activities[p.id]?.state === "working"),
    );
    return active.length > 0 ? active : allProviders;
  })();

  const overallTone = (() => {
    let worst: "ok" | "warn" | "critical" = "ok";
    for (const p of allProviders) {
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

  // Wall Auto-Hide Peek Tab (flush against left or right monitor wall)
  if (isPeeking) {
    return (
      <div
        className="peek-viewport"
        onMouseEnter={handleMouseEnterViewport}
        onClick={handleMouseEnterViewport}
        title="마우스를 올리면 TEAM 강인 AI 조교들이 열립니다"
      >
        <div
          className={`peek-handle ${
            settings.dockedEdge === "left" ? "is-left" : "is-right"
          } tone-${overallTone}`}
        >
          <span className={`peek-dot tone-${overallTone}`} />
          <span className="peek-bar" />
        </div>
      </div>
    );
  }

  // Compact Strip Mode (always-on-top mini bar)
  if (settings.compactMode && !showSettings) {
    return (
      <div
        className={`app-viewport ${inTauri ? "" : "is-browser-preview"}`}
        onMouseLeave={handleMouseLeaveViewport}
        onMouseEnter={handleMouseEnterViewport}
      >
        <div
          ref={shellRef}
          className={`hud-shell is-compact ${isLargeText ? "is-large-text" : ""} ${
            settings.dockedEdge === "right"
              ? "is-docked-right"
              : settings.dockedEdge === "left"
                ? "is-docked-left"
                : ""
          }`}
          style={shellStyle}
          onDoubleClick={handleToggleCompact}
        >
          <div className="compact-drag-area" data-tauri-drag-region>
            <img
              src={teamKanginLogo}
              alt="TEAM KANG:IN"
              className="compact-brand-logo"
              data-tauri-drag-region
            />
            <div className="compact-items" data-tauri-drag-region>
              {visibleProviders.map((p) => {
                const topUsed =
                  p.windows.length > 0
                    ? Math.round(Math.max(...p.windows.map((w) => w.usedPercent)))
                    : null;
                const shown =
                  topUsed !== null
                    ? settings.displayMode === "remaining"
                      ? 100 - topUsed
                      : topUsed
                    : null;
                const tone =
                  topUsed !== null
                    ? getThresholdTone(
                        topUsed,
                        settings.warnThreshold,
                        settings.criticalThreshold,
                      )
                    : "ok";
                const act = settings.showLiveActivity ? activities[p.id] : undefined;
                const isWorking = act?.state === "working";
                const primarySession = act?.sessions[0];
                const actNote = primarySession
                  ? ` · ${primarySession.state === "working" ? "작업 중" : "완료"}${
                      primarySession.project ? ` [${primarySession.project}]` : ""
                    } ${primarySession.sessionName}`
                  : "";
                return (
                  <span
                    className="compact-metric"
                    key={p.id}
                    title={`${p.name}${shown !== null ? `: ${shown}%` : ""}${actNote}`}
                    data-tauri-drag-region
                  >
                    {settings.showMascots ? (
                      <PixelMascot
                        providerId={p.id}
                        mood={
                          p.status === "not_configured" && !isWorking
                            ? "sleep"
                            : tone === "critical"
                              ? "critical"
                              : tone === "warn"
                                ? "warn"
                                : "happy"
                        }
                        size={14}
                        className={isWorking ? "is-working" : ""}
                      />
                    ) : (
                      <span
                        className="compact-code"
                        style={{ color: getProviderAccent(p.id) }}
                        data-tauri-drag-region
                      >
                        {getProviderShortCode(p.id)}
                      </span>
                    )}
                    <span className={`compact-val tone-${tone}`} data-tauri-drag-region>
                      {shown !== null
                        ? `${shown}%`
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

              {settings.showSystemMonitor && systemResources && (
                <span
                  className="compact-metric"
                  title={`PC 점유율 — CPU ${systemResources.cpuPercent.toFixed(1)}% · RAM ${Math.round(
                    systemResources.memoryPercent,
                  )}% (${formatMemoryPairGb(
                    systemResources.memoryUsedBytes,
                    systemResources.memoryTotalBytes,
                  )})${
                    systemResources.topCpuProcesses[0]
                      ? ` · 상위: ${systemResources.topCpuProcesses[0].displayName} (${systemResources.topCpuProcesses[0].cpuPercent.toFixed(1)}% / ${formatMemoryBytes(
                          systemResources.topCpuProcesses[0].memoryBytes,
                        )})`
                      : ""
                  }`}
                  data-tauri-drag-region
                >
                  <span className="compact-divider" />
                  <Cpu size={12} className="compact-sys-icon" />
                  <span
                    className={`compact-val tone-${getThresholdTone(
                      systemResources.cpuPercent,
                      settings.warnThreshold,
                      settings.criticalThreshold,
                    )}`}
                    data-tauri-drag-region
                  >
                    {Math.round(systemResources.cpuPercent)}%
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
              <RefreshCw size={13} className={refreshing ? "spin" : ""} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={handleToggleCompact}
              title="펼치기"
            >
              <Maximize2 size={13} />
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div
      className={`app-viewport ${inTauri ? "" : "is-browser-preview"}`}
      onMouseLeave={handleMouseLeaveViewport}
      onMouseEnter={handleMouseEnterViewport}
    >
      <main
        ref={shellRef}
        className={`hud-shell ${isLargeText ? "is-large-text" : ""} ${
          settings.dockedEdge === "right"
            ? "is-docked-right"
            : settings.dockedEdge === "left"
              ? "is-docked-left"
              : ""
        }`}
        style={shellStyle}
      >
        {showSettings ? (
          <SettingsPanel
            settings={settings}
            fixedHeight={settingsHeight}
            availableUpdate={availableUpdate}
            isUpdating={isUpdating}
            updatingPct={updatingPct}
            onSave={handleSaveSettings}
            onSettingsChanged={setSettings}
            onCheckUpdate={() => runUpdateCheck(true)}
            onInstallUpdate={() => void handleInstallUpdate()}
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
                <img
                  src={teamKanginLogo}
                  alt="TEAM KANG:IN"
                  className="titlebar-brand-logo"
                  data-tauri-drag-region
                />
                <span className="titlebar-role-chip" data-tauri-drag-region>
                  AI 조교들
                </span>
              </div>

              <div className="titlebar-actions">
                <button
                  type="button"
                  className={`icon-btn ${copied ? "is-active" : ""}`}
                  onClick={() => void handleCopySummary()}
                  title={copied ? "요약 복사됨!" : "사용량 요약 복사"}
                >
                  {copied ? <Check size={14} /> : <Copy size={13} />}
                </button>
                <button
                  type="button"
                  className={`icon-btn ${settings.edgeAutoHide ? "is-active" : ""}`}
                  onClick={() => void handleToggleWallAutoHide()}
                  title={
                    settings.edgeAutoHide
                      ? "벽면 자동 숨김 켜짐 (클릭 시 해제)"
                      : "모니터 벽에 붙여서 자동 숨김 켜기"
                  }
                >
                  {settings.dockedEdge === "left" ? (
                    <PanelLeftClose size={14} />
                  ) : (
                    <PanelRightClose size={14} />
                  )}
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={handleToggleCompact}
                  title="미니 바 모드 (M / 더블클릭)"
                >
                  <Minimize2 size={14} />
                </button>
                <button
                  type="button"
                  className={`icon-btn ${settings.alwaysOnTop ? "is-active" : ""}`}
                  onClick={handleTogglePin}
                  title={settings.alwaysOnTop ? "항상 위 고정됨" : "항상 위 해제됨"}
                >
                  {settings.alwaysOnTop ? <Pin size={14} /> : <PinOff size={14} />}
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => void loadUsage(true)}
                  disabled={refreshing}
                  title="지금 새로고침 (R)"
                >
                  <RefreshCw size={14} className={refreshing ? "spin" : ""} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={handleOpenSettings}
                  title="설정"
                >
                  <Settings size={14} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => void hideToTray()}
                  title="트레이로 숨기기 (Ctrl+Shift+U)"
                >
                  <Minus size={14} />
                </button>
              </div>
            </header>

            {availableUpdate && (
              <div className="update-banner">
                <div className="update-banner-text">
                  <Download size={14} />
                  <span>
                    {isUpdating
                      ? updatingPct !== null
                        ? `v${availableUpdate.version} 자동 업데이트 중 (${updatingPct}%)`
                        : `v${availableUpdate.version} 자동 다운로드 중...`
                      : `새 버전 v${availableUpdate.version} 업데이트 가능`}
                  </span>
                </div>
                <button
                  type="button"
                  className="update-now-btn"
                  disabled={isUpdating}
                  onClick={() => void handleInstallUpdate()}
                >
                  {isUpdating ? "진행 중" : "업데이트"}
                </button>
              </div>
            )}

            {completedNotice && (
              <div className="completion-banner" role="status">
                <div
                  className="completion-banner-text"
                  title={`${completedNotice.providerName} 작업 완료 · ${
                    completedNotice.project ? `[${completedNotice.project}] ` : ""
                  }${completedNotice.sessionName}`}
                >
                  <Check size={14} className="completion-banner-icon" />
                  <span className="completion-banner-label">
                    {completedNotice.providerName} 완료
                  </span>
                  <span className="completion-banner-name">
                    {completedNotice.project ? `[${completedNotice.project}] ` : ""}
                    {completedNotice.sessionName}
                  </span>
                </div>
                <button
                  type="button"
                  className="completion-dismiss-btn"
                  onClick={() => setCompletedNotice(null)}
                  title="닫기"
                >
                  <X size={12} />
                </button>
              </div>
            )}

            <div className="hud-content">
              {loading && !dashboard ? (
                <div className="loading-state">AI 조교들 상태를 확인하는 중...</div>
              ) : errorMsg ? (
                <div className="error-banner">{errorMsg}</div>
              ) : (
                <>
                  {settings.showSystemMonitor && (
                    <SystemMonitorSection
                      snapshot={systemResources}
                      warnThreshold={settings.warnThreshold}
                      criticalThreshold={settings.criticalThreshold}
                      collapsed={systemCollapsed}
                      onToggleCollapse={() => setSystemCollapsed((v) => !v)}
                    />
                  )}

                  <div className="providers-stack">
                    {visibleProviders.length === 0 ? (
                      <div className="empty-state">
                        활성화된 AI 조교가 없습니다. 설정에서 켜주세요.
                      </div>
                    ) : (
                      visibleProviders.map((provider) => (
                        <ProviderRow
                          key={provider.id}
                          provider={provider}
                          activity={
                            settings.showLiveActivity ? activities[provider.id] : undefined
                          }
                          warnThreshold={settings.warnThreshold}
                          criticalThreshold={settings.criticalThreshold}
                          displayMode={settings.displayMode}
                          showMascots={settings.showMascots}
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
                      onOpenSettings={handleOpenSettings}
                    />
                  )}
                </>
              )}
            </div>

            <footer className="hud-footer" data-tauri-drag-region>
              <span data-tauri-drag-region>Ctrl+Shift+U · 벽면 자석</span>
              <span className="hud-footer-right" data-tauri-drag-region>
                {dashboard?.fetchedAt ? `${formatRelativeTime(dashboard.fetchedAt, nowMs)} ·` : ""}
                <button
                  type="button"
                  className="footer-version-btn"
                  disabled={checkingFooterUpdate || isUpdating}
                  onClick={() => void handleFooterUpdateCheck()}
                  title="클릭하여 새 버전 업데이트 확인"
                >
                  {footerUpdateLabel ?? `v${APP_VERSION}`}
                </button>
              </span>
            </footer>
          </>
        )}
      </main>
    </div>
  );
}
