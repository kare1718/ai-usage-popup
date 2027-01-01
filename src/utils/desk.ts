import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "../api/tauri";
import type { AppSettings, ProviderUsage } from "../types";
import {
  type Slip,
  type Decision,
  type History,
  sample,
  directSession,
} from "./work.ts";

const sampleInbox = (): Slip[] =>
  [
    ["codex", "예비 고1 설명회 자료", "홍보", "예비 고1 국어 설명회.pdf"],
    ["claude", "겨울방학 시간표 교정", "윈터스쿨", "겨울방학 시간표.png"],
    ["gemini", "고전시가 어휘 풀이", "겨울방학", "어휘 풀이.pdf"],
    ["gemini", "고전시가 어휘 정리", "겨울방학", "어휘 목록.xlsx"],
    ["codex", "질문 게시판 점검", "강인한 국어", ""],
  ].map(([id, name, project, file], i) => ({
    key: "sample-" + i,
    providerId: id,
    sessionId: id + ":00000000-0000-0000-0000-00000000000" + i,
    sessionName: name,
    project,
    completedAt: new Date(Date.now() - (i + 1) * 60000).toISOString(),
    files: file ? [file] : [],
    question: i === 0,
    state: i === 3 ? "later" : i === 4 ? "approved" : "pending",
    note: "",
  }));
export function useInbox(
  settings: AppSettings,
  ready: boolean,
  error: (s: string) => void,
) {
  const native = isTauriRuntime();
  const [all, setAll] = useState<Slip[]>(() => (native ? [] : sampleInbox()));
  const [lastBulk, setLastBulk] = useState<string[]>([]);
  const enabled = ready && settings.showLiveActivity;
  const listKey = JSON.stringify(settings.enabledProviders);
  useEffect(() => {
    if (!native || !enabled) return;
    let dead = false;
    let unsubscribe: (() => void) | undefined;
    void (async () => {
      try {
        let hasUpdate = false;
        const off = await listen<Slip[]>("office:inbox", (evt) => {
          if (!dead) {
            hasUpdate = true;
            setAll(evt.payload);
          }
        });
        if (dead) {
          off();
          return;
        }
        unsubscribe = off;
        const list = await invoke<Slip[]>("get_inbox");
        if (!dead && !hasUpdate && Array.isArray(list)) setAll(list);
      } catch (e) {
        if (!dead) error("결재함 연결 실패 · " + String(e));
      }
    })();
    return () => {
      dead = true;
      unsubscribe?.();
    };
  }, [enabled, native, listKey, error]);
  const items = enabled
    ? all.filter(
        (r) =>
          settings.enabledProviders[
            r.providerId as keyof AppSettings["enabledProviders"]
          ],
      )
    : [];
  async function update(item: Slip, decision: Decision, note = item.note) {
    if (native) {
      const next = await invoke<Slip[]>("decide", {
        key: item.key,
        decision,
        note,
      });
      setAll(next);
    } else
      setAll((prev) =>
        prev.map((r) =>
          r.key === item.key ? { ...r, state: decision, note } : r,
        ),
      );
    setLastBulk((prev) => prev.filter((key) => key !== item.key));
  }
  async function bulk(keys: string[], undo = false) {
    if (!keys.length) return;
    if (native) {
      const next = await invoke<Slip[]>("decide_bulk", { keys, undo });
      setAll(next);
    } else {
      const target = new Set(keys);
      setAll((prev) =>
        prev.map((row) =>
          target.has(row.key) &&
          !row.automatic &&
          row.state === (undo ? "approved" : "pending")
            ? {
                ...row,
                state: undo ? ("pending" as const) : ("approved" as const),
              }
            : row,
        ),
      );
    }
    setLastBulk(undo ? [] : keys);
  }
  const approvedKeys = new Set(
    items
      .filter((r) => !r.automatic && r.state === "approved")
      .map((r) => r.key),
  );
  return {
    bulk,
    lastBulk: lastBulk.filter((key) => approvedKeys.has(key)),
    items: items.filter((r) => !r.automatic),
    automated: items.filter((r) => r.automatic),
    update,
  };
}
export async function openWork(sessionId: string, key?: string, file?: number) {
  if (!isTauriRuntime())
    throw Error("예시 화면입니다. 실제 앱에서 열 수 있어요.");
  if (file === undefined && !directSession(sessionId))
    throw Error("이 조교는 원래 앱에서 제목으로 찾아주세요.");
  await invoke("open_work", {
    sessionId,
    key: key ?? null,
    file: file ?? null,
  });
}
const storeKey = "office.limits.v1";
export function useHistory(list: ProviderUsage[] | undefined) {
  const native = isTauriRuntime();
  const [data, set] = useState<History>(() => {
    try {
      return native
        ? (JSON.parse(localStorage.getItem(storeKey) ?? "{}") ?? {})
        : {};
    } catch {
      return {};
    }
  });
  useEffect(() => {
    if (!list) return;
    const now = Date.now();
    set((prev) => {
      if (!native) {
        const fake = (mins: number, delta: number) =>
          list.map((p) => ({
            ...p,
            fetchedAt: new Date(now - mins * 60000).toISOString(),
            windows: p.windows.map((w) => ({
              ...w,
              usedPercent: Math.max(0, w.usedPercent - delta),
            })),
          }));
        prev = sample(sample({}, fake(20, 8), now), fake(10, 4), now);
      }
      return sample(prev, list, now);
    });
  }, [list, native]);
  useEffect(() => {
    if (native)
      try {
        localStorage.setItem(storeKey, JSON.stringify(data));
      } catch {
        /* In-memory estimates remain available. */
      }
  }, [data, native]);
  return data;
}
