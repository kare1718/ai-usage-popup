import { useState } from "react";
import {
  ArrowLeft,
  Bell,
  Check,
  Copy,
  Download,
  KeyRound,
  PanelLeft,
  PanelRight,
  Terminal,
  Trash2,
} from "lucide-react";
import { APP_VERSION, type AppSettings } from "../types";
import {
  type AvailableUpdate,
  deleteSecret,
  dockToEdge,
  launchCliSetup,
  saveSecret,
  sendTestNotification,
} from "../api/tauri";
import { PixelMascot } from "./PixelMascot";
import teamKanginLogo from "../assets/team-kangin-dark.png";

interface SettingsPanelProps {
  settings: AppSettings;
  fixedHeight: number;
  availableUpdate: AvailableUpdate | null;
  isUpdating: boolean;
  updatingPct: number | null;
  onSave: (next: AppSettings) => Promise<void>;
  onSettingsChanged: (next: AppSettings) => void;
  onCheckUpdate: () => Promise<string>;
  onInstallUpdate: () => void;
  onClose: () => void;
}

type TabId = "general" | "providers" | "service";

export function SettingsPanel({
  settings,
  fixedHeight,
  availableUpdate,
  isUpdating,
  updatingPct,
  onSave,
  onSettingsChanged,
  onCheckUpdate,
  onInstallUpdate,
  onClose,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [tab, setTab] = useState<TabId>("general");
  const [saving, setSaving] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const [customSecretInput, setCustomSecretInput] = useState("");
  const [anthKeyInput, setAnthKeyInput] = useState("");
  const [oaiKeyInput, setOaiKeyInput] = useState("");

  function showToast(msg: string) {
    setToast(msg);
    window.setTimeout(() => setToast(null), 2600);
  }

  async function handleSaveAll() {
    setSaving(true);
    try {
      await onSave(draft);
      showToast("설정이 저장되었습니다.");
    } catch (e) {
      showToast(`저장 실패: ${String(e)}`);
    } finally {
      setSaving(false);
    }
  }

  async function handleDock(edge: "left" | "right" | "bottom_right") {
    try {
      const updated = await dockToEdge(edge);
      setDraft((prev) => ({
        ...prev,
        dockedEdge: updated.dockedEdge,
        windowX: updated.windowX,
        windowY: updated.windowY,
      }));
      onSettingsChanged(updated);
      showToast(
        edge === "left"
          ? "좌측 모니터 벽에 붙였습니다."
          : edge === "right"
            ? "우측 모니터 벽에 붙였습니다."
            : "우측 하단 기본 위치로 이동했습니다.",
      );
    } catch (e) {
      showToast(`위치 이동 실패: ${String(e)}`);
    }
  }

  async function handleManualUpdateCheck() {
    setCheckingUpdate(true);
    try {
      const msg = await onCheckUpdate();
      showToast(msg);
    } catch (e) {
      showToast(`업데이트 확인 실패: ${String(e)}`);
    } finally {
      setCheckingUpdate(false);
    }
  }

  async function handleSaveSecret(
    keyName: "custom_server_auth" | "anthropic_admin_key" | "openai_admin_key",
    value: string,
    clearInput: () => void,
  ) {
    if (!value.trim()) return;
    try {
      const updated = await saveSecret(keyName, value);
      setDraft((prev) => ({
        ...prev,
        serviceApiConfig: {
          ...prev.serviceApiConfig,
          hasCustomAuthSecret: updated.serviceApiConfig.hasCustomAuthSecret,
          hasAnthropicAdminKey: updated.serviceApiConfig.hasAnthropicAdminKey,
          hasOpenaiAdminKey: updated.serviceApiConfig.hasOpenaiAdminKey,
        },
      }));
      onSettingsChanged(updated);
      clearInput();
      showToast("Windows 자격 증명 관리자에 안전하게 저장되었습니다.");
    } catch (e) {
      showToast(`키 저장 실패: ${String(e)}`);
    }
  }

  async function handleDeleteSecret(
    keyName: "custom_server_auth" | "anthropic_admin_key" | "openai_admin_key",
  ) {
    try {
      const updated = await deleteSecret(keyName);
      setDraft((prev) => ({
        ...prev,
        serviceApiConfig: {
          ...prev.serviceApiConfig,
          hasCustomAuthSecret: updated.serviceApiConfig.hasCustomAuthSecret,
          hasAnthropicAdminKey: updated.serviceApiConfig.hasAnthropicAdminKey,
          hasOpenaiAdminKey: updated.serviceApiConfig.hasOpenaiAdminKey,
        },
      }));
      onSettingsChanged(updated);
      showToast("저장된 키를 삭제했습니다.");
    } catch (e) {
      showToast(`삭제 실패: ${String(e)}`);
    }
  }

  return (
    <div className="settings-panel" style={{ height: fixedHeight }}>
      <div className="settings-topbar" data-tauri-drag-region>
        <button type="button" className="icon-btn" onClick={onClose} title="돌아가기">
          <ArrowLeft size={14} />
        </button>
        <span className="settings-heading" data-tauri-drag-region>
          <img src={teamKanginLogo} alt="TEAM KANG:IN" className="settings-brand-logo" />
          설정
        </span>
        <button
          type="button"
          className="save-pill-btn"
          onClick={handleSaveAll}
          disabled={saving}
        >
          <Check size={12} />
          {saving ? "저장 중" : "저장"}
        </button>
      </div>

      <div className="settings-update-strip">
        <div className="settings-version-meta">
          <span className="settings-version-tag">v{APP_VERSION}</span>
          {availableUpdate ? (
            <span className="settings-update-badge is-ready">
              v{availableUpdate.version} 출시됨
            </span>
          ) : (
            <span className="settings-update-badge">
              {draft.autoUpdate ? "자동 업데이트 ON" : "수동 업데이트"}
            </span>
          )}
        </div>
        <div className="settings-quick-actions">
          {availableUpdate ? (
            <button
              type="button"
              className="quick-update-btn is-primary"
              disabled={isUpdating}
              onClick={onInstallUpdate}
            >
              <Download size={12} />
              {isUpdating
                ? updatingPct !== null
                  ? `설치 중 ${updatingPct}%`
                  : "다운로드 중..."
                : "지금 설치"}
            </button>
          ) : (
            <button
              type="button"
              className="quick-update-btn"
              disabled={checkingUpdate}
              onClick={() => void handleManualUpdateCheck()}
            >
              <Download size={12} />
              {checkingUpdate ? "확인 중..." : "업데이트 확인"}
            </button>
          )}
          <button
            type="button"
            className="quick-icon-btn"
            title="Windows 테스트 알림 보내기"
            onClick={() => {
              sendTestNotification()
                .then(() => showToast("테스트 알림을 보냈습니다."))
                .catch((e) => showToast(`알림 실패: ${String(e)}`));
            }}
          >
            <Bell size={13} />
          </button>
        </div>
      </div>

      <div className="settings-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "general"}
          className={`tab-btn ${tab === "general" ? "is-active" : ""}`}
          onClick={() => setTab("general")}
        >
          일반 · 벽면
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "providers"}
          className={`tab-btn ${tab === "providers" ? "is-active" : ""}`}
          onClick={() => setTab("providers")}
        >
          AI 조교
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "service"}
          className={`tab-btn ${tab === "service" ? "is-active" : ""}`}
          onClick={() => setTab("service")}
        >
          운영 API
        </button>
      </div>

      <div className="settings-scroll">
        {tab === "general" && (
          <div className="settings-group">
            <label className="setting-row">
              <span>항상 위에 고정</span>
              <input
                type="checkbox"
                checked={draft.alwaysOnTop}
                onChange={(e) => setDraft({ ...draft, alwaysOnTop: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <div>
                <div>모니터 벽 자석 스냅</div>
                <div className="setting-sub">화면 가장자리 근처로 드래그하면 착 붙습니다</div>
              </div>
              <input
                type="checkbox"
                checked={draft.snapToEdges}
                onChange={(e) => setDraft({ ...draft, snapToEdges: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <div>
                <div>벽면 자동 숨김 (마우스 호버 열림)</div>
                <div className="setting-sub">좌/우 벽에 붙인 상태에서 커서를 떼면 얇게 접힙니다</div>
              </div>
              <input
                type="checkbox"
                checked={draft.edgeAutoHide}
                onChange={(e) => setDraft({ ...draft, edgeAutoHide: e.target.checked })}
              />
            </label>

            <div className="dock-btn-row">
              <button
                type="button"
                className={`dock-btn ${draft.dockedEdge === "left" ? "is-active" : ""}`}
                onClick={() => void handleDock("left")}
              >
                <PanelLeft size={12} /> 좌측 벽
              </button>
              <button
                type="button"
                className={`dock-btn ${draft.dockedEdge === "right" ? "is-active" : ""}`}
                onClick={() => void handleDock("right")}
              >
                <PanelRight size={12} /> 우측 벽
              </button>
              <button
                type="button"
                className="dock-btn"
                onClick={() => void handleDock("bottom_right")}
              >
                우측 하단
              </button>
            </div>

            <div className="setting-label-row">
              <span>한도 표시 방식</span>
              <select
                className="compact-select"
                value={draft.displayMode}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    displayMode: e.target.value as "used" | "remaining",
                  })
                }
              >
                <option value="used">사용률 (42%)</option>
                <option value="remaining">잔여량 (58% 남음)</option>
              </select>
            </div>

            <div className="setting-label-row">
              <span>글자 크기</span>
              <select
                className="compact-select"
                value={draft.fontSize}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    fontSize: e.target.value as "normal" | "large",
                  })
                }
              >
                <option value="normal">보통 (기본)</option>
                <option value="large">크게 (고해상도 추천)</option>
              </select>
            </div>

            <label className="setting-row">
              <div>
                <div>도트 캐릭터 표시</div>
                <div className="setting-sub">사용량 상태에 따라 표정이 변하는 픽셀 조교 캐릭터</div>
              </div>
              <input
                type="checkbox"
                checked={draft.showMascots}
                onChange={(e) => setDraft({ ...draft, showMascots: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <div>
                <div>실시간 세션 목록 표시</div>
                <div className="setting-sub">진행 중·완료된 AI 세션명을 카드에 실시간 표시</div>
              </div>
              <input
                type="checkbox"
                checked={draft.showLiveActivity}
                onChange={(e) => setDraft({ ...draft, showLiveActivity: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <div>
                <div>PC 프로세스 점유율 표시</div>
                <div className="setting-sub">CPU · 메모리 및 상위·AI 조교 프로세스 실시간 점유율</div>
              </div>
              <input
                type="checkbox"
                checked={draft.showSystemMonitor}
                onChange={(e) =>
                  setDraft({ ...draft, showSystemMonitor: e.target.checked })
                }
              />
            </label>

            <label className="setting-row">
              <div>
                <div>작업 완료 알림</div>
                <div className="setting-sub">작업 중이던 AI 세션이 완료되면 Windows 알림 표시</div>
              </div>
              <input
                type="checkbox"
                checked={draft.notifyTaskComplete}
                onChange={(e) =>
                  setDraft({ ...draft, notifyTaskComplete: e.target.checked })
                }
              />
            </label>

            <label className="setting-row">
              <div>
                <div>새 버전 자동 업데이트</div>
                <div className="setting-sub">업데이트가 출시되면 클릭 없이 자동 설치 후 재실행</div>
              </div>
              <input
                type="checkbox"
                checked={draft.autoUpdate}
                onChange={(e) => setDraft({ ...draft, autoUpdate: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <span>미연결 AI 자동 숨김</span>
              <input
                type="checkbox"
                checked={draft.hideUnconfigured}
                onChange={(e) =>
                  setDraft({ ...draft, hideUnconfigured: e.target.checked })
                }
              />
            </label>

            <label className="setting-row">
              <span>Windows 시작 시 자동 실행</span>
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) => setDraft({ ...draft, autostart: e.target.checked })}
              />
            </label>

            <label className="setting-row">
              <span>임계치 도달 시 알림</span>
              <input
                type="checkbox"
                checked={draft.notificationsEnabled}
                onChange={(e) =>
                  setDraft({ ...draft, notificationsEnabled: e.target.checked })
                }
              />
            </label>

            <div className="setting-stack">
              <div className="setting-label-row">
                <span>창 투명도</span>
                <span className="mono-val">{Math.round(draft.opacity * 100)}%</span>
              </div>
              <input
                type="range"
                min={65}
                max={100}
                step={1}
                value={Math.round(draft.opacity * 100)}
                onChange={(e) =>
                  setDraft({ ...draft, opacity: Number(e.target.value) / 100 })
                }
              />
            </div>

            <div className="setting-label-row">
              <span>자동 새로고침 간격</span>
              <select
                className="compact-select"
                value={draft.pollIntervalSec}
                onChange={(e) =>
                  setDraft({ ...draft, pollIntervalSec: Number(e.target.value) })
                }
              >
                <option value={120}>2분</option>
                <option value={180}>3분 (권장)</option>
                <option value={300}>5분</option>
                <option value={600}>10분</option>
              </select>
            </div>

            <div className="setting-two-col">
              <label className="field-block">
                <span>주의 임계치 (%)</span>
                <input
                  type="number"
                  min={50}
                  max={95}
                  value={draft.warnThreshold}
                  onChange={(e) =>
                    setDraft({ ...draft, warnThreshold: Number(e.target.value) })
                  }
                />
              </label>
              <label className="field-block">
                <span>경고 임계치 (%)</span>
                <input
                  type="number"
                  min={60}
                  max={100}
                  value={draft.criticalThreshold}
                  onChange={(e) =>
                    setDraft({ ...draft, criticalThreshold: Number(e.target.value) })
                  }
                />
              </label>
            </div>

            <div className="setting-label-row">
              <span>단축키</span>
              <code className="kbd-chip">Ctrl+Shift+U · R · M</code>
            </div>
          </div>
        )}

        {tab === "providers" && (
          <div className="settings-group">
            {(
              [
                {
                  key: "claude",
                  name: "Claude Code",
                  sub: "5시간 · 주간 한도 (자격 증명 관리자 & .credentials.json)",
                },
                {
                  key: "codex",
                  name: "OpenAI Codex",
                  sub: "5시간 · 주간 한도 (.codex/auth.json & rollout)",
                },
                {
                  key: "antigravity",
                  name: "Antigravity",
                  sub: "Gemini 5시간·주간 · Claude·GPT · Argon (로컬 서버 / agy CLI)",
                },
                {
                  key: "gemini",
                  name: "Gemini",
                  sub: "Pro · Flash 실시간 한도 (Workspace/기업 CLI OAuth & 로컬 세션)",
                },
                {
                  key: "grok",
                  name: "Grok",
                  sub: "SuperGrok 주간 크레딧 · 충전 잔액 (Grok Build CLI & 로컬 로그)",
                },
                {
                  key: "copilot",
                  name: "GitHub Copilot",
                  sub: "월간 프리미엄 요청 · 채팅 한도 (apps.json / gh)",
                },
              ] as const
            ).map((item) => (
              <label className="setting-row" key={item.key}>
                <div className="setting-provider-label">
                  <PixelMascot providerId={item.key} mood="happy" size={20} />
                  <div>
                    <div>{item.name}</div>
                    <div className="setting-sub">{item.sub}</div>
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={draft.enabledProviders[item.key]}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      enabledProviders: {
                        ...draft.enabledProviders,
                        [item.key]: e.target.checked,
                      },
                    })
                  }
                />
              </label>
            ))}

            <div className="cli-guide-card">
              <div className="cli-guide-header">
                <Terminal size={12} />
                <span>CLI 자동 연결 · PowerShell 명령어</span>
              </div>
              {[
                {
                  id: "claude",
                  name: "Claude Code",
                  note: "설치 후 /login",
                  cmd: "irm https://claude.ai/install.ps1 | iex",
                },
                {
                  id: "codex",
                  name: "OpenAI Codex",
                  note: "설치 후 브라우저 로그인",
                  cmd: "npm i -g @openai/codex && codex login",
                },
                {
                  id: "antigravity",
                  name: "Antigravity (agy)",
                  note: "개인 Gemini 포함 · Google OAuth",
                  cmd: "irm https://antigravity.google/cli/install.ps1 | iex",
                },
                {
                  id: "gemini",
                  name: "Gemini CLI",
                  note: "Workspace · 기업 계정용",
                  cmd: "npm i -g @google/gemini-cli && gemini",
                },
                {
                  id: "grok",
                  name: "Grok Build",
                  note: "설치 후 grok login (X/SuperGrok)",
                  cmd: "irm https://x.ai/cli/install.ps1 | iex",
                },
                {
                  id: "copilot",
                  name: "GitHub Copilot",
                  note: "gh CLI 또는 VS Code",
                  cmd: "gh auth login",
                },
              ].map((item) => (
                <div className="cli-guide-item" key={item.id}>
                  <div className="cli-guide-item-head">
                    <strong>{item.name}</strong>
                    <span>{item.note}</span>
                  </div>
                  <div className="cli-cmd-row">
                    <code className="cli-cmd-code">{item.cmd}</code>
                    <div className="cli-btn-group">
                      <button
                        type="button"
                        className="cli-run-btn"
                        onClick={() => {
                          void launchCliSetup(item.id)
                            .then(() =>
                              showToast(`${item.name} 연결 터미널을 열었습니다.`),
                            )
                            .catch((e) => showToast(`실행 실패: ${String(e)}`));
                        }}
                      >
                        자동 연결
                      </button>
                      <button
                        type="button"
                        className="cli-copy-btn"
                        onClick={() => {
                          void navigator.clipboard
                            .writeText(item.cmd)
                            .then(() => showToast(`${item.name} 명령어를 복사했습니다.`));
                        }}
                      >
                        <Copy size={10} />
                        복사
                      </button>
                    </div>
                  </div>
                </div>
              ))}
            </div>

            <p className="security-note">
              모든 CLI 토큰은 읽기 전용으로만 조회하며, 백그라운드에서 강제 재발급하지 않아
              기존 로그인 세션이 풀리지 않습니다.
            </p>
          </div>
        )}

        {tab === "service" && (
          <div className="settings-group">
            <label className="setting-row">
              <span>팝업에 운영 API 카드 표시</span>
              <input
                type="checkbox"
                checked={draft.showServiceApi}
                onChange={(e) =>
                  setDraft({ ...draft, showServiceApi: e.target.checked })
                }
              />
            </label>

            <label className="field-block">
              <span>연동 방식</span>
              <select
                value={draft.serviceApiConfig.mode}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    serviceApiConfig: {
                      ...draft.serviceApiConfig,
                      mode: e.target.value as AppSettings["serviceApiConfig"]["mode"],
                    },
                  })
                }
              >
                <option value="none">사용 안 함</option>
                <option value="custom_server">
                  내 서버 리포트 연동 (/usage-report/overview)
                </option>
                <option value="provider_admin">
                  Anthropic / OpenAI Admin API 직접 연동
                </option>
              </select>
            </label>

            {draft.serviceApiConfig.mode !== "none" && (
              <div className="setting-two-col">
                <label className="field-block">
                  <span>집계 기간</span>
                  <select
                    value={draft.serviceApiConfig.customServerPeriod}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        serviceApiConfig: {
                          ...draft.serviceApiConfig,
                          customServerPeriod: e.target.value as "1d" | "7d" | "30d",
                        },
                      })
                    }
                  >
                    <option value="1d">오늘 (24h)</option>
                    <option value="7d">최근 7일</option>
                    <option value="30d">최근 30일</option>
                  </select>
                </label>

                <label className="field-block">
                  <span>환율 (원/USD)</span>
                  <input
                    type="number"
                    min={500}
                    max={5000}
                    value={draft.fxRate}
                    onChange={(e) =>
                      setDraft({ ...draft, fxRate: Number(e.target.value) })
                    }
                  />
                </label>
              </div>
            )}

            {draft.serviceApiConfig.mode === "custom_server" && (
              <>
                <label className="field-block">
                  <span>사용량 리포트 URL</span>
                  <input
                    type="url"
                    placeholder="https://your-app.example.com/api/superadmin/usage-report/overview"
                    value={draft.serviceApiConfig.customServerUrl}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        serviceApiConfig: {
                          ...draft.serviceApiConfig,
                          customServerUrl: e.target.value,
                        },
                      })
                    }
                  />
                </label>

                <label className="field-block">
                  <span>인증 헤더 이름</span>
                  <select
                    value={draft.serviceApiConfig.customAuthHeaderName}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        serviceApiConfig: {
                          ...draft.serviceApiConfig,
                          customAuthHeaderName: e.target.value,
                        },
                      })
                    }
                  >
                    <option value="Authorization">Authorization (Bearer 토큰)</option>
                    <option value="Cookie">Cookie (세션 쿠키)</option>
                    <option value="X-API-Key">X-API-Key</option>
                  </select>
                </label>

                <div className="secret-box">
                  <div className="setting-label-row">
                    <span className="secret-title">
                      <KeyRound size={11} /> 서버 인증 토큰 / 쿠키
                    </span>
                    {draft.serviceApiConfig.hasCustomAuthSecret && (
                      <button
                        type="button"
                        className="danger-mini-btn"
                        onClick={() => handleDeleteSecret("custom_server_auth")}
                      >
                        <Trash2 size={10} /> 저장됨 · 삭제
                      </button>
                    )}
                  </div>
                  <div className="secret-input-row">
                    <input
                      type="password"
                      placeholder={
                        draft.serviceApiConfig.hasCustomAuthSecret
                          ? "새 값 입력 시 덮어쓰기"
                          : "토큰 또는 쿠키 값"
                      }
                      value={customSecretInput}
                      onChange={(e) => setCustomSecretInput(e.target.value)}
                    />
                    <button
                      type="button"
                      className="mini-save-btn"
                      onClick={() =>
                        handleSaveSecret("custom_server_auth", customSecretInput, () =>
                          setCustomSecretInput(""),
                        )
                      }
                    >
                      키 저장
                    </button>
                  </div>
                </div>
              </>
            )}

            {draft.serviceApiConfig.mode === "provider_admin" && (
              <>
                <div className="secret-box">
                  <div className="setting-label-row">
                    <span className="secret-title">
                      <KeyRound size={11} /> Anthropic Admin Key
                    </span>
                    {draft.serviceApiConfig.hasAnthropicAdminKey && (
                      <button
                        type="button"
                        className="danger-mini-btn"
                        onClick={() => handleDeleteSecret("anthropic_admin_key")}
                      >
                        <Trash2 size={10} /> 저장됨 · 삭제
                      </button>
                    )}
                  </div>
                  <div className="secret-input-row">
                    <input
                      type="password"
                      placeholder="sk-ant-admin-..."
                      value={anthKeyInput}
                      onChange={(e) => setAnthKeyInput(e.target.value)}
                    />
                    <button
                      type="button"
                      className="mini-save-btn"
                      onClick={() =>
                        handleSaveSecret("anthropic_admin_key", anthKeyInput, () =>
                          setAnthKeyInput(""),
                        )
                      }
                    >
                      키 저장
                    </button>
                  </div>
                </div>

                <div className="secret-box">
                  <div className="setting-label-row">
                    <span className="secret-title">
                      <KeyRound size={11} /> OpenAI Admin Key
                    </span>
                    {draft.serviceApiConfig.hasOpenaiAdminKey && (
                      <button
                        type="button"
                        className="danger-mini-btn"
                        onClick={() => handleDeleteSecret("openai_admin_key")}
                      >
                        <Trash2 size={10} /> 저장됨 · 삭제
                      </button>
                    )}
                  </div>
                  <div className="secret-input-row">
                    <input
                      type="password"
                      placeholder="sk-admin-..."
                      value={oaiKeyInput}
                      onChange={(e) => setOaiKeyInput(e.target.value)}
                    />
                    <button
                      type="button"
                      className="mini-save-btn"
                      onClick={() =>
                        handleSaveSecret("openai_admin_key", oaiKeyInput, () =>
                          setOaiKeyInput(""),
                        )
                      }
                    >
                      키 저장
                    </button>
                  </div>
                </div>
              </>
            )}

            <p className="security-note">
              입력한 키는 settings.json에 기록되지 않고 Windows 자격 증명 관리자에
              암호화 저장됩니다.
            </p>
          </div>
        )}
      </div>

      {toast && <div className="settings-toast">{toast}</div>}
    </div>
  );
}
