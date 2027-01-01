import { linkedCards } from "./utils/office";
import { QuotaNews } from "./components/QuotaNews";
import {
  SystemMonitorSection,
  SystemButton,
  useSystemResources,
} from "./components/SystemMonitorSection";
import {
  ReviewDesk,
  Daily,
  Advisor,
  SessionAction,
} from "./components/ReviewDesk";
import { useInbox, useHistory, openWork } from "./utils/desk";
import { reviewCount, directSession } from "./utils/work";
import { listen } from "@tauri-apps/api/event";
import { Overview } from "./components/Overview";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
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
  CircleAlert,
  Activity,
  EyeOff,
  Clock3,
  CheckCircle2,
} from "lucide-react";
import { Avatar, BRAND, Mark } from "./components/Brand";
import {
  focusQuota,
  modeName,
  pctLabel,
  quotas,
  sessions,
  tone,
} from "./utils/quota";
import { nickname, running, stateFor, pendingProviders } from "./utils/office";
import type { SettingsTab } from "./components/SettingsPanel";
type View = "pc" | "inbox" | "office" | "limits" | "activity" | "cost";
const readPin = () => {
  try {
    return localStorage.getItem("highlightQuota");
  } catch {
    return null;
  }
};
import { Office } from "./components/Office";
import { useCharacterMotion } from "./utils/motion";
import {
  type AvailableUpdate,
  cancelRefresh,
  takeStartupWarnings,
  checkForAppUpdate,
  dockToEdge,
  fetchAllUsage,
  fetchLiveActivities,
  getSettings,
  hideToTray,
  installAppUpdate,
  isTauriRuntime,
  refreshProviderToken,
  retryProvider,
  saveSettings,
  setAlwaysOnTop,
  setEdgePeek,
  setWindowSize,
  subscribeActivityEvents,
  subscribeTrayEvents,
} from "./api/tauri";
import { ProviderRow } from "./components/ProviderRow";
import { ServiceApiSection } from "./components/ServiceApiSection";
import { SettingsPanel } from "./components/SettingsPanel";
import {
  APP_VERSION,
  type AppSettings,
  DEFAULT_SETTINGS,
  type ProviderActivity,
  type TaskCompletedEvent,
  type UsageDashboard,
  type ProviderUsage,
} from "./types";
import {
  buildClipboardSummary,
  formatCompactKrw,
  formatRelativeTime,
  formatTokens,
} from "./utils/format";

const NORMAL_FULL_WIDTH = 376;
const LARGE_FULL_WIDTH = 408;
const NORMAL_COMPACT_WIDTH = 496;
const LARGE_COMPACT_WIDTH = 532;
const COMPACT_HEIGHT = 46;

export default function App() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [dashboard, setDashboard] = useState<UsageDashboard | null>(null);
  const [partial, setPartial] = useState<Record<string, ProviderUsage>>({});
  const [activities, setActivities] = useState<
    Record<string, ProviderActivity>
  >({});
  const [completedNotice, setCompletedNotice] =
    useState<TaskCompletedEvent | null>(null);
  const [loading, setLoading] = useState(true);
  const [profileReady, setProfileReady] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [settingsHeight, setSettingsHeight] = useState<number>(620);
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [view, setView] = useState<View>("office");
  const [daily, setDaily] = useState(false);
  const [selectedJob, selectJob] = useState<string | null>(null);
  useEffect(() => {
    if (!selectedJob) return;
    const item = document.querySelector<HTMLElement>(".task-entry.selected");
    item?.scrollIntoView({ block: "nearest" });
    item?.focus({ preventScroll: true });
  }, [selectedJob, view]);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  const [highlight, setHighlight] = useState<string | null>(readPin);
  const frameHeight = Math.min(
    settings.fontSize === "large" ? 754 : 724,
    Math.max(340, window.screen.availHeight - 32),
  );
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [refreshingTokenId, setRefreshingTokenId] = useState<string | null>(
    null,
  );
  const [copied, setCopied] = useState(false);

  // Auto-updater state
  const [availableUpdate, setAvailableUpdate] =
    useState<AvailableUpdate | null>(null);
  const [updatingPct, setUpdatingPct] = useState<number | null>(null);
  const [isUpdating, setIsUpdating] = useState(false);
  const [footerUpdateLabel, setFooterUpdateLabel] = useState<string | null>(
    null,
  );
  const [checkingFooterUpdate, setCheckingFooterUpdate] = useState(false);

  // Stable refs to keep update callbacks & timers clean
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  const availableUpdateRef = useRef<AvailableUpdate | null>(null);
  const isUpdatingRef = useRef<boolean>(false);
  const autoUpdateAttemptedRef = useRef<string | null>(null);
  const lastUpdateCheckMsRef = useRef<number>(Date.now());
  const lastActivitiesJsonRef = useRef<string>("{}");
  const completedTimerRef = useRef<number | null>(null);
  const [cheers, setCheers] = useState<Record<string, number>>({});
  const cheerTimers = useRef(new Map<string, number>());
  const reactionNo = useRef(0);

  // Track reactions by assistant: two independent jobs can finish on the same poll.
  const celebrate = useCallback((ev: TaskCompletedEvent) => {
    const id = ev.providerId;
    const cfg = settingsRef.current;
    if (
      !cfg.showLiveActivity ||
      !cfg.enabledProviders[id as keyof AppSettings["enabledProviders"]]
    )
      return;
    const n = ++reactionNo.current;
    const timers = cheerTimers.current;
    window.clearTimeout(timers.get(id));
    setCheers((current) => ({ ...current, [id]: n }));
    timers.set(
      id,
      window.setTimeout(() => {
        timers.delete(id);
        setCheers((current) => {
          if (current[id] !== n) return current;
          const next = { ...current };
          delete next[id];
          return next;
        });
      }, 3800),
    );
    setCompletedNotice(ev);
    if (completedTimerRef.current)
      window.clearTimeout(completedTimerRef.current);
    completedTimerRef.current = window.setTimeout(
      () => setCompletedNotice(null),
      3800,
    );
  }, []);

  // Wall edge auto-hide peek state
  const [isPeeking, setIsPeeking] = useState(false);
  const lastFullHeightRef = useRef<number>(504);
  const peekTimerRef = useRef<number | null>(null);

  const shellRef = useRef<HTMLDivElement | null>(null);
  const inTauri = isTauriRuntime();
  const motion = useCharacterMotion(settings.characterMotion);
  const isLargeText = settings.fontSize === "large";
  const fullWidth = isLargeText ? LARGE_FULL_WIDTH : NORMAL_FULL_WIDTH;
  const compactWidth = isLargeText ? LARGE_COMPACT_WIDTH : NORMAL_COMPACT_WIDTH;

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  useEffect(() => {
    availableUpdateRef.current = availableUpdate;
  }, [availableUpdate]);

  const usageScan = useRef(false);
  const queuedReload = useRef(false);
  const loadUsage = useCallback(async (force = false) => {
    if (usageScan.current) {
      if (force) queuedReload.current = true;
      return;
    }
    usageScan.current = true;
    setRefreshing(true);
    setErrorMsg(null);
    try {
      const data = await fetchAllUsage(force, (provider) => {
        if (usageScan.current)
          setPartial((prev) => ({ ...prev, [provider.id]: provider }));
      });
      if (!queuedReload.current) setDashboard(data);
      setNowMs(Date.now());
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      usageScan.current = false;
      setPartial({});
      setLoading(queuedReload.current);
      setRefreshing(false);
      if (queuedReload.current) {
        queuedReload.current = false;
        void loadUsage(true);
      }
    }
  }, []);

  const handleRefreshToken = useCallback(
    async (providerId: string, retryOnly = false) => {
      if (usageScan.current) return;
      usageScan.current = true;
      setRefreshingTokenId(retryOnly ? "retry-" + providerId : providerId);
      setErrorMsg(null);
      try {
        if (retryOnly) {
          const fresh = await retryProvider(providerId);
          setDashboard((prev) =>
            prev
              ? {
                  ...prev,
                  providers: prev.providers.map((p) =>
                    p.id === providerId ? fresh : p,
                  ),
                }
              : prev,
          );
        } else {
          const data = await refreshProviderToken(providerId);
          setDashboard(data);
        }
        setNowMs(Date.now());
      } catch (e) {
        setErrorMsg(String(e));
      } finally {
        setRefreshingTokenId(null);
        usageScan.current = false;
        if (queuedReload.current) {
          queuedReload.current = false;
          void loadUsage(true);
        }
      }
    },
    [loadUsage],
  );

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
        return "데스크톱 앱에서 업데이트를 확인할 수 있습니다.";
      }
      lastUpdateCheckMsRef.current = Date.now();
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
        return "설치된 v" + APP_VERSION + "보다 새로 공개된 버전이 없습니다.";
      } catch (e) {
        return `업데이트 확인 오류: ${String(e)}`;
      }
    },
    [inTauri, handleInstallUpdate],
  );

  const maybeCheckForUpdate = useCallback(
    (minElapsedMs = 30_000) => {
      if (
        !inTauri ||
        !profileReady ||
        isUpdatingRef.current ||
        Date.now() - lastUpdateCheckMsRef.current < minElapsedMs
      ) {
        return;
      }
      void runUpdateCheck(true);
    },
    [inTauri, profileReady, runUpdateCheck],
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
        if (active) {
          setLoading(false);
          setErrorMsg("설정을 읽지 못했습니다. 위젯을 다시 열어 주세요.");
        }
        return;
      }
      if (active) {
        setProfileReady(true);
        void takeStartupWarnings()
          .then((messages) => {
            if (active && messages.length) setErrorMsg(messages.join(" · "));
          })
          .catch(() => {});
        await loadUsage(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [loadUsage]);

  // Automatic update check & hands-free install: 4s after startup, every 2 minutes, and on focus
  useEffect(() => {
    if (!inTauri || !profileReady) return;
    const initTimer = window.setTimeout(() => {
      void runUpdateCheck(true);
    }, 4_000);
    const periodic = window.setInterval(
      () => {
        void runUpdateCheck(true);
      },
      2 * 60 * 1000,
    );
    const onWake = () => {
      if (document.visibilityState === "visible") {
        maybeCheckForUpdate(30_000);
      }
    };
    window.addEventListener("focus", onWake);
    document.addEventListener("visibilitychange", onWake);
    return () => {
      window.clearTimeout(initTimer);
      window.clearInterval(periodic);
      window.removeEventListener("focus", onWake);
      document.removeEventListener("visibilitychange", onWake);
    };
  }, [inTauri, profileReady, runUpdateCheck, maybeCheckForUpdate]);

  const monitorEnabled = profileReady && settings.showSystemMonitor;
  const pc = useSystemResources(monitorEnabled && !isPeeking && !showSettings);

  // Native retries keep running even if the tray WebView suspends its timers.
  useEffect(() => {
    if (!inTauri || !profileReady || !settings.autoReconnect) return;
    let closed = false;
    const stop = listen<ProviderUsage>(
      "connection:updated",
      ({ payload: fresh }) => {
        const cfg = settingsRef.current;
        if (
          closed ||
          !cfg.autoReconnect ||
          !cfg.enabledProviders[
            fresh.id as keyof AppSettings["enabledProviders"]
          ]
        )
          return;
        setDashboard((prev) => {
          if (!prev) return prev;
          const providers = prev.providers.map((p) =>
            p.id === fresh.id &&
            !(Date.parse(p.fetchedAt) > Date.parse(fresh.fetchedAt))
              ? fresh
              : p,
          );
          return { ...prev, providers };
        });
        setNowMs(Date.now());
      },
    );
    return () => {
      closed = true;
      void stop.then((off) => off());
    };
  }, [inTauri, profileReady, settings.autoReconnect]);

  // Auto-poll usage
  useEffect(() => {
    if (!profileReady) return;
    const intervalMs = Math.max(60, settings.pollIntervalSec) * 1000;
    const timer = window.setInterval(() => {
      void loadUsage(false);
    }, intervalMs);
    return () => window.clearInterval(timer);
  }, [profileReady, settings.pollIntervalSec, loadUsage]);

  // Live local session list + task completion notifications pushed from Rust background watcher
  useEffect(() => {
    if (!profileReady) return;
    setCheers({});
    setCompletedNotice(null);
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
      next = Object.fromEntries(
        Object.entries(next).filter(
          ([id]) =>
            settings.enabledProviders[
              id as keyof AppSettings["enabledProviders"]
            ],
        ),
      );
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
      celebrate(ev);
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      for (const timer of cheerTimers.current.values())
        window.clearTimeout(timer);
      cheerTimers.current.clear();
      if (unlisten) unlisten();
      if (completedTimerRef.current) {
        window.clearTimeout(completedTimerRef.current);
        completedTimerRef.current = null;
      }
    };
  }, [
    profileReady,
    settings.showLiveActivity,
    JSON.stringify(settings.enabledProviders),
    celebrate,
  ]);

  // Local clock tick for countdowns & relative update labels (every 30s)
  useEffect(() => {
    const tick = window.setInterval(() => setNowMs(Date.now()), 30_000);
    return () => window.clearInterval(tick);
  }, []);

  // Listen for system tray menu events
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let closed = false;
    void subscribeTrayEvents(
      () => void loadUsage(true),
      (updated) => setSettings(updated),
      () => void runUpdateCheck(true),
      setErrorMsg,
    ).then((fn) => {
      if (closed) fn();
      else unlisten = fn;
    });
    return () => {
      closed = true;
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
        const w =
          settings.compactMode && !showSettings ? compactWidth : fullWidth;
        const h =
          settings.compactMode && !showSettings
            ? COMPACT_HEIGHT
            : lastFullHeightRef.current;
        void setEdgePeek(false, w, h);
      }
    }
  }, [
    settings.edgeAutoHide,
    settings.compactMode,
    showSettings,
    isPeeking,
    fullWidth,
    compactWidth,
  ]);

  // Dynamically fit the frameless Tauri window to the rendered card size
  // When Settings is open, keep window size completely locked so there is zero jumping across tabs!
  useEffect(() => {
    if (!inTauri || isPeeking) return;
    if (settings.compactMode && !showSettings) {
      void setWindowSize(compactWidth, COMPACT_HEIGHT);
      return;
    }
    if (showSettings) {
      void setWindowSize(fullWidth, Math.min(frameHeight, settingsHeight) + 2);
      return;
    }
    const node = shellRef.current;
    if (!node) return;

    const syncSize = () => {
      const rect = node.getBoundingClientRect();
      const targetHeight = Math.min(
        frameHeight + 2,
        Math.max(140, Math.ceil(rect.height) + 2),
      );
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
    fullWidth,
    compactWidth,
    showSettings,
    settingsHeight,
    dashboard,
    activities,
    completedNotice,
    expandedId,
    view,
    frameHeight,
    availableUpdate,
  ]);

  // Focused keyboard shortcuts (R refresh, M compact mode, Esc hide)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
      if (e.key === "Escape") {
        if (showSettings) {
          window.dispatchEvent(new Event("settings:back"));
        } else {
          if (selectedView !== "office" && !settings.compactMode)
            setView("office");
          else void hideToTray();
        }
      } else if ((e.key === "r" || e.key === "R") && !e.ctrlKey && !e.metaKey) {
        void loadUsage(true);
        maybeCheckForUpdate(15_000);
      } else if (
        (e.key === "m" || e.key === "M") &&
        !e.ctrlKey &&
        !e.metaKey &&
        !showSettings
      ) {
        void handleToggleCompact();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const savedScroll = useRef<{ node: HTMLElement; offset: number } | null>(
    null,
  );
  useEffect(() => {
    const saved = savedScroll.current;
    if (isPeeking || !saved) return;
    const restore = () => {
      if (window.innerWidth < 200 || !saved.node.isConnected) return;
      saved.node.scrollTop = saved.offset;
      savedScroll.current = null;
      window.removeEventListener("resize", restore);
    };
    window.addEventListener("resize", restore);
    const frame = requestAnimationFrame(restore);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", restore);
    };
  }, [isPeeking]);
  function handleMouseLeaveViewport() {
    if (
      !inTauri ||
      !settings.edgeAutoHide ||
      showSettings ||
      (document.hasFocus() && document.activeElement?.tagName === "TEXTAREA") ||
      isPeeking ||
      (settings.dockedEdge !== "left" && settings.dockedEdge !== "right")
    ) {
      return;
    }
    if (peekTimerRef.current) window.clearTimeout(peekTimerRef.current);
    peekTimerRef.current = window.setTimeout(() => {
      const pane = shellRef.current?.querySelector<HTMLElement>(".content");
      if (pane) savedScroll.current = { node: pane, offset: pane.scrollTop };
      setIsPeeking(true);
      const w = settings.compactMode ? compactWidth : fullWidth;
      const h = settings.compactMode
        ? COMPACT_HEIGHT
        : lastFullHeightRef.current;
      void setEdgePeek(true, w, h).catch((e) => {
        setIsPeeking(false);
        setErrorMsg(String(e));
      });
    }, 450);
  }

  function handleMouseEnterViewport() {
    if (peekTimerRef.current) {
      window.clearTimeout(peekTimerRef.current);
      peekTimerRef.current = null;
    }
    if (isPeeking) {
      setIsPeeking(false);
      maybeCheckForUpdate(30_000);
      const w = settings.compactMode ? compactWidth : fullWidth;
      const h = settings.compactMode
        ? COMPACT_HEIGHT
        : lastFullHeightRef.current;
      void setEdgePeek(false, w, h).catch((e) => {
        setIsPeeking(true);
        setErrorMsg(String(e));
      });
    }
  }

  const reveal = useRef(handleMouseEnterViewport);
  reveal.current = handleMouseEnterViewport;
  useEffect(() => {
    if (!inTauri) return;
    let dispose: (() => void) | undefined;
    let closed = false;
    void listen("office:expand", () => reveal.current()).then((off) => {
      if (closed) off();
      else dispose = off;
    });
    return () => {
      closed = true;
      dispose?.();
    };
  }, [inTauri]);

  useEffect(() => {
    if (
      !profileReady ||
      !inTauri ||
      !settings.edgeAutoHide ||
      isPeeking ||
      showSettings
    )
      return;
    const blur = () => {
      if (!document.querySelector(".viewport:hover"))
        handleMouseLeaveViewport();
    };
    window.addEventListener("blur", blur);
    const timer = window.setTimeout(() => {
      if (
        !document.querySelector(".viewport:hover") &&
        !document.querySelector("textarea:focus")
      )
        handleMouseLeaveViewport();
    }, 10000);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("blur", blur);
    };
  }, [
    profileReady,
    inTauri,
    settings.edgeAutoHide,
    settings.dockedEdge,
    isPeeking,
    showSettings,
    settings.compactMode,
  ]);
  async function handleTogglePin() {
    const next = !settings.alwaysOnTop;
    setSettings((prev) => ({ ...prev, alwaysOnTop: next }));
    try {
      await setAlwaysOnTop(next);
    } catch {
      setSettings((prev) => ({ ...prev, alwaysOnTop: !next }));
      setErrorMsg("항상 위 설정을 적용하지 못했습니다.");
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
      setSettings(settings);
      setErrorMsg("설정을 저장하지 못했습니다.");
    }
  }

  async function handleToggleWallAutoHide() {
    const turningOn = !settings.edgeAutoHide;
    let base = settings;
    if (turningOn && settings.dockedEdge === "none") {
      try {
        base = await dockToEdge("right");
      } catch {
        setErrorMsg("창을 화면 가장자리로 옮기지 못했습니다.");
        return;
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
      setSettings(settings);
      setErrorMsg("설정을 저장하지 못했습니다.");
    }
  }

  async function handleCopySummary() {
    if (!dashboard) return;
    try {
      const text = buildClipboardSummary(
        {
          ...dashboard,
          providers: originalProviders.map((p) => ({
            ...p,
            name: nickname(p.id, settings) + " (" + p.name + ")",
          })),
        },
        settings.displayMode,
        settings.showServiceApi,
        monitorEnabled ? pc.snapshot : null,
      );
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setErrorMsg("요약을 복사하지 못했습니다.");
    }
  }

  async function handleSaveSettings(next: AppSettings, keysChanged = false) {
    const saved = await saveSettings(next);
    settingsRef.current = saved;
    if (
      completedNotice &&
      !saved.enabledProviders[
        completedNotice.providerId as keyof AppSettings["enabledProviders"]
      ]
    )
      setCompletedNotice(null);
    setSettings(saved);
    // Renaming an assistant or changing the theme should not rescan local usage logs.
    const inputs = (v: AppSettings) =>
      JSON.stringify([
        v.enabledProviders,
        v.showServiceApi,
        v.serviceApiConfig,
        v.fxRate,
      ]);
    if (inputs(settings) !== inputs(saved) || keysChanged) {
      setPartial({});
      if (
        keysChanged ||
        JSON.stringify(settings.serviceApiConfig) !==
          JSON.stringify(saved.serviceApiConfig)
      ) {
        setDashboard((old) =>
          old
            ? {
                ...old,
                serviceApi: {
                  ...old.serviceApi,
                  status: "loading",
                  configured: false,
                  detail: "비용을 다시 조회하고 있습니다.",
                },
              }
            : old,
        );
      }
      void loadUsage(true);
    }
  }

  function handleOpenSettings() {
    const measured = shellRef.current
      ? shellRef.current.clientHeight
      : lastFullHeightRef.current - 2;
    const locked = Math.min(frameHeight, Math.max(580, measured));
    setSettingsHeight(locked);
    setShowSettings(true);
  }

  async function handleFooterUpdateCheck() {
    if (checkingFooterUpdate || isUpdating) return;
    setCheckingFooterUpdate(true);
    setFooterUpdateLabel("확인 중...");
    try {
      const msg = await runUpdateCheck(true);
      if (!inTauri) {
        setFooterUpdateLabel("예시 화면");
      } else if (msg.includes("새로 공개된 버전")) {
        setFooterUpdateLabel("새 버전 없음");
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

  const lastOK = useRef<Record<string, ProviderUsage>>({});
  useEffect(() => {
    for (const p of dashboard?.providers ?? []) {
      if (p.status === "ok" && p.windows.length) lastOK.current[p.id] = p;
      if (p.status === "not_configured" || p.status === "expired")
        delete lastOK.current[p.id];
    }
    for (const id of Object.keys(lastOK.current)) {
      if (
        !settings.enabledProviders[id as keyof AppSettings["enabledProviders"]]
      )
        delete lastOK.current[id];
    }
  }, [dashboard, settings.enabledProviders]);
  const allProviders = pendingProviders
    .map(
      (p) =>
        partial[p.id] ?? dashboard?.providers.find((x) => x.id === p.id) ?? p,
    )
    .filter(
      (p) =>
        settings.enabledProviders[
          p.id as keyof AppSettings["enabledProviders"]
        ] !== false,
    );
  const live = settings.showLiveActivity ? activities : {};
  const { items, automated, update, bulk, lastBulk } = useInbox(
    settings,
    profileReady,
    setErrorMsg,
  );
  const history = useHistory(dashboard?.providers);
  const unread = reviewCount(items);
  const pendingById: Record<string, number> = {};
  for (const r of items)
    if (r.state === "pending")
      pendingById[r.providerId] = (pendingById[r.providerId] || 0) + 1;
  const visibleProviders = linkedCards(allProviders).filter(
    (p) =>
      !settings.hideUnconfigured ||
      p.status !== "not_configured" ||
      p.windows.length ||
      p.todayTokens > 0 ||
      running(live[p.id]) ||
      Boolean(cheers[p.id]),
  );
  const originalProviders = visibleProviders.map(
    (p) => allProviders.find((x) => x.id === p.id) ?? p,
  );
  const tasks = sessions(visibleProviders, live);
  const working = tasks.filter((t) => t.state === "working").length;
  const waiting = tasks.filter((t) => t.state === "waiting").length;
  const hasUsage = dashboard !== null || Object.keys(partial).length > 0;
  const windows = quotas(originalProviders, nowMs);
  const chosen = focusQuota(windows, highlight);
  const locked = chosen != null && chosen.key === highlight;
  const most = focusQuota(windows, null);
  const mode = settings.displayMode;
  const gate = most ? tone(most.w.usedPercent, settings) : "ok";
  const modeLabel = modeName(mode);
  const selectedView =
    (view === "pc" && !monitorEnabled) ||
    (view === "cost" && !settings.showServiceApi) ||
    ((view === "activity" || view === "inbox") && !settings.showLiveActivity)
      ? "office"
      : view;
  useEffect(() => {
    if (
      selectedView !== "limits" ||
      !expandedId ||
      showSettings ||
      settings.compactMode
    )
      return;
    const frame = requestAnimationFrame(() => {
      const pane = shellRef.current?.querySelector<HTMLElement>(".content");
      const row = pane?.querySelector<HTMLElement>(".provider.open");
      if (pane && row) {
        const dy =
          row.getBoundingClientRect().top - pane.getBoundingClientRect().top;
        if (dy < 0 || dy + row.offsetHeight > pane.clientHeight)
          pane.scrollTop += dy - 5;
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [expandedId, selectedView, showSettings, settings.compactMode]);

  const shellStyle = {
    "--hud-opacity": settings.opacity,
    "--frame":
      (settings.compactMode && !showSettings ? compactWidth : fullWidth) + "px",
    "--max-height": frameHeight + "px",
  } as React.CSSProperties;
  function changeHighlight(key: string | null) {
    setHighlight(key);
    try {
      if (key) localStorage.setItem("highlightQuota", key);
      else localStorage.removeItem("highlightQuota");
    } catch {
      /* memory only */
    }
  }
  async function changeMode() {
    const next = {
      ...settings,
      displayMode: mode === "used" ? ("remaining" as const) : ("used" as const),
    };
    try {
      setSettings(await saveSettings(next));
    } catch {
      setErrorMsg("표시 방식을 저장할 수 없습니다.");
    }
  }
  const goSettings = (tab: SettingsTab) => {
    setSettingsTab(tab);
    handleOpenSettings();
  };
  const nav = [
    { id: "office", name: "사무실" },
    { id: "limits", name: "한도" },
    ...(settings.showLiveActivity
      ? [
          { id: "activity", name: "작업" },
          { id: "inbox", name: "결재함" },
        ]
      : []),
    ...(settings.showServiceApi ? [{ id: "cost", name: "API 비용" }] : []),
  ];
  const refreshBtn = (
    <button
      className="tool"
      aria-label="사용량 새로고침"
      title="새로고침 (R)"
      disabled={refreshing}
      onClick={() => {
        void loadUsage(true);
        maybeCheckForUpdate(15_000);
      }}
    >
      <RefreshCw size={15} className={refreshing ? "spin" : ""} />
    </button>
  );
  const expandBtn = (
    <button
      className="tool"
      title="펼치기 (M)"
      aria-label="펼치기"
      onClick={handleToggleCompact}
    >
      <Maximize2 size={15} />
    </button>
  );
  const settingsBtn = (
    <button
      className="tool"
      aria-label="설정"
      title="설정"
      onClick={() => goSettings("general")}
    >
      <Settings size={16} />
    </button>
  );
  const previewClass = inTauri ? "" : " preview";
  const strip = isPeeking ? (
    <div
      className={"peek " + gate + (unread ? " unread" : "")}
      onMouseEnter={handleMouseEnterViewport}
      onClick={handleMouseEnterViewport}
      title={BRAND + " 펼치기" + (unread ? " · 미확인 " + unread + "건" : "")}
    >
      <i />
      {unread > 0 && <b>{unread > 9 ? "9+" : unread}</b>}
    </div>
  ) : null;
  const folded = isPeeking
    ? {
        visibility: "hidden" as const,
        position: "fixed" as const,
        pointerEvents: "none" as const,
        width: fullWidth,
        height: frameHeight,
      }
    : undefined;
  if (settings.compactMode && !showSettings)
    return (
      <>
        {strip}
        <div
          style={folded}
          aria-hidden={isPeeking}
          className={"viewport" + previewClass}
          data-sprites={showSettings ? undefined : motion}
          onMouseLeave={handleMouseLeaveViewport}
          onMouseEnter={handleMouseEnterViewport}
        >
          <div
            className={"shell compact" + (isLargeText ? " large" : "")}
            style={shellStyle}
          >
            <div
              className="drag"
              data-tauri-drag-region
              onDoubleClick={handleToggleCompact}
            >
              <Mark size={23} />
            </div>
            <div className="strip">
              {visibleProviders.map((p) => {
                const best = focusQuota(quotas([p]), null);
                return (
                  <button
                    className={
                      "chip " + (best ? tone(best.w.usedPercent, settings) : "")
                    }
                    key={p.id}
                    title={
                      nickname(p.id, settings) +
                      " · " +
                      p.name +
                      " · " +
                      (best
                        ? best.w.label +
                          " " +
                          modeLabel +
                          " " +
                          pctLabel(best.w.usedPercent, mode)
                        : "한도 미제공")
                    }
                    onClick={() => {
                      setView("limits");
                      setExpandedId(p.id);
                      void handleToggleCompact();
                    }}
                  >
                    <Avatar
                      id={p.id}
                      dots={settings.showMascots}
                      size={20}
                      mood={
                        stateFor(
                          p,
                          live[p.id],
                          settings.showLiveActivity,
                          nowMs,
                        ) === "sleep"
                          ? "sleep"
                          : "happy"
                      }
                      working={running(live[p.id])}
                    />
                    {best
                      ? pctLabel(best.w.usedPercent, mode)
                      : p.todayTokens
                        ? formatTokens(p.todayTokens)
                        : "—"}
                    {running(live[p.id]) && <i />}
                  </button>
                );
              })}
              {monitorEnabled && (
                <SystemButton
                  {...pc}
                  compact
                  onClick={() => {
                    setView("pc");
                    void handleToggleCompact();
                  }}
                />
              )}
              {!visibleProviders.length && (
                <small>{loading ? "조회 중" : "표시할 한도가 없습니다"}</small>
              )}
              {settings.showServiceApi &&
                dashboard &&
                ["ok", "partial"].includes(dashboard.serviceApi.status) && (
                  <button
                    className="chip"
                    onClick={() => {
                      setView("cost");
                      void handleToggleCompact();
                    }}
                    title="API 비용"
                  >
                    {dashboard.serviceApi.status === "partial"
                      ? "일부"
                      : formatCompactKrw(dashboard.serviceApi.totalCostKrw)}
                  </button>
                )}
            </div>
            {refreshBtn}
            {expandBtn}
          </div>
        </div>
      </>
    );
  return (
    <>
      {strip}
      <div
        style={folded}
        aria-hidden={isPeeking}
        className={"viewport" + previewClass}
        data-sprites={showSettings ? undefined : motion}
        onMouseLeave={handleMouseLeaveViewport}
        onMouseEnter={handleMouseEnterViewport}
      >
        <main
          ref={shellRef}
          className={"shell" + (isLargeText ? " large" : "")}
          style={shellStyle}
        >
          {showSettings ? (
            <SettingsPanel
              settings={settings}
              initialTab={settingsTab}
              fixedHeight={Math.min(frameHeight, settingsHeight)}
              availableUpdate={availableUpdate}
              isUpdating={isUpdating}
              updatingPct={updatingPct}
              onSave={handleSaveSettings}
              onSettingsChanged={setSettings}
              onCheckUpdate={() => runUpdateCheck(false)}
              onInstallUpdate={() => void handleInstallUpdate()}
              onClose={() => setShowSettings(false)}
            />
          ) : (
            <>
              <header className="topbar">
                <div
                  className="drag"
                  data-tauri-drag-region
                  onDoubleClick={handleToggleCompact}
                >
                  <Mark />
                  <b>{BRAND}</b>
                  {!inTauri &&
                    (selectedView === "office" &&
                    settings.showMascots &&
                    settings.showLiveActivity ? (
                      <button
                        className="try-cheer"
                        title="예시 화면에서 만세 동작 보기"
                        onDoubleClick={(e) => e.stopPropagation()}
                        onClick={() => {
                          const target =
                            visibleProviders.find((p) => running(live[p.id])) ??
                            visibleProviders[0];
                          if (target)
                            celebrate({
                              providerId: target.id,
                              providerName: target.name,
                              sessionName: "완료 동작 예시",
                              completedAt: new Date().toISOString(),
                            });
                        }}
                      >
                        예시 ▶
                      </button>
                    ) : (
                      <small>예시</small>
                    ))}
                </div>
                {refreshBtn}
                <button
                  className="tool"
                  title={
                    settings.alwaysOnTop ? "항상 위 해제" : "항상 위에 고정"
                  }
                  aria-pressed={settings.alwaysOnTop}
                  onClick={handleTogglePin}
                >
                  {settings.alwaysOnTop ? (
                    <Pin size={15} />
                  ) : (
                    <PinOff size={15} />
                  )}
                </button>
                <button
                  className="tool"
                  title="한 줄로 접기 (M)"
                  onClick={handleToggleCompact}
                >
                  <Minimize2 size={15} />
                </button>
                {settingsBtn}
                <button
                  className="tool"
                  title={
                    selectedView === "office"
                      ? "트레이로 숨기기 (Esc)"
                      : "트레이로 숨기기"
                  }
                  onClick={() =>
                    inTauri
                      ? void hideToTray()
                      : setErrorMsg("데스크톱 앱에서는 트레이로 숨겨집니다.")
                  }
                >
                  <Minus size={20} />
                </button>
              </header>
              {availableUpdate && (
                <div className="banner">
                  <Download size={15} />
                  <span>새 버전 {availableUpdate.version}</span>
                  <button
                    disabled={isUpdating}
                    onClick={() => void handleInstallUpdate()}
                  >
                    {isUpdating
                      ? "설치 중 " +
                        (updatingPct == null ? "" : updatingPct + "%")
                      : "업데이트"}
                  </button>
                </div>
              )}
              {completedNotice &&
                settings.showLiveActivity &&
                settings.enabledProviders[
                  completedNotice.providerId as keyof AppSettings["enabledProviders"]
                ] &&
                !(
                  selectedView === "office" &&
                  settings.showMascots &&
                  visibleProviders.some(
                    (p) => p.id === completedNotice.providerId,
                  )
                ) && (
                  <div className="banner">
                    <Check size={15} />
                    <span>
                      {nickname(completedNotice.providerId, settings)} · 작업
                      완료 · {completedNotice.sessionName}
                    </span>
                    <button
                      aria-label="완료 알림 닫기"
                      onClick={() => setCompletedNotice(null)}
                    >
                      <X size={14} />
                    </button>
                  </div>
                )}
              {errorMsg && (
                <div className="banner problem" role="alert">
                  <CircleAlert size={15} />
                  <span>{errorMsg}</span>
                  <button aria-label="닫기" onClick={() => setErrorMsg(null)}>
                    <X size={14} />
                  </button>
                </div>
              )}
              {nav.length > 1 && (
                <nav aria-label="사용량 보기" className="office-nav">
                  {nav.map((t) => (
                    <button
                      key={t.id}
                      aria-pressed={selectedView === t.id}
                      onClick={() => {
                        selectJob(null);
                        setDaily(false);
                        setView(t.id as View);
                      }}
                    >
                      {t.name}
                      {t.id === "activity" && working > 0 && <em>{working}</em>}
                      {t.id === "inbox" && unread > 0 && (
                        <em className="mail-count">
                          {unread > 99 ? "99+" : unread}
                        </em>
                      )}
                    </button>
                  ))}
                </nav>
              )}
              <div
                className={
                  "content " + (selectedView === "office" ? "office-page" : "")
                }
                key={selectedView}
              >
                {profileReady &&
                  (selectedView === "office" || selectedView === "limits") && (
                    <QuotaNews settings={settings} now={nowMs} />
                  )}
                {profileReady && selectedView === "office" && (
                  <Office
                    pending={!hasUsage}
                    list={visibleProviders}
                    live={live}
                    cheers={cheers}
                    pendingById={pendingById}
                    questionCount={
                      items.filter((i) => i.question && i.state === "pending")
                        .length
                    }
                    onInbox={() => setView("inbox")}
                    tasks={tasks}
                    chosen={chosen}
                    pinned={locked}
                    settings={settings}
                    now={nowMs}
                    onPin={changeHighlight}
                    onTasks={(id) => {
                      if (inTauri && id && directSession(id)) {
                        void openWork(id).catch((e) => setErrorMsg(String(e)));
                        return;
                      }
                      setDaily(false);
                      selectJob(id ?? null);
                      setView("activity");
                    }}
                    onMode={() => void changeMode()}
                    onConnect={() => goSettings("providers")}
                  />
                )}
                {selectedView === "pc" ? (
                  <SystemMonitorSection
                    {...pc}
                    onClose={() => setView("office")}
                  />
                ) : selectedView === "inbox" ? (
                  <ReviewDesk
                    items={items}
                    automated={automated}
                    update={update}
                    bulk={bulk}
                    lastBulk={lastBulk}
                    now={nowMs}
                    settings={settings}
                  />
                ) : !hasUsage && selectedView === "office" && profileReady ? (
                  <div className="spotlight" role="status">
                    {loading || refreshing ? (
                      <>
                        <RefreshCw className="spin" size={14} />
                        <span>사용 한도를 집계하고 있어요.</span>
                      </>
                    ) : (
                      <>
                        <span>사용 한도 조회 실패</span>
                        <button
                          className="text-action"
                          onClick={() => void loadUsage(true)}
                        >
                          다시 시도
                        </button>
                      </>
                    )}
                  </div>
                ) : loading &&
                  (!hasUsage || (selectedView === "cost" && !dashboard)) &&
                  selectedView !== "activity" ? (
                  <div className="empty" role="status">
                    <RefreshCw className="spin" />
                    사용량을 확인하고 있습니다.
                  </div>
                ) : (!hasUsage || (selectedView === "cost" && !dashboard)) &&
                  selectedView !== "activity" ? (
                  <div className="empty">
                    <CircleAlert />
                    사용량을 불러오지 못했습니다.
                    <button
                      className="secondary"
                      onClick={() => void loadUsage(true)}
                    >
                      다시 시도
                    </button>
                  </div>
                ) : selectedView === "cost" && dashboard ? (
                  <ServiceApiSection
                    usage={dashboard.serviceApi}
                    now={nowMs}
                    onOpenSettings={() => goSettings("service")}
                  />
                ) : selectedView === "activity" ? (
                  <>
                    <div className="board-tabs">
                      <button
                        aria-pressed={!daily}
                        onClick={() => setDaily(false)}
                      >
                        업무 게시판
                      </button>
                      <button
                        aria-pressed={daily}
                        onClick={() => setDaily(true)}
                      >
                        오늘의 실적
                      </button>
                    </div>
                    {daily ? (
                      <Daily
                        list={allProviders}
                        settings={settings}
                        now={nowMs}
                        items={items}
                      />
                    ) : (
                      <>
                        <div className="section-title">
                          <strong>
                            진행 중 {working}건
                            {waiting > 0
                              ? " · 답변 대기 " + waiting + "건"
                              : ""}
                          </strong>
                          <small>
                            최근 15분 완료 {tasks.length - working - waiting}건
                          </small>
                        </div>
                        {tasks.length === 0 ? (
                          <div className="empty">
                            {settings.showMascots ? (
                              <Avatar id="room" dots size={55} mood="sleep" />
                            ) : (
                              <Activity size={27} />
                            )}
                            <h2>지금은 쉬는 시간이에요</h2>
                            <p>새로 시작하는 작업이 여기에 표시됩니다.</p>
                          </div>
                        ) : (
                          <div className="tasks">
                            {tasks.map((t, index) => (
                              <div
                                className={
                                  "task-entry" +
                                  (t.id === selectedJob ? " selected" : "")
                                }
                                tabIndex={-1}
                                key={t.id}
                              >
                                {index === working + waiting && (
                                  <div className="completion-heading">
                                    최근 완료
                                  </div>
                                )}
                                <div
                                  className={
                                    "task " +
                                    t.provider.id +
                                    (t.state === "working"
                                      ? " ongoing"
                                      : " done")
                                  }
                                >
                                  <Avatar
                                    id={t.provider.id}
                                    dots={settings.showMascots}
                                    size={34}
                                    working={t.state === "working"}
                                  />
                                  <div>
                                    <div className="between">
                                      <b>
                                        {nickname(t.provider.id, settings)}{" "}
                                        <small>{t.provider.name}</small>
                                      </b>
                                      {t.state === "waiting" ? (
                                        <span className="question">
                                          답변 대기
                                        </span>
                                      ) : t.state === "working" ? (
                                        <span className="running">
                                          <i />
                                          작업 중
                                        </span>
                                      ) : (
                                        <small>
                                          <CheckCircle2 size={12} /> 완료
                                        </small>
                                      )}
                                    </div>
                                    <p>{t.sessionName}</p>
                                    <SessionAction
                                      sessionId={t.id}
                                      title={t.sessionName}
                                      report={setErrorMsg}
                                    />
                                    <small>
                                      {t.project && t.project + " · "}
                                      {formatRelativeTime(t.updatedAt, nowMs)}
                                    </small>
                                  </div>
                                </div>
                              </div>
                            ))}
                          </div>
                        )}
                        <p className="note">
                          이 PC에 남은 최근 기록을 5초마다 확인합니다. 잠시
                          기록이 없으면 쉬는 모습으로 돌아갑니다. Copilot은 작업
                          기록을 읽지 않아 대기로 표시합니다.
                        </p>
                      </>
                    )}
                  </>
                ) : (
                  <>
                    {selectedView === "limits" && (
                      <Advisor
                        history={history}
                        settings={settings}
                        list={originalProviders}
                        now={nowMs}
                        open={(id) => setExpandedId(id)}
                      />
                    )}
                    {locked &&
                      most &&
                      most.key !== highlight &&
                      gate !== "ok" && (
                        <div className="alert-line">
                          <CircleAlert size={13} />
                          {nickname(most.p.id, settings)} · {most.w.label}{" "}
                          {pctLabel(most.w.usedPercent, "remaining")} 남음
                        </div>
                      )}
                    <div className="section-title quota-title">
                      <strong>조교별 한도</strong>
                      <button
                        className="text-action"
                        title="사용량과 잔여량 전환"
                        onClick={() => void changeMode()}
                      >
                        {modeLabel} 기준 <RefreshCw size={11} />
                      </button>
                    </div>
                    {selectedView === "office" ? (
                      <Overview
                        list={visibleProviders}
                        settings={settings}
                        now={nowMs}
                        open={(id) => {
                          setExpandedId(id);
                          setView("limits");
                        }}
                      />
                    ) : (
                      visibleProviders.map((p) => (
                        <ProviderRow
                          key={p.id}
                          p={p}
                          live={live[p.id]}
                          s={settings}
                          now={nowMs}
                          open={expandedId === p.id}
                          toggle={() =>
                            setExpandedId(expandedId === p.id ? null : p.id)
                          }
                          pin={highlight}
                          onPin={changeHighlight}
                          busy={refreshing || !!refreshingTokenId}
                          cancel={
                            refreshingTokenId === p.id
                              ? () =>
                                  void cancelRefresh().catch((e) =>
                                    setErrorMsg(String(e)),
                                  )
                              : undefined
                          }
                          retrying={refreshingTokenId === "retry-" + p.id}
                          previous={lastOK.current[p.id]}
                          refresh={handleRefreshToken}
                        />
                      ))
                    )}
                    {selectedView === "limits" &&
                      visibleProviders.length === 0 && (
                        <button
                          className="manage"
                          onClick={() => goSettings("providers")}
                        >
                          표시할 조교 선택
                        </button>
                      )}
                    {visibleProviders.length < allProviders.length && (
                      <button
                        className="manage"
                        onClick={() => goSettings("providers")}
                      >
                        <EyeOff size={13} />
                        숨긴 서비스{" "}
                        {allProviders.length - visibleProviders.length}개 관리
                      </button>
                    )}
                  </>
                )}
              </div>
              <footer data-tauri-drag-region>
                <span
                  className="stamp"
                  title={
                    dashboard
                      ? new Date(dashboard.fetchedAt).toLocaleString("ko-KR")
                      : undefined
                  }
                  data-tauri-drag-region
                >
                  <Clock3 size={12} />
                  {refreshing
                    ? !dashboard
                      ? "조회 중 " +
                        allProviders.filter((p) => p.status !== "loading")
                          .length +
                        "/" +
                        allProviders.length
                      : "새로고침 중"
                    : dashboard
                      ? formatRelativeTime(dashboard.fetchedAt, nowMs) + " 조회"
                      : "대기 중"}
                </span>
                <button
                  className="version"
                  onClick={handleFooterUpdateCheck}
                  title="업데이트 확인"
                  disabled={checkingFooterUpdate || isUpdating}
                >
                  {footerUpdateLabel ?? "v" + APP_VERSION}
                </button>
                <span className="spacer" data-tauri-drag-region />
                {monitorEnabled && (
                  <SystemButton
                    {...pc}
                    selected={selectedView === "pc"}
                    onClick={() =>
                      setView(selectedView === "pc" ? "office" : "pc")
                    }
                  />
                )}
                <button
                  className="tool"
                  title={copied ? "복사했습니다" : "요약 복사"}
                  disabled={!dashboard}
                  onClick={handleCopySummary}
                >
                  {copied ? <Check size={14} /> : <Copy size={14} />}
                </button>
                <button
                  className="tool"
                  title="가장자리 자동 숨김"
                  aria-pressed={settings.edgeAutoHide}
                  onClick={handleToggleWallAutoHide}
                >
                  {settings.dockedEdge === "left" ? (
                    <PanelLeftClose size={15} />
                  ) : (
                    <PanelRightClose size={15} />
                  )}
                </button>
              </footer>
            </>
          )}
        </main>
      </div>
    </>
  );
}
