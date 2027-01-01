import test from "node:test";
import assert from "node:assert/strict";
import { createPreviewDashboard, DEFAULT_SETTINGS } from "../src/types.ts";
import {
  focusQuota,
  quotas,
  pctLabel,
  resetTime,
  tone,
  sessions,
} from "../src/utils/quota.ts";
import {
  buildClipboardSummary,
  formatRelativeTime,
  formatResetCountdown,
} from "../src/utils/format.ts";

test("one actual limit, never the average across assistants", () => {
  const { providers } = createPreviewDashboard();
  const all = quotas(providers);
  assert.equal(focusQuota(all, null).p.id, "grok");
  assert.equal(focusQuota(all, all[0].key).w.label, "5시간");
  providers[0].status = "expired";
  assert.equal(focusQuota(all, all[0].key).p.id, "grok");
  assert.equal(focusQuota([], null), undefined);
});
test("local usage without a known limit does not turn into 100% remaining", () => {
  assert.equal(
    quotas([
      { id: "test", status: "local_only", windows: [{ usedPercent: NaN }] },
    ]).length,
    0,
  );
});
test("rounding never displays zero or full while capacity remains", () => {
  for (const [n, label] of [
    [101, "0%"],
    [99.9, "<1%"],
    [0.02, ">99%"],
    [-1, "100%"],
    [42, "58%"],
  ]) {
    assert.equal(pctLabel(n, "remaining"), label);
  }
  assert.equal(pctLabel(42, "used"), "42%");
});
test("thresholds use spent, even when the view shows remaining", () => {
  assert.equal(tone(75, DEFAULT_SETTINGS), "warn");
  assert.equal(tone(90, DEFAULT_SETTINGS), "critical");
  assert.equal(tone(74, DEFAULT_SETTINGS), "ok");
});
test("missing timestamps, countdown and relative times", () => {
  assert.equal(resetTime("bad date"), "");
  const now = Date.parse("2026-12-12T12:00:00Z");
  assert.equal(formatRelativeTime("2026-12-12T11:59:13Z", now), "방금");
  assert.equal(
    formatResetCountdown("2026-12-12T14:10:00Z", now),
    "2시간 10분 후",
  );
});
test("working sessions come first and a hidden assistant stays hidden", () => {
  const { providers } = createPreviewDashboard();
  const tasks = sessions(providers.slice(0, 1), {
    claude: {
      sessions: [
        { id: "done", state: "done" },
        { id: "running", state: "working" },
      ],
    },
    codex: { sessions: [{ id: "secret", state: "working" }] },
  });
  assert.deepEqual(
    tasks.map((t) => t.id),
    ["running", "done"],
  );
});
test("copy respects the selected display mode and API visibility", () => {
  const data = createPreviewDashboard();
  assert.match(
    buildClipboardSummary(data, "remaining", false),
    /주간 크레딧 22%/,
  );
  assert.doesNotMatch(buildClipboardSummary(data, "used", false), /API 비용/);
  assert.match(buildClipboardSummary(data, "used", true), /API 비용/);
});

import {
  nickname,
  stateFor,
  running,
  primaryLimit,
} from "../src/utils/office.ts";
const sample = (id) =>
  createPreviewDashboard().providers.find((p) => p.id === id);
const t0 = Date.now();
const liveNow = {
  state: "working",
  sessions: [{ state: "working", id: "one" }],
};
const justDone = { state: "done", sessions: [{ state: "done", id: "one" }] };
test("the office honors nicknames and falls back if cleared", () => {
  assert.equal(nickname("claude"), "클짱이");
  assert.equal(nickname("codex"), "코덱이");
  assert.equal(nickname("codex", { nicknames: { codex: "  콩이 " } }), "콩이");
  assert.equal(nickname("codex", { nicknames: { codex: "  " } }), "코덱이");
});
test("an active job takes precedence over cached usage and sleeping starts after completion", () => {
  const p = sample("codex");
  p.windows[0].usedPercent = 100;
  assert.equal(stateFor(p, liveNow, true, t0), "work");
  assert.equal(stateFor(p, justDone, true, t0), "sleep");
  p.windows[0].resetsAt = new Date(t0 - 1000).toISOString();
  assert.equal(stateFor(p, justDone, true, t0), "play");
  p.windows[0].usedPercent = 99.8;
  assert.equal(stateFor(p, undefined, true, t0), "play");
});
test("a completed session does not mask another active session", () => {
  const mixed = {
    state: "done",
    sessions: [...justDone.sessions, ...liveNow.sessions],
  };
  assert(running(mixed));
  assert.equal(stateFor(sample("claude"), mixed, true, t0), "work");
  assert.equal(stateFor(sample("claude"), justDone, true, t0), "read");
  assert.equal(stateFor(sample("antigravity"), undefined, true, t0), "music");
});
test("a shared cap stops work, a single model cap does not imply all models are unavailable", () => {
  const p = sample("claude");
  p.windows[0].usedPercent = 100;
  assert.equal(stateFor(p, undefined, true, t0), "sleep");
  const gemini = sample("gemini");
  gemini.windows[0].usedPercent = 100;
  assert.equal(stateFor(gemini, undefined, true, t0), "read");
  gemini.windows[1].usedPercent = 100;
  assert.equal(stateFor(gemini, undefined, true, t0), "sleep");
});
test("connection errors and silent services are not logged as sleeping", () => {
  const p = sample("codex");
  p.windows[0].usedPercent = 100;
  p.status = "not_configured";
  assert.equal(stateFor(p, undefined, true, t0), "off");
  p.status = "error";
  assert.equal(stateFor(p, undefined, true, t0), "error");
  assert.equal(primaryLimit(p), undefined);
  assert.equal(stateFor(sample("copilot"), undefined, true, t0), "standby");
  assert.equal(stateFor(sample("claude"), liveNow, false, t0), "standby");
});
import { typingPace } from "../src/utils/office.ts";

test("typing speeds up with recent updates and concurrent jobs, not quota or completion events", () => {
  const now = Date.parse("2026-12-12T07:25:00Z");
  const work = (age, state = "working") => ({
    state,
    updatedAt: new Date(now - age).toISOString(),
  });
  const pace = (...sessions) => typingPace({ sessions }, now).pace;
  assert.equal(pace(work(20000)), "steady");
  assert.equal(pace(work(1000)), "quick");
  assert.equal(pace(work(26000), work(22000)), "quick");
  assert.equal(pace(work(23000), work(2000)), "rush");
  assert.equal(pace(work(23000), work(27000), work(15000)), "rush");
  assert.equal(pace(work(13000), work(50, "done")), "steady");
  assert.equal(pace({ state: "working", updatedAt: "unknown" }), "steady");
  assert.equal(typingPace(undefined, now).pace, "steady");
});
test("a fresh update extends the active burst, which then expires without polling", () => {
  const start = Date.parse("2026-12-12T07:25:00Z");
  const activity = {
    sessions: [{ state: "working", updatedAt: new Date(start).toISOString() }],
  };
  assert.deepEqual(typingPace(activity, start), {
    pace: "quick",
    until: start + 12000,
  });
  activity.sessions[0].updatedAt = new Date(start + 5000).toISOString();
  assert.equal(typingPace(activity, start + 12000).pace, "quick");
  assert.deepEqual(typingPace(activity, start + 17000), {
    pace: "steady",
    until: 0,
  });
});

test("expired limits leave pinned, automatic and clipboard summaries", () => {
  const p = sample("codex");
  p.windows = [
    { label: "주간", usedPercent: 100, resetsAt: "2000-01-01T00:00:00Z" },
  ];
  assert.equal(primaryLimit(p), undefined);
  const text = buildClipboardSummary({ providers: [p] }, "remaining", false);
  assert.match(text, /재확인/);
  assert.doesNotMatch(text, /0%/);
});
test("partial API data must stay marked when copied", () => {
  const data = createPreviewDashboard();
  data.serviceApi.status = "partial";
  assert.match(buildClipboardSummary(data, "used"), /일부만 집계/);
  assert.doesNotMatch(
    buildClipboardSummary(data, "used", false),
    /일부만 집계/,
  );
});
test("the board count includes jobs beyond the first three", () => {
  const p = sample("codex");
  const jobs = Array.from({ length: 6 }, (_, i) => ({
    id: String(i),
    state: i === 4 ? "done" : "working",
    updatedAt: new Date().toISOString(),
  }));
  const list = sessions([p], { codex: { sessions: jobs } });
  assert.equal(list.length, 6);
  assert.equal(list[5].state, "done");
});

import {
  sample as collectUsage,
  projection,
  available,
  todaySummary,
  directSession,
  ordered,
} from "../src/utils/work.ts";
test("prediction requires 3 rising samples over 5 minutes with current, matching limits", () => {
  let h = {};
  const now = Date.now(),
    p = sample("codex");
  const take = (at, n) => {
    p.fetchedAt = new Date(at).toISOString();
    p.windows[0].usedPercent = n;
    h = collectUsage(h, [p], at);
    return projection(h, p, p.windows[0], at);
  };
  assert.equal(take(now - 600000, 60), null);
  assert.equal(take(now - 300000, 65), null);
  assert.equal(take(now, 70).eta, now + 1800000);
  assert.equal(projection(h, p, p.windows[0], now + 1300000), null);
  assert.equal(take(now + 60000, 5), null);
  take(now + 240000, 10);
  take(now + 480000, 15);
  p.windows[0].resetsAt = new Date(now + 900000).toISOString();
  assert.equal(take(now + 600000, 18), null);
});
test("recommendations ignore unconnected, stale, exhausted and expired quotas", () => {
  const now = Date.now();
  const a = sample("codex"),
    b = sample("claude");
  b.windows[1].usedPercent = 100;
  assert.deepEqual(
    available([a, b], now).map((x) => x.p.id),
    ["codex"],
  );
  a.status = "local_only";
  assert.equal(available([a, b], now).length, 0);
  a.status = "ok";
  a.fetchedAt = new Date(now - 2000000).toISOString();
  assert.equal(available([a, b], now).length, 0);
});
test("inbox sorts questions first and separates yesterday from today", () => {
  const now = new Date(2026, 11, 23, 12).getTime();
  const rows = [
    { state: "approved", providerId: "codex", completedAt: now - 86400000 },
    {
      state: "pending",
      providerId: "codex",
      completedAt: now,
      question: false,
    },
    {
      state: "pending",
      providerId: "codex",
      completedAt: now - 5000,
      question: true,
    },
  ];
  assert.equal(ordered(rows, "pending")[0].question, true);
  const [r] = todaySummary(rows, [sample("codex")], now);
  assert.equal(r.done, 2);
  assert.equal(r.approved, 0);
  assert(!directSession("codex:fake"));
  assert(directSession("codex:00000000-0000-0000-0000-000000000001"));
});

test("Gemini shares only the Gemini buckets reported by Antigravity", async () => {
  const { linkedCards } = await import("../src/utils/office.ts");
  const src = [
    { id: "gemini", source: "Antigravity 통합", windows: [] },
    {
      id: "antigravity",
      windows: [
        { label: "Gemini 주간", usedPercent: 15 },
        { label: "Claude", usedPercent: 30 },
      ],
    },
  ];
  const [g] = linkedCards(src);
  assert.equal(g.windows.length, 1);
  assert.equal(g.windows[0].usedPercent, 15);
  assert.equal(src[0].windows.length, 0);
  assert.equal(
    linkedCards([{ ...src[0], source: "Gemini API" }, src[1]])[0].windows
      .length,
    0,
  );
});
