import { Victory } from "./Reactions";
import { useEffect, useState, useRef } from "react";
import {
  ChevronRight,
  PinOff,
  TimerReset,
  ArrowLeftRight,
  Check,
  Radio,
} from "lucide-react";
import { Room, StationArt } from "./RoomArt";
import type { AppSettings, ProviderActivity, ProviderUsage } from "../types";
import {
  nickname,
  primaryLimit,
  running,
  stateFor,
  stationLabel,
  typingPace,
  type TypingPace,
} from "../utils/office";
import { formatRelativeTime, formatResetCountdown } from "../utils/format";
import {
  focusQuota,
  modeName,
  pctLabel,
  resetTime,
  sessions,
  tone,
  statusLabel,
} from "../utils/quota";

// Recompute on the existing live snapshot, then once when its boost expires.
// No additional data polling or per-frame React updates.
function useTypingPaces(live: Record<string, ProviderActivity>) {
  const [paces, setPaces] = useState<Record<string, TypingPace>>({});
  useEffect(() => {
    let timer: number | undefined;
    function sync() {
      const now = Date.now();
      const current: Record<string, TypingPace> = {};
      let next = Infinity;
      for (const [id, record] of Object.entries(live)) {
        const { pace, until } = typingPace(record, now);
        current[id] = pace;
        if (until > now) next = Math.min(next, until);
      }
      setPaces(current);
      if (Number.isFinite(next))
        timer = window.setTimeout(sync, next - now + 1);
    }
    sync();
    return () => window.clearTimeout(timer);
  }, [live]);
  return paces;
}

type Props = {
  pending: boolean;
  pendingById: Record<string, number>;
  questionCount: number;
  onInbox: () => void;
  cheers: Record<string, number>;
  list: ProviderUsage[];
  live: Record<string, ProviderActivity>;
  tasks: ReturnType<typeof sessions>;
  chosen: ReturnType<typeof focusQuota>;
  pinned: boolean;
  settings: AppSettings;
  now: number;
  onPin: (key: string | null) => void;
  onTasks: (id?: string) => void;
  onMode: () => void;
  onConnect: () => void;
};
export function Office({
  pending,
  pendingById,
  questionCount,
  onInbox,
  cheers,
  list,
  live,
  tasks,
  chosen,
  pinned,
  settings: s,
  now,
  onPin,
  onTasks,
  onMode,
  onConnect,
}: Props) {
  const paces = useTypingPaces(live);
  const sleeping = list
    .filter((p) => stateFor(p, live[p.id], s.showLiveActivity, now) === "sleep")
    .map((p) => p.id);
  const awake = list
    .filter(
      (p) =>
        p.status === "ok" &&
        p.windows.some((w) => w.usedPercent < 100) &&
        !sleeping.includes(p.id) &&
        !running(live[p.id]),
    )
    .map((p) => p.id);
  const [waking, setWaking] = useState<string[]>([]);
  const lastSleep = useRef<string[]>([]);
  useEffect(() => {
    const fresh = lastSleep.current.filter(
      (id) => !sleeping.includes(id) && awake.includes(id),
    );
    lastSleep.current = [
      ...new Set([
        ...sleeping,
        ...lastSleep.current.filter((id) => !awake.includes(id)),
      ]),
    ];
    setWaking(fresh);
    if (fresh.length) {
      const t = window.setTimeout(() => setWaking([]), 2000);
      return () => window.clearTimeout(t);
    }
  }, [sleeping.join(","), awake.join(",")]);
  const [inspect, setInspect] = useState<string | null>(null);
  const active = tasks.filter((t) => t.state === "working");
  const waiting = tasks.filter((t) => t.state === "waiting");
  const finished = tasks.find((t) => t.state === "done");
  const unread = Object.values(pendingById).reduce((sum, n) => sum + n, 0);
  const count = list.filter((p) => running(live[p.id])).length;
  const examined = list.find((p) => p.id === inspect && !primaryLimit(p));
  const selected = examined ?? chosen?.p;
  // Only pin on explicit clicks. Automatic focus still follows the most used window.
  function select(p: ProviderUsage) {
    const quota = primaryLimit(p);
    if (quota) {
      setInspect(null);
      onPin(pinned && chosen?.p.id === p.id ? null : quota.key);
    } else setInspect(examined?.id === p.id ? null : p.id);
  }
  const rows = list.length > 3 ? 2 : 1;
  const cols = list.length > 3 ? 3 : Math.max(1, list.length);
  const showFinish =
    !!finished &&
    (!active.length || now - Date.parse(finished.updatedAt) < 90_000);
  const shown = active.slice(
    0,
    Math.max(1, 3 - Number(showFinish) - Number(waiting.length > 0)),
  );
  const left = active.length - shown.length;
  const displayName = (p: ProviderUsage) => nickname(p.id, s);
  return (
    <div className="office">
      {s.showMascots && list.length > 0 && (
        <div
          className="office-scene"
          style={{ aspectRatio: "180 / " + (32 + 46 * rows) }}
          role="group"
          aria-label="조교들의 사무실"
        >
          <Room now={now} rows={rows} />
          <div
            className="seats"
            style={{
              gridTemplateColumns: "repeat(" + cols + ",minmax(0,1fr))",
              gridTemplateRows: "repeat(" + rows + ",minmax(0,1fr))",
              top: (100 * 32) / (32 + 46 * rows) + "%",
            }}
          >
            {list.map((p) => {
              const state = stateFor(p, live[p.id], s.showLiveActivity, now);
              const cheer = s.showLiveActivity ? cheers[p.id] : undefined;
              const q = primaryLimit(p);
              const documents = pendingById[p.id] ?? 0;
              const jobs =
                live[p.id]?.sessions.filter((t) => t.state === "working")
                  .length ?? 0;
              const responding = live[p.id]?.sessions.some(
                (job) => job.state === "waiting",
              );
              const review =
                (documents > 0 || !!responding) &&
                !["work", "sleep", "error", "off"].includes(state);
              const label = cheer
                ? "완료"
                : responding
                  ? "답변 대기"
                  : review
                    ? "결재 대기"
                    : stationLabel[state];
              const name = displayName(p);
              const detail =
                name +
                " · " +
                p.name +
                " · " +
                (cheer ? "다 했어요!" : label) +
                (q
                  ? " · " +
                    q.w.label +
                    " " +
                    pctLabel(q.w.usedPercent, "remaining") +
                    " 남음"
                  : " · " + statusLabel[p.status]);
              const picked = selected?.id === p.id && (pinned || !!examined);
              return (
                <button
                  key={p.id}
                  className={
                    "seat " + p.id + " is-" + (cheer ? "cheer" : state)
                  }
                  data-friend={p.id}
                  data-pace={
                    !cheer && state === "work"
                      ? (paces[p.id] ?? "steady")
                      : undefined
                  }
                  aria-pressed={picked}
                  title={
                    responding
                      ? "답변 대기 · 작업 보기"
                      : review
                        ? "미확인 " + documents + "건 · 결재함 열기"
                        : detail +
                          " · " +
                          (pending
                            ? "한도 집계 중"
                            : picked
                              ? "선택 해제"
                              : q
                                ? "한도 고정"
                                : "상태 확인")
                  }
                  aria-label={detail}
                  disabled={pending && !review}
                  data-stretch={waking.includes(p.id) || undefined}
                  onClick={() =>
                    responding
                      ? onTasks(
                          live[p.id]?.sessions.find(
                            (t) => t.state === "waiting",
                          )?.id,
                        )
                      : review
                        ? onInbox()
                        : select(p)
                  }
                >
                  {cheer ? (
                    <Victory key={cheer} id={p.id} />
                  ) : (
                    <StationArt
                      jobs={jobs}
                      review={review}
                      id={p.id}
                      state={state}
                      mood={
                        q &&
                        tone(q.w.usedPercent, s) !== "ok" &&
                        state !== "sleep"
                          ? tone(q.w.usedPercent, s) === "critical"
                            ? "critical"
                            : "warn"
                          : "happy"
                      }
                    />
                  )}
                  {cheer && (
                    <span
                      className="hooray"
                      key={"speech" + cheer}
                      role="status"
                      title={name + " · 다 했어요!"}
                    >
                      다 했어요!
                    </span>
                  )}
                  <span className="plate">
                    <b>{name}</b>
                    <span>{label}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
      {s.showLiveActivity && (
        <section
          className={"board" + (active.length ? " has-work" : "")}
          aria-label="작업 현황"
        >
          <button
            className="board-head"
            onClick={() => onTasks()}
            title="작업 목록 열기"
          >
            <Radio size={14} />
            <strong>작업 현황</strong>
            <span className={count ? "in-progress" : ""}>
              {count
                ? count +
                  "명 · " +
                  active.length +
                  "건 진행 중" +
                  (left ? " · " + left + "건 더 보기" : "")
                : waiting.length
                  ? "답변 대기 중"
                  : "진행 중인 작업 없음"}
            </span>
            <ChevronRight size={14} />
          </button>
          {unread > 0 && (
            <button className="mail-strip" onClick={onInbox}>
              <svg
                width="15"
                height="12"
                viewBox="0 0 15 12"
                aria-hidden="true"
              >
                <path fill="#7d5036" d="M0 0H15V12H0Z" />
                <path fill="#ffd180" d="M1 1H14V11H1Z" />
                <path fill="#fff4c3" stroke="#965036" d="M1 1L7.5 7L14 1Z" />
              </svg>
              <b>미확인 {unread}건</b>
              <span>
                {questionCount
                  ? "답변 확인 " + questionCount + "건"
                  : "결재함 열기"}
              </span>
              <ChevronRight size={12} />
            </button>
          )}
          <div className="work-lines" aria-live="polite">
            {waiting.length > 0 && (
              <button
                className="line reply-wait"
                onClick={() => onTasks(waiting[0].id)}
              >
                <b>답변 대기 {waiting.length}건</b>
                <span>
                  {displayName(waiting[0].provider)} · {waiting[0].sessionName}
                </span>
              </button>
            )}
            {shown.map((t) => (
              <button
                key={t.id}
                className="line"
                onClick={() => onTasks(t.id)}
                title={t.sessionName}
              >
                <i aria-hidden="true" className="typing-mark">
                  <i />
                  <i />
                  <i />
                </i>
                <b>{displayName(t.provider)}</b>
                <span>{t.sessionName}</span>
              </button>
            ))}
            {showFinish && finished ? (
              <button
                className="line finished"
                onClick={() => onTasks(finished.id)}
                title={finished.sessionName}
              >
                <Check size={13} />
                <b>{displayName(finished.provider)}</b>
                <span>{finished.sessionName}</span>
                <small>
                  {formatRelativeTime(finished.updatedAt, now)} 완료
                </small>
              </button>
            ) : !active.length && !waiting.length && !unread ? (
              <p className="quiet">
                작업을 시작하면 담당 조교와 제목이 보여요.
              </p>
            ) : null}
          </div>
        </section>
      )}
      {pending ? null : examined ? (
        <div className="spotlight">
          <div>
            <b>
              {displayName(examined)} · {examined.name}
            </b>
            <small>
              {examined.windows.length
                ? "한도 초기화 확인 중"
                : statusLabel[examined.status] + " · 한도 정보 없음"}
            </small>
          </div>
          <button className="secondary" onClick={onConnect}>
            AI 연결
          </button>
          <button
            className="tool"
            title="선택 해제"
            onClick={() => setInspect(null)}
          >
            <PinOff size={14} />
          </button>
        </div>
      ) : chosen ? (
        <div className={"spotlight " + tone(chosen.w.usedPercent, s)}>
          <div>
            <b>
              {pinned && <span className="pin-tag">고정</span>}
              {displayName(chosen.p)} · {chosen.w.label}
            </b>
            <small title={resetTime(chosen.w.resetsAt)}>
              <TimerReset size={12} />
              {!resetTime(chosen.w.resetsAt)
                ? "초기화 시각 미제공"
                : Date.parse(chosen.w.resetsAt!) <= now
                  ? "초기화 확인 중"
                  : formatResetCountdown(chosen.w.resetsAt, now) + " 초기화"}
            </small>
          </div>
          <button
            className="meter"
            aria-label={
              modeName(s.displayMode) +
              " " +
              pctLabel(chosen.w.usedPercent, s.displayMode) +
              " · 표시 방식 바꾸기"
            }
            title={modeName(s.displayMode) + " 기준 · 표시 방식 바꾸기"}
            onClick={onMode}
          >
            <strong>{pctLabel(chosen.w.usedPercent, s.displayMode)}</strong>
            <span>{s.displayMode === "remaining" ? "남음" : "사용"}</span>
            <ArrowLeftRight size={12} />
          </button>
          {pinned && (
            <button
              className="tool unpinner"
              title="고정 해제"
              onClick={() => onPin(null)}
            >
              <PinOff size={14} />
            </button>
          )}
        </div>
      ) : (
        <div className="spotlight">
          <b>
            {list.length
              ? "한도 정보를 기다리는 중이에요"
              : "표시할 조교를 선택해 주세요"}
          </b>
          <button className="secondary" onClick={onConnect}>
            AI 연결 관리
          </button>
        </div>
      )}
    </div>
  );
}
