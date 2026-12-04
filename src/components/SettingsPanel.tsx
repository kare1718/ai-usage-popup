import { useState } from "react";
import { ArrowLeft, Bell, Check, KeyRound, Trash2 } from "lucide-react";
import type { AppSettings } from "../types";
import { deleteSecret, saveSecret, sendTestNotification } from "../api/tauri";

interface SettingsPanelProps {
  settings: AppSettings;
  onSave: (next: AppSettings) => Promise<void>;
  onSettingsChanged: (next: AppSettings) => void;
  onClose: () => void;
}

type TabId = "general" | "providers" | "service";

export function SettingsPanel({
  settings,
  onSave,
  onSettingsChanged,
  onClose,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [tab, setTab] = useState<TabId>("general");
  const [saving, setSaving] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const [customSecretInput, setCustomSecretInput] = useState("");
  const [anthKeyInput, setAnthKeyInput] = useState("");
  const [oaiKeyInput, setOaiKeyInput] = useState("");

  function showToast(msg: string) {
    setToast(msg);
    window.setTimeout(() => setToast(null), 2400);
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
      showToast("OS 자격 증명 관리자에 안전하게 저장되었습니다.");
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
    <div className="settings-panel">
      <div className="settings-topbar">
        <button type="button" className="icon-btn" onClick={onClose} title="돌아가기">
          <ArrowLeft size={14} />
        </button>
        <span className="settings-heading">설정</span>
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

      <div className="settings-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "general"}
          className={`tab-btn ${tab === "general" ? "is-active" : ""}`}
          onClick={() => setTab("general")}
        >
          일반
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "providers"}
          className={`tab-btn ${tab === "providers" ? "is-active" : ""}`}
          onClick={() => setTab("providers")}
        >
          코딩 AI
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

            <div className="setting-stack">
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
              <span>토글 단축키</span>
              <code className="kbd-chip">Ctrl + Shift + U</code>
            </div>

            <button
              type="button"
              className="secondary-btn"
              onClick={() => {
                sendTestNotification()
                  .then(() => showToast("테스트 알림을 보냈습니다."))
                  .catch((e) => showToast(`알림 실패: ${String(e)}`));
              }}
            >
              <Bell size={12} />
              알림 테스트
            </button>
          </div>
        )}

        {tab === "providers" && (
          <div className="settings-group">
            <label className="setting-row">
              <div>
                <div>Claude Code</div>
                <div className="setting-sub">.claude/.credentials.json &amp; 로컬 로그</div>
              </div>
              <input
                type="checkbox"
                checked={draft.enabledProviders.claude}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    enabledProviders: {
                      ...draft.enabledProviders,
                      claude: e.target.checked,
                    },
                  })
                }
              />
            </label>

            <label className="setting-row">
              <div>
                <div>OpenAI Codex</div>
                <div className="setting-sub">.codex/auth.json &amp; rollout 로그</div>
              </div>
              <input
                type="checkbox"
                checked={draft.enabledProviders.codex}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    enabledProviders: {
                      ...draft.enabledProviders,
                      codex: e.target.checked,
                    },
                  })
                }
              />
            </label>

            <label className="setting-row">
              <div>
                <div>Antigravity / Gemini</div>
                <div className="setting-sub">Antigravity 로컬 서버 한도 &amp; Gemini CLI 로그</div>
              </div>
              <input
                type="checkbox"
                checked={draft.enabledProviders.gemini}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    enabledProviders: {
                      ...draft.enabledProviders,
                      gemini: e.target.checked,
                    },
                  })
                }
              />
            </label>

            <p className="security-note">
              로컬 CLI 토큰은 읽기 전용으로만 조회하며 갱신(refresh)하지 않으므로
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
