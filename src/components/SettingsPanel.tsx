import { StationArt } from "./RoomArt";
import { useCharacterMotion } from "../utils/motion";
import { friends, nickname } from "../utils/office";
import { useState, useEffect, useRef } from "react";
import { ArrowLeft, Bell, Download, Trash2, ChevronDown } from "lucide-react";
import { APP_VERSION, type AppSettings, type ServiceApiConfig } from "../types";
import {
  type AvailableUpdate,
  deleteSecret,
  dockToEdge,
  saveSecret,
  sendTestNotification,
  isTauriRuntime,
} from "../api/tauri";
import { providers } from "../utils/quota";
import { Connect } from "./ProviderRow";
import { Avatar, BRAND } from "./Brand";

export type SettingsTab = "general" | "providers" | "alerts" | "service";
type ToggleKey = {
  [K in keyof AppSettings]-?: AppSettings[K] extends boolean ? K : never;
}[keyof AppSettings];
type SecKey = Parameters<typeof saveSecret>[0];
interface Props {
  settings: AppSettings;
  fixedHeight: number;
  initialTab: SettingsTab;
  availableUpdate: AvailableUpdate | null;
  isUpdating: boolean;
  updatingPct: number | null;
  onSave: (next: AppSettings, keysChanged?: boolean) => Promise<void>;
  onSettingsChanged: (next: AppSettings) => void;
  onCheckUpdate: () => Promise<string>;
  onInstallUpdate: () => void;
  onClose: () => void;
}
function Switch({
  name,
  desc,
  checked,
  set,
}: {
  name: string;
  desc?: string;
  checked: boolean;
  set: (value: boolean) => void;
}) {
  return (
    <label className="setting">
      <span>
        {name}
        {desc && <small>{desc}</small>}
      </span>
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(e) => set(e.target.checked)}
      />
    </label>
  );
}
type Secrets = Partial<Record<SecKey, string>>;
function Secret({
  name,
  kind,
  exists,
  update,
  notify,
  values,
  change,
  locked,
}: {
  name: string;
  kind: SecKey;
  exists: boolean;
  update: (s: AppSettings) => void;
  notify: (message: string) => void;
  values: Secrets;
  change: (kind: SecKey, value: string) => void;
  locked: boolean;
}) {
  const value = values[kind] ?? "";
  const [deleting, setDeleting] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const busy = locked || deleting;
  async function remove() {
    setDeleting(true);
    try {
      update(await deleteSecret(kind));
      change(kind, "");
      setConfirm(false);
      notify("저장된 인증 정보를 삭제했습니다.");
    } catch (e) {
      notify(String(e));
    } finally {
      setDeleting(false);
    }
  }
  return (
    <div className="credential">
      <label>
        {name}
        <small>{value ? "저장 대기" : exists ? "저장됨" : "미등록"}</small>
        <input
          type="password"
          placeholder={
            isTauriRuntime()
              ? exists
                ? "새 값으로 변경"
                : "인증 정보 입력"
              : "데스크톱에서만 입력 가능"
          }
          disabled={busy || !isTauriRuntime()}
          autoComplete="off"
          spellCheck={false}
          value={value}
          onChange={(e) => change(kind, e.target.value)}
        />
      </label>
      <div className="inline">
        {confirm ? (
          <>
            <button className="secondary" onClick={() => setConfirm(false)}>
              취소
            </button>
            <button
              className="danger"
              disabled={busy}
              onClick={() => void remove()}
            >
              저장한 키 삭제
            </button>
          </>
        ) : (
          <>
            {value && (
              <button
                type="button"
                className="text-action"
                disabled={busy}
                onClick={() => change(kind, "")}
              >
                입력 취소
              </button>
            )}
            {exists && (
              <button className="text-action" onClick={() => setConfirm(true)}>
                <Trash2 size={14} />
                삭제
              </button>
            )}
          </>
        )}
      </div>
    </div>
  );
}
export function SettingsPanel({
  settings,
  fixedHeight,
  initialTab,
  availableUpdate,
  isUpdating,
  updatingPct,
  onSave,
  onSettingsChanged,
  onCheckUpdate,
  onInstallUpdate,
  onClose,
}: Props) {
  const [draft, setDraft] = useState(settings);
  const motion = useCharacterMotion(draft.characterMotion);
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [saving, setSaving] = useState(false);
  const [checking, setChecking] = useState(false);
  const [discard, setDiscard] = useState(false);
  const [msg, setMsg] = useState("");
  const notice = useRef<number | undefined>(undefined);
  const [values, setValues] = useState<Secrets>({});
  const pendingKeys = (Object.keys(values) as SecKey[]).filter(
    (key) => !!values[key]?.trim(),
  );
  function change(kind: SecKey, value: string) {
    setValues((v) => ({ ...v, [kind]: value }));
    setDiscard(false);
  }
  const cfg = draft.serviceApiConfig;
  const changedServer =
    cfg.customServerUrl !== settings.serviceApiConfig.customServerUrl ||
    cfg.customAuthHeaderName !== settings.serviceApiConfig.customAuthHeaderName;
  const patch = (partial: Partial<AppSettings>) => {
    setDraft((old) => ({ ...old, ...partial }));
    setDiscard(false);
  };
  const config = (partial: Partial<ServiceApiConfig>) =>
    patch({ serviceApiConfig: { ...cfg, ...partial } });
  function toast(text: string) {
    window.clearTimeout(notice.current);
    setMsg(text);
    notice.current = window.setTimeout(() => setMsg(""), 4000);
  }
  const dirty =
    pendingKeys.length > 0 ||
    JSON.stringify(draft) !== JSON.stringify(settings);
  function back() {
    if (saving) return;
    if (!dirty) onClose();
    else setDiscard((v) => !v);
  }
  useEffect(() => {
    window.addEventListener("settings:back", back);
    return () => window.removeEventListener("settings:back", back);
  });
  useEffect(() => () => window.clearTimeout(notice.current), []);
  const flag = (key: ToggleKey, name: string, desc?: string) => (
    <Switch
      name={name}
      desc={desc}
      checked={draft[key]}
      set={(v) => patch({ [key]: v })}
    />
  );
  const keysUpdated = useRef(false);
  function syncKeys(saved: AppSettings) {
    keysUpdated.current = true;
    const { hasCustomAuthSecret, hasAnthropicAdminKey, hasOpenaiAdminKey } =
      saved.serviceApiConfig;
    config({ hasCustomAuthSecret, hasAnthropicAdminKey, hasOpenaiAdminKey });
    onSettingsChanged(saved);
  }
  async function save() {
    if (
      draft.warnThreshold < 50 ||
      draft.warnThreshold > 95 ||
      draft.criticalThreshold > 100 ||
      draft.criticalThreshold < draft.warnThreshold + 5
    ) {
      setTab("alerts");
      toast("주의는 50~95%, 경고는 주의보다 5%p 이상 높게 설정하세요.");
      return;
    }
    if (draft.fxRate <= 100 || draft.fxRate > 10000) {
      setTab("service");
      toast("환율은 100원 초과 10,000원 이하로 입력하세요.");
      return;
    }
    if (cfg.mode === "custom_server") {
      try {
        const url = new URL(cfg.customServerUrl);
        if (
          url.protocol !== "https:" ||
          url.username ||
          url.password ||
          url.hash
        )
          throw Error();
      } catch {
        setTab("service");
        toast("인증 정보가 없는 HTTPS 리포트 주소를 입력하세요.");
        return;
      }
    }
    setSaving(true);
    try {
      for (const key of pendingKeys) {
        if (
          (key === "custom_server_auth" && cfg.mode !== "custom_server") ||
          (key !== "custom_server_auth" && cfg.mode !== "provider_admin")
        ) {
          setTab("service");
          toast("입력한 키의 비용 출처를 확인하세요.");
          return;
        }
        const next = await saveSecret(
          key,
          values[key]!,
          key === "custom_server_auth" ? cfg : undefined,
        );
        keysUpdated.current = true;
        change(key, "");
        onSettingsChanged(next);
      }
      await onSave(
        {
          ...draft,
          windowX: settings.windowX,
          windowY: settings.windowY,
          dockedEdge: settings.dockedEdge,
        },
        pendingKeys.length > 0 || keysUpdated.current,
      );
      onClose();
    } catch (e) {
      toast("저장하지 못했습니다. " + String(e));
    } finally {
      setSaving(false);
    }
  }
  async function dock(edge: "left" | "right" | "bottom_right") {
    try {
      const next = await dockToEdge(edge);
      onSettingsChanged(next);
      patch({
        dockedEdge: next.dockedEdge,
        windowX: next.windowX,
        windowY: next.windowY,
      });
      toast("창 위치를 변경했습니다.");
    } catch (e) {
      toast(String(e));
    }
  }
  const secretProps = {
    update: syncKeys,
    notify: toast,
    values,
    change,
    locked: saving,
  };
  const tabs = [
    ["general", "화면"],
    ["providers", "AI 연결"],
    ["alerts", "알림"],
    ["service", "API 비용"],
  ] as const;
  return (
    <div className="prefs" style={{ height: fixedHeight - 2 }}>
      <header className="topbar">
        <button
          className="tool"
          aria-label="돌아가기"
          onClick={back}
          disabled={saving}
        >
          <ArrowLeft size={18} />
        </button>
        <div className="drag" data-tauri-drag-region>
          <b>설정</b>
          <small>{BRAND}</small>
        </div>
        <button
          className="primary"
          disabled={saving}
          onClick={() => void save()}
        >
          {saving ? "저장 중" : pendingKeys.length ? "키와 설정 저장" : "저장"}
        </button>
      </header>
      <div className="updates">
        <span>v{APP_VERSION}</span>
        {availableUpdate ? (
          <button
            className="text-action"
            disabled={isUpdating}
            onClick={onInstallUpdate}
          >
            <Download size={13} />
            {isUpdating
              ? "설치 중 " + (updatingPct == null ? "" : updatingPct + "%")
              : "v" + availableUpdate.version + " 설치"}
          </button>
        ) : (
          <button
            className="text-action"
            disabled={checking}
            onClick={async () => {
              setChecking(true);
              try {
                toast(await onCheckUpdate());
              } catch (e) {
                toast(String(e));
              } finally {
                setChecking(false);
              }
            }}
          >
            {checking ? "확인 중…" : "업데이트 확인"}
          </button>
        )}
      </div>
      <nav aria-label="설정 항목">
        {tabs.map(([id, name]) => (
          <button
            key={id}
            aria-pressed={tab === id}
            disabled={saving}
            onClick={() => {
              setTab(id);
              setDiscard(false);
            }}
          >
            {name}
          </button>
        ))}
      </nav>
      {discard && (
        <div className="banner problem">
          <span>변경한 설정을 버릴까요?</span>
          <button onClick={() => setDiscard(false)}>취소</button>
          <button onClick={onClose}>버리기</button>
        </div>
      )}
      {msg && (
        <div className="banner" role="status">
          <span>{msg}</span>
        </div>
      )}
      <div className="content" key={tab}>
        {tab === "general" && (
          <>
            <h3>표시 방식</h3>
            <label className="setting">
              한도 기준
              <select
                value={draft.displayMode}
                onChange={(e) =>
                  patch({
                    displayMode: e.target.value as AppSettings["displayMode"],
                  })
                }
              >
                <option value="remaining">잔여량</option>
                <option value="used">사용량</option>
              </select>
            </label>
            <label className="setting">
              글자 크기
              <select
                value={draft.fontSize}
                onChange={(e) =>
                  patch({ fontSize: e.target.value as AppSettings["fontSize"] })
                }
              >
                <option value="normal">보통</option>
                <option value="large">크게</option>
              </select>
            </label>
            <label className="setting">
              불투명도
              <input
                aria-label="불투명도"
                type="range"
                min="60"
                max="100"
                value={Math.round(draft.opacity * 100)}
                onChange={(e) => patch({ opacity: +e.target.value / 100 })}
              />
              <small>{Math.round(draft.opacity * 100)}%</small>
            </label>
            {flag(
              "showMascots",
              "도트 캐릭터",
              "한도와 작업 상태에 따라 조교가 일하거나 쉬고 잠들어요.",
            )}
            {draft.showMascots && (
              <div className="motion-control" data-sprites={motion}>
                <div className="motion-sample" aria-hidden="true">
                  <StationArt id="codex" state="work" mood="happy" />
                </div>
                <label>
                  캐릭터 애니메이션
                  <select
                    aria-label="캐릭터 애니메이션"
                    value={draft.characterMotion ?? "system"}
                    onChange={(e) =>
                      patch({
                        characterMotion: e.target
                          .value as AppSettings["characterMotion"],
                      })
                    }
                  >
                    <option value="on">항상 켜기</option>
                    <option value="system">Windows 설정 따르기</option>
                    <option value="off">끄기</option>
                  </select>
                </label>
                <small>
                  {draft.characterMotion === "system"
                    ? motion === "on"
                      ? "Windows에서 애니메이션을 허용하고 있어요."
                      : "Windows 효과가 꺼져 있어요. ‘항상 켜기’를 선택하면 이 앱에서만 움직입니다."
                    : motion === "on"
                      ? "이 앱에서만 캐릭터가 움직입니다."
                      : "캐릭터의 동작을 멈추고 상태만 표시합니다."}
                </small>
              </div>
            )}
            {flag(
              "showSystemMonitor",
              "PC의 CPU·메모리 사용량 표시",
              "이 PC에서만 3초마다 확인합니다. 창을 숨기면 측정을 쉽니다.",
            )}
            {flag("showLiveActivity", "작업 현황과 세션 제목 표시")}
            <h3>창 위치</h3>
            {flag("alwaysOnTop", "항상 위에 고정")}
            {flag("snapToEdges", "화면 가장자리에 붙이기")}
            {flag(
              "edgeAutoHide",
              "가장자리에서 자동 숨김",
              "접힌 창에 마우스를 올리면 다시 열립니다.",
            )}
            <div className="docks">
              {(
                [
                  ["left", "왼쪽"],
                  ["right", "오른쪽"],
                  ["bottom_right", "오른쪽 아래"],
                ] as const
              ).map(([id, name]) => (
                <button
                  className="secondary"
                  key={id}
                  onClick={() => void dock(id)}
                >
                  {name}
                </button>
              ))}
            </div>
            <p className="note">위치 버튼은 즉시 적용됩니다.</p>
            <h3>실행과 업데이트</h3>
            {flag("autostart", "Windows 시작 시 실행")}
            {flag(
              "autoUpdate",
              "자동 업데이트",
              "새 버전을 설치한 뒤 앱을 다시 시작합니다.",
            )}
            <label className="setting">
              자동 새로고침
              <select
                value={draft.pollIntervalSec}
                onChange={(e) => patch({ pollIntervalSec: +e.target.value })}
              >
                {[...new Set([120, 180, 300, 600, draft.pollIntervalSec])].map(
                  (sec) => (
                    <option key={sec} value={sec}>
                      {sec % 60 ? sec + "초" : sec / 60 + "분"}
                    </option>
                  ),
                )}
              </select>
            </label>
            <p className="note">
              {draft.shortcut
                .replace("CommandOrControl", "Ctrl")
                .split("+")
                .join(" + ")}
              　창 열기·숨기기
              <br />
              R　새로고침　 M　한 줄 보기　 Esc　닫기
            </p>
          </>
        )}
        {tab === "providers" && (
          <>
            {flag(
              "autoReconnect",
              "연결 끊김 자동 복구",
              "15초마다 연결 상태를 살피고, 끊긴 조교만 30초부터 최대 5분 간격으로 다시 확인합니다. 로그인이 필요할 때는 직접 연결해 주세요.",
            )}
            {flag("hideUnconfigured", "미연결 서비스 숨기기")}
            <h3>조교 이름과 연결</h3>
            {providers.map(([id, name, desc]) => (
              <div className="connect-row" key={id}>
                <div className="inline">
                  <Avatar id={id} dots={draft.showMascots} />
                  <Switch
                    name={name + " · " + nickname(id, draft)}
                    desc={desc}
                    checked={draft.enabledProviders[id]}
                    set={(v) =>
                      patch({
                        enabledProviders: {
                          ...draft.enabledProviders,
                          [id]: v,
                        },
                      })
                    }
                  />
                </div>
                <div className="rename-friend">
                  <span>부를 이름</span>
                  <input
                    type="text"
                    maxLength={6}
                    aria-label={name + " 이름"}
                    value={draft.nicknames?.[id] ?? ""}
                    placeholder={friends[id]}
                    onChange={(e) =>
                      patch({
                        nicknames: { ...draft.nicknames, [id]: e.target.value },
                      })
                    }
                  />
                  <button
                    type="button"
                    className="text-action"
                    disabled={!draft.nicknames?.[id]}
                    onClick={() =>
                      patch({ nicknames: { ...draft.nicknames, [id]: "" } })
                    }
                  >
                    기본값
                  </button>
                </div>
                <details>
                  <summary>
                    연결 방법 <ChevronDown size={12} />
                  </summary>
                  <Connect id={id} />
                </details>
              </div>
            ))}
            <p className="note">
              설치·로그인을 열면 해당 서비스의 명령을 PowerShell에서 실행합니다.
              연결할 서비스만 선택하세요.
            </p>
          </>
        )}
        {tab === "alerts" && (
          <>
            <h3>사용 한도</h3>
            {flag(
              "notificationsEnabled",
              "사용량 알림",
              "각 한도에서 지정한 사용률에 도달할 때 알립니다.",
            )}
            <label className="setting">
              주의 사용률 (%)
              <input
                type="number"
                min="50"
                max="95"
                value={draft.warnThreshold || ""}
                onChange={(e) => patch({ warnThreshold: +e.target.value })}
              />
            </label>
            <label className="setting">
              경고 사용률 (%)
              <input
                type="number"
                min="55"
                max="100"
                value={draft.criticalThreshold || ""}
                onChange={(e) => patch({ criticalThreshold: +e.target.value })}
              />
            </label>
            <p className="note">
              잔여량으로 볼 때도 사용률을 기준으로 알립니다. 예를 들어 90%
              경고는 10% 남았을 때 표시됩니다.
            </p>
            <h3>작업 알림</h3>
            {flag(
              "notifyTaskComplete",
              "작업 완료 알림",
              "활성화한 조교의 완료 소식을 Windows로 받습니다.",
            )}
            {draft.notifyTaskComplete &&
              draft.showLiveActivity &&
              flag(
                "notificationTitles",
                "알림에 작업 제목 표시",
                "끄면 조교 이름과 완료 여부만 표시합니다.",
              )}
            <button
              className="secondary"
              onClick={async () => {
                try {
                  if (!isTauriRuntime()) {
                    toast("데스크톱 앱에서만 전송합니다.");
                    return;
                  }
                  await sendTestNotification();
                  toast("테스트 알림을 보냈습니다.");
                } catch (e) {
                  toast(String(e));
                }
              }}
            >
              <Bell size={13} />
              테스트 알림 보내기
            </button>
          </>
        )}
        {tab === "service" && (
          <>
            {flag("showServiceApi", "API 비용 탭 표시")}
            <label className="field">
              비용 출처
              <select
                disabled={saving || pendingKeys.length > 0}
                value={cfg.mode}
                onChange={(e) =>
                  config({ mode: e.target.value as ServiceApiConfig["mode"] })
                }
              >
                <option value="none">연결 안 함</option>
                <option value="custom_server">자체 서버 리포트</option>
                <option value="provider_admin">
                  Anthropic · OpenAI 관리자 API
                </option>
              </select>
            </label>
            {cfg.mode !== "none" && (
              <>
                <label className="setting">
                  집계 기간
                  <select
                    value={cfg.customServerPeriod}
                    onChange={(e) =>
                      config({
                        customServerPeriod: e.target
                          .value as ServiceApiConfig["customServerPeriod"],
                      })
                    }
                  >
                    <option value="1d">최근 24시간</option>
                    <option value="7d">최근 7일</option>
                    <option value="30d">최근 30일</option>
                  </select>
                </label>
                <label className="setting">
                  달러당 환율 (원)
                  <input
                    type="number"
                    value={draft.fxRate || ""}
                    onChange={(e) => patch({ fxRate: +e.target.value })}
                  />
                </label>
                <p className="note key-guide">
                  {pendingKeys.length
                    ? "위쪽 ‘키와 설정 저장’을 누르면 Windows 자격 증명 관리자에 저장합니다. 출처를 바꾸려면 입력을 취소하세요."
                    : "키는 위쪽 저장 버튼으로 Windows 자격 증명 관리자에 보관합니다."}
                </p>
                {cfg.mode === "custom_server" ? (
                  <>
                    <label className="field">
                      리포트 주소
                      <input
                        type="url"
                        spellCheck="false"
                        autoComplete="off"
                        placeholder="https://…/usage-report/overview"
                        disabled={saving || !!values.custom_server_auth}
                        value={cfg.customServerUrl}
                        onChange={(e) =>
                          config({ customServerUrl: e.target.value })
                        }
                      />
                    </label>
                    <label className="field">
                      인증 헤더
                      <select
                        disabled={saving || !!values.custom_server_auth}
                        value={cfg.customAuthHeaderName}
                        onChange={(e) =>
                          config({ customAuthHeaderName: e.target.value })
                        }
                      >
                        {[
                          ...new Set([
                            "Authorization",
                            "Cookie",
                            "X-API-Key",
                            cfg.customAuthHeaderName,
                          ]),
                        ].map((x) => (
                          <option key={x}>{x}</option>
                        ))}
                      </select>
                    </label>
                    {changedServer &&
                      settings.serviceApiConfig.hasCustomAuthSecret && (
                        <p className="note key-guide">
                          주소 또는 헤더가 달라졌습니다. 기존 키는 전송되지
                          않습니다.
                        </p>
                      )}
                    <Secret
                      key="server"
                      kind="custom_server_auth"
                      name="서버 토큰 또는 쿠키"
                      exists={!changedServer && cfg.hasCustomAuthSecret}
                      {...secretProps}
                    />
                  </>
                ) : (
                  <>
                    <Secret
                      key="anthropic"
                      kind="anthropic_admin_key"
                      name="Anthropic 관리자 키"
                      exists={cfg.hasAnthropicAdminKey}
                      {...secretProps}
                    />
                    <Secret
                      key="openai"
                      kind="openai_admin_key"
                      name="OpenAI 관리자 키"
                      exists={cfg.hasOpenaiAdminKey}
                      {...secretProps}
                    />
                  </>
                )}
                <p className="note">
                  인증 정보는 Windows 자격 증명 관리자에 저장됩니다. 키
                  저장·삭제는 즉시 적용됩니다.
                </p>
              </>
            )}
            {cfg.mode === "none" && (
              <p className="note">
                서비스의 구독 한도와 별개로 API 호출 수, 금액과 항목별 내역을
                표시합니다.
              </p>
            )}
          </>
        )}
      </div>
    </div>
  );
}
