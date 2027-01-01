import { useState, useRef } from "react";
import {
  Check,
  Clock3,
  FileText,
  ExternalLink,
  Undo2,
  PenLine,
  Copy,
  ChevronRight,
  Hourglass,
  FolderOpen,
  MessageCircle,
  Inbox,
} from "lucide-react";
import { Avatar } from "./Brand";
import type { AppSettings, ProviderUsage } from "../types";
import {
  type Slip,
  type Decision,
  type History,
  ordered,
  shortTime,
  todaySummary,
  directSession,
  estimateText,
  available,
  projection,
} from "../utils/work";
import {
  formatTokens,
  formatResetCountdown,
  pctLabel,
  currentLimit,
} from "../utils/format";
import { nickname } from "../utils/office";
import { openWork } from "../utils/desk";
import { isTauriRuntime } from "../api/tauri";
type Props = { items: Slip[]; settings: AppSettings; now: number };
type Move = (r: Slip, state: Decision, note?: string) => Promise<void>;
export function TrayIcon({ filled = true }: { filled?: boolean }) {
  return (
    <svg
      aria-hidden="true"
      width="32"
      height="32"
      viewBox="0 0 24 24"
      shapeRendering="crispEdges"
    >
      <path fill="#473452" d="M4 8h16v3h1v2h1v8H2v-8h1v-2h1z" />
      <path fill="#d8904e" d="M5 9h14v3h1v2H4v-2h1z" />
      {filled && (
        <g className="inbox-paper">
          <path fill="#4e3858" d="M6 2h10v1h1v1h1v12H6z" />
          <path fill="#fff8da" d="M7 3h8v3h2v9H7z" />
          <path fill="#9b79bb" d="M9 6h5v1H9zm0 3h6v1H9zm0 3h4v1H9z" />
        </g>
      )}
      <path fill="#ffd582" d="M3 14h5v2h8v-2h5v6H3z" />
      <path fill="#f1a054" d="M3 18h18v2H3z" />
      <path fill="#fff2ac" d="M4 15h3v1H4z" />
      <path fill="#754359" d="M10 17h4v2h-4z" />
      {filled && <path fill="#dd5760" d="M17 3h4v1h1v4h-1v1h-4V8h-1V4h1z" />}
    </svg>
  );
}
export function SessionAction({
  sessionId,
  title,
  report,
}: {
  sessionId: string;
  title: string;
  report: (s: string) => void;
}) {
  const direct = directSession(sessionId);
  return (
    <button
      className="jump-work"
      onClick={async () => {
        try {
          if (direct) await openWork(sessionId);
          else {
            await navigator.clipboard.writeText(title);
            report("작업 제목을 복사했습니다.");
          }
        } catch (e) {
          report(String(e));
        }
      }}
    >
      {direct ? <ExternalLink size={13} /> : <Copy size={13} />}
      {direct ? "세션 열기" : "제목 복사"}
    </button>
  );
}
const filters: [Decision, string][] = [
  ["pending", "미확인"],
  ["later", "나중에"],
  ["revision", "수정 메모"],
  ["approved", "확인 완료"],
];
function readDrafts(): Record<string, string> {
  try {
    return JSON.parse(sessionStorage.getItem("work-drafts-v1") ?? "{}") ?? {};
  } catch {
    return {};
  }
}
export function ReviewDesk({
  items,
  settings,
  now,
  update,
  automated,
  bulk,
  lastBulk,
}: {
  update: Move;
  automated: Slip[];
  bulk: (keys: string[], undo?: boolean) => Promise<void>;
  lastBulk: string[];
} & Props) {
  const [selection, selectBulk] = useState<Slip[] | null>(null);
  const [withQuestions, includeQuestions] = useState(true);
  const frozenQuestions = selection?.filter((r) => r.question).length ?? 0;
  const picked =
    selection?.filter((r) => withQuestions || !r.question).map((r) => r.key) ??
    [];
  const [filter, setFilter] = useState<Decision>("pending");
  const [editing, edit] = useState("");
  const [draft, change] = useState("");
  const drafts = useRef<Record<string, string>>(readDrafts());
  function draftFor(r: Slip) {
    return drafts.current[r.key] ?? r.note;
  }
  function stash(key: string, text?: string) {
    if (text === undefined) delete drafts.current[key];
    else drafts.current[key] = text;
    try {
      sessionStorage.setItem("work-drafts-v1", JSON.stringify(drafts.current));
    } catch {
      /* retaining current view */
    }
  }
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [undo, setUndo] = useState<Slip | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const rows = ordered(items, filter);
  const questions = rows.filter((r) => r.question).length;
  const top = () => {
    if (box.current?.parentElement) box.current.parentElement.scrollTop = 0;
  };
  function say(s: string) {
    setMessage(s);
    top();
  }
  async function move(row: Slip, state: Decision, note?: string) {
    if (busy) return false;
    setBusy(true);
    try {
      await update(row, state, note);
      if (state === "revision") stash(row.key);
      setUndo(row);
      edit("");
      say(
        state === "approved"
          ? "확인 완료로 옮겼어요."
          : state === "later"
            ? "나중에 볼 수 있게 옮겼어요."
            : state === "revision"
              ? "수정 메모를 저장했어요."
              : "미확인으로 되돌렸어요.",
      );
      return true;
    } catch (e) {
      say(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  async function applyBulk(restore = false) {
    if (busy || !leaveEditor()) return;
    const keys = restore ? lastBulk : picked;
    if (!keys.length) return;
    setBusy(true);
    try {
      await bulk(keys, restore);
      setUndo(null);
      selectBulk(null);
      setMessage(restore ? keys.length + "건을 미확인으로 되돌렸어요." : "");
      top();
    } catch (e) {
      selectBulk(null);
      say(String(e));
    } finally {
      setBusy(false);
    }
  }
  function leaveEditor() {
    const original = items.find((i) => i.key === editing);
    if (original && draft !== original.note) {
      say("작성 중인 수정 메모를 저장하거나 취소해 주세요.");
      return false;
    }
    edit("");
    return true;
  }
  return (
    <div className="inbox-view" ref={box}>
      <header className="inbox-title">
        <TrayIcon filled={rows.length > 0} />
        <div>
          <b>결재함</b>
          <small>
            {filter === "pending"
              ? questions
                ? "답변이 필요해 보이는 작업 " +
                  questions +
                  "건을 먼저 보여드려요."
                : "완료한 작업이 확인할 때까지 남아요."
              : "작업별로 처리 상태를 바꿀 수 있어요."}
          </small>
        </div>
        {filter === "pending" && !selection && (
          <button
            className="approve-all"
            disabled={busy || !rows.length}
            onClick={() => {
              if (!leaveEditor()) return;
              selectBulk(rows);
              includeQuestions(true);
              setMessage("");
              setUndo(null);
              top();
            }}
          >
            <Check size={14} />
            전체 결재
          </button>
        )}
      </header>
      <div className="review-filters">
        {filters.map(([key, label]) => (
          <button
            key={key}
            disabled={busy}
            aria-pressed={filter === key}
            onClick={() => {
              if (!leaveEditor()) return;
              selectBulk(null);
              setFilter(key);
              setMessage("");
              setUndo(null);
              top();
            }}
          >
            {label} <b>{items.filter((r) => r.state === key).length}</b>
          </button>
        ))}
      </div>
      {selection && (
        <section className="bulk-check" aria-label="전체 결재 확인">
          <strong>미확인 {selection.length}건을 확인 완료로 옮길까요?</strong>
          {frozenQuestions > 0 && (
            <label>
              <input
                type="checkbox"
                checked={withQuestions}
                disabled={busy}
                onChange={(e) => includeQuestions(e.target.checked)}
              />
              답변 확인 {frozenQuestions}건도 포함
            </label>
          )}
          <small>지금부터 들어오는 작업은 미확인으로 남습니다.</small>
          <div>
            <button disabled={busy} onClick={() => selectBulk(null)}>
              취소
            </button>
            <button
              className="approve-all"
              disabled={busy || !picked.length}
              onClick={() => void applyBulk()}
            >
              {busy ? "처리 중" : picked.length + "건 결재"}
            </button>
          </div>
        </section>
      )}
      {!selection &&
        lastBulk.length > 0 &&
        (filter === "pending" || filter === "approved") && (
          <div className="decision-feedback bulk-result" role="status">
            <span>{lastBulk.length}건을 전체 결재했어요.</span>
            <button disabled={busy} onClick={() => void applyBulk(true)}>
              <Undo2 size={12} />
              전체 결재 취소
            </button>
          </div>
        )}
      {message && (
        <div role="status" className="decision-feedback">
          <span>{message}</span>
          {undo && (
            <button
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await update(undo, undo.state, undo.note);
                  setUndo(null);
                  say("직전 처리를 되돌렸어요.");
                } catch (e) {
                  say(String(e));
                } finally {
                  setBusy(false);
                }
              }}
            >
              <Undo2 size={12} />
              취소
            </button>
          )}
        </div>
      )}
      {!rows.length && (
        <div className="empty">
          <Inbox size={27} />
          <h2>
            {filter === "pending"
              ? "확인할 일이 없어요"
              : "이곳에 보관한 작업이 없어요"}
          </h2>
          <p>
            {filter === "pending"
              ? "조교가 답변을 마치면 여기에 모입니다."
              : "다른 탭에서 작업을 옮길 수 있어요."}
          </p>
        </div>
      )}
      {!selection &&
        rows.map((row) => {
          const inEdit = editing === row.key;
          return (
            <article
              className={
                "slip" +
                (row.question && filter === "pending" ? " attention" : "")
              }
              key={row.key}
            >
              <header>
                <Avatar
                  id={row.providerId}
                  dots={settings.showMascots}
                  size={24}
                />
                <b>{nickname(row.providerId, settings)}</b>
                {row.question && (
                  <span
                    className="question"
                    title="답변 끝 문구를 바탕으로 추정했습니다."
                  >
                    <MessageCircle size={11} />
                    답변 확인
                  </span>
                )}
                <time>{shortTime(row.completedAt, now)}</time>
              </header>
              <h3>{row.sessionName}</h3>
              <div className="slip-context">
                <span>{row.project || "작업 기록"}</span>
                <SessionAction
                  sessionId={row.sessionId}
                  title={row.sessionName}
                  report={say}
                />
              </div>
              {row.files.map((path, index) => (
                <button
                  className="result-link"
                  key={path}
                  title={path}
                  onClick={() =>
                    void openWork(row.sessionId, row.key, index).catch((e) =>
                      say(String(e)),
                    )
                  }
                >
                  <FileText size={14} />
                  <span>{path.split(/[\\/]/).at(-1)}</span>
                  <FolderOpen size={14} />
                </button>
              ))}
              {row.note && !inEdit && <p className="saved-note">{row.note}</p>}
              {inEdit ? (
                <div className="write-note">
                  <label>
                    수정 요청 내용
                    <textarea
                      autoFocus
                      placeholder="수정할 곳과 원하는 내용을 적어 주세요."
                      value={draft}
                      onChange={(e) => {
                        change(e.target.value);
                        stash(row.key, e.target.value);
                      }}
                      maxLength={1200}
                    />
                  </label>
                  <small>
                    메모는 이 PC에 저장됩니다. 복사한 문구는 원래 세션에서 직접
                    보내 주세요.
                  </small>
                  <div>
                    <button
                      onClick={() => {
                        stash(row.key);
                        edit("");
                      }}
                    >
                      취소
                    </button>
                    <button
                      disabled={!draft.trim() || busy}
                      onClick={() => void move(row, "revision", draft.trim())}
                    >
                      메모 저장
                    </button>
                    <button
                      className="primary"
                      disabled={!draft.trim() || busy}
                      onClick={async () => {
                        const note = draft.trim();
                        try {
                          if (isTauriRuntime())
                            await navigator.clipboard.writeText(note);
                          if (!(await move(row, "revision", note))) return;
                          if (!isTauriRuntime()) {
                            say(
                              "예시 메모를 저장했어요. 실제 복사와 전송은 하지 않습니다.",
                            );
                            return;
                          }
                          say(
                            "수정 문구를 복사했어요. 세션에 붙여 넣어 주세요.",
                          );
                          if (directSession(row.sessionId))
                            await openWork(row.sessionId);
                        } catch (e) {
                          say(String(e));
                        }
                      }}
                    >
                      <Copy size={12} />
                      {directSession(row.sessionId)
                        ? "복사 후 세션 열기"
                        : "복사 후 저장"}
                    </button>
                  </div>
                </div>
              ) : (
                <div className="slip-actions">
                  {filter !== "approved" && (
                    <button
                      disabled={busy}
                      className="approve"
                      onClick={() => void move(row, "approved")}
                    >
                      <Check size={14} />
                      확인 완료
                    </button>
                  )}
                  <button
                    disabled={busy}
                    onClick={() => {
                      if (!leaveEditor()) return;
                      change(draftFor(row));
                      edit(row.key);
                      setUndo(null);
                      setMessage("");
                    }}
                  >
                    <PenLine size={12} />
                    {drafts.current[row.key]
                      ? "이어서 쓰기"
                      : row.note
                        ? "메모 편집"
                        : "수정 요청"}
                  </button>
                  {filter === "pending" ? (
                    <button
                      disabled={busy}
                      onClick={() => void move(row, "later")}
                    >
                      <Clock3 size={13} />
                      나중에
                    </button>
                  ) : (
                    <button
                      disabled={busy}
                      onClick={() => void move(row, "pending")}
                    >
                      <Undo2 size={13} />
                      미확인으로
                    </button>
                  )}
                </div>
              )}
            </article>
          );
        })}
      {automated.length > 0 && (
        <details className="legacy-runs">
          <summary>기존 자동 실행 기록 {automated.length}건</summary>
          <p>사람이 대화한 세션과 구분해 미확인 건수에서 제외했어요.</p>
          {automated.map((row) => (
            <div key={row.key}>
              <span>{row.sessionName}</span>
              <time>{shortTime(row.completedAt, now)}</time>
              {row.files.map((file, index) => (
                <button
                  className="result-link"
                  key={file}
                  title={file}
                  onClick={() =>
                    void openWork(row.sessionId, row.key, index).catch((e) =>
                      say(String(e)),
                    )
                  }
                >
                  <FileText size={14} />
                  <span>{file.split(/[\\/]/).at(-1)}</span>
                </button>
              ))}
              {row.note && <p className="saved-note">{row.note}</p>}
            </div>
          ))}
        </details>
      )}
      <p className="note">
        최근 기록에서 감지한 완료 답변을 모읍니다. 확인 완료 항목은 30일이
        지나면 새 작업을 받을 때 정리합니다. 결과물은 최종 답변에 적힌 지원
        파일만 열 수 있습니다.
      </p>
    </div>
  );
}
export function Daily({
  items,
  settings,
  now,
  list,
}: Props & { list: ProviderUsage[] }) {
  const rows = todaySummary(items, list, now);
  const done = rows.reduce((n, r) => n + r.done, 0),
    approved = rows.reduce((n, r) => n + r.approved, 0),
    tokens = rows.reduce((n, r) => n + (r.tokens ?? 0), 0);
  return (
    <section className="daily">
      <div className="day-totals">
        <div>
          완료 답변<b>{done}건</b>
        </div>
        <div>
          확인 완료<b>{approved}건</b>
        </div>
        <div>
          기록된 토큰<b>{tokens ? formatTokens(tokens) : "—"}</b>
        </div>
      </div>
      <div className="day-table">
        <div className="day-row">
          <span>오늘의 조교</span>
          <span>완료</span>
          <span>확인</span>
          <span>토큰</span>
        </div>
        {rows.map(({ p, done, approved, tokens }) => (
          <div className="day-row" key={p.id}>
            <span>
              <Avatar id={p.id} dots={settings.showMascots} size={23} />
              <b>{nickname(p.id, settings)}</b>
            </span>
            <span>{done}</span>
            <span>{approved}</span>
            <span>{tokens ? formatTokens(tokens) : "—"}</span>
          </div>
        ))}
      </div>
      <p className="note">
        오늘 자정부터 결재함에 들어온 답변 기준입니다. 토큰은 각 서비스의 로컬
        기록을 합산합니다. 기록이 없는 값은 —로 표시합니다.
      </p>
    </section>
  );
}
export function Advisor({
  list,
  settings,
  now,
  history,
  open,
}: {
  list: ProviderUsage[];
  settings: AppSettings;
  now: number;
  history: History;
  open: (id: string) => void;
}) {
  const free = available(list, now);
  const [expanded, set] = useState(false);
  const best = free[0];
  const windows = list.flatMap((p) =>
    p.status === "ok"
      ? p.windows
          .filter((w) => currentLimit(w, now))
          .map((w) => ({ p, w, x: projection(history, p, w, now) }))
      : [],
  );
  const next = windows
    .filter((r) => r.x && !r.x.afterReset && r.x.eta - now <= 86400000)
    .sort((a, b) => a.x!.eta - b.x!.eta)[0];
  return (
    <section className="advisor">
      <button
        aria-expanded={expanded}
        className="advisor-head"
        onClick={() => set(!expanded)}
      >
        <Hourglass size={16} />
        <div>
          <b>
            {best
              ? nickname(best.p.id, settings) +
                " · 잔여 한도 " +
                pctLabel(100 - best.left, "remaining")
              : "사용량 예측"}
          </b>
          <small>
            {next
              ? nickname(next.p.id, settings) +
                " " +
                next.w.label +
                " · " +
                estimateText(history, next.p, next.w, now)
              : "소진 예상과 초기화 시간 보기"}
          </small>
        </div>
        <ChevronRight size={14} />
      </button>
      {expanded && (
        <div className="advisor-content">
          {!windows.length && (
            <p className="note">
              현재 확인된 한도가 없습니다. 연결 상태를 확인해 주세요.
            </p>
          )}
          {best && (
            <div className="free-list">
              <span>여유 있는 조교</span>
              {free.slice(0, 3).map(({ p }) => (
                <button key={p.id} onClick={() => open(p.id)}>
                  {nickname(p.id, settings)}
                </button>
              ))}
            </div>
          )}
          {windows.map(({ p, w, x }, i) => (
            <button
              className="forecast"
              onClick={() => open(p.id)}
              key={p.id + i}
            >
              <div>
                <b>
                  {nickname(p.id, settings)} · {w.label}
                </b>
                <small>
                  {w.resetsAt
                    ? formatResetCountdown(w.resetsAt, now) + " 초기화"
                    : "초기화 시각 미제공"}
                </small>
              </div>
              <div>
                <b>{estimateText(history, p, w, now)}</b>
                <small>
                  {pctLabel(w.usedPercent, "remaining")} 남음
                  {x ? " · " + x.span + "분 기준" : ""}
                </small>
              </div>
            </button>
          ))}
          <p className="note">
            한도별 최근 사용 속도로 추정합니다. 5분 이상, 3회 이상 관측하고
            사용률이 1%p 이상 늘면 예측합니다. 여유가 있는 조교는 확인된 모든
            한도가 20% 이상 남은 순으로 표시합니다.
          </p>
        </div>
      )}
    </section>
  );
}
