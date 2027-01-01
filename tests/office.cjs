const { chromium } = require("playwright"),
  assert = require("node:assert/strict");
const { DEFAULT_SETTINGS, createPreviewDashboard } = require(
  process.cwd() + "/src/types.ts",
);
const executablePath = process.env.OFFICE_TEST_CHROMIUM || undefined;
(async () => {
  const browser = await chromium.launch({ executablePath, headless: true });
  const { preview } = await import("vite");
  const server = await preview({
    preview: { host: "127.0.0.1", port: 0, open: false },
  });
  const url = server.resolvedUrls.local[0];
  const results = {},
    errors = [];
  try {
    const pageFor = async (
      settings,
      data = createPreviewDashboard(),
      delay = 0,
      view = { width: 376, height: 760 },
    ) => {
      const p = await browser.newPage({
        viewport: view,
        locale: "ko-KR",
        colorScheme: "dark",
      });
      p.setDefaultTimeout(3200);
      p.on("pageerror", (e) => errors.push(e.message));
      await p.route(/^https?:/, (route) => {
        if (route.request().url().startsWith(url)) return route.continue();
        errors.push("unexpected external");
        return route.abort();
      });
      await p.addInitScript(
        ({ s, data, delay }) => {
          let n = 0,
            cb = {},
            events = {};
          window.records = [];
          window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
          window.connectionUpdate = (provider) =>
            events["connection:updated"]?.({ payload: provider });
          window.finishJob = (id) =>
            events["activity:completed"]?.({
              payload: {
                providerId: id,
                providerName: id,
                sessionName: "가상 작업",
                completedAt: new Date().toISOString(),
              },
            });
          window.__TAURI_INTERNALS__ = {
            transformCallback: (fn) => {
              cb[++n] = fn;
              return n;
            },
            unregisterCallback() {},
            invoke: async (cmd, args) => {
              window.records.push(cmd);
              if (cmd === "get_settings") {
                await new Promise((r) => setTimeout(r, delay));
                return s;
              }
              if (cmd === "quota_news")
                return {
                  checked: ["claude", "codex"],
                  posts: [
                    {
                      provider: "claude",
                      url: "https://support.claude.com/en/articles/17007452-what-is-a-limit-reset",
                      title: "Claude 보관 리셋권 사용 조건",
                    },
                  ],
                };
              if (cmd === "fetch_system_resources") return null;
              if (cmd === "fetch_all_usage") {
                if (delay === 77) {
                  cb[args.progress.id]({
                    index: 0,
                    message: data.providers[1],
                  });
                  return new Promise((resolve) => {
                    window.release = () => resolve(data);
                  });
                }
                return data;
              }
              if (cmd === "get_inbox" && s.edgeAutoHide) {
                return ["pending", "later", "pending"].map((state, index) => ({
                  key: "receipt-" + index,
                  sessionId:
                    "codex:00000000-0000-0000-0000-00000000000" + index,
                  sessionName: index === 2 ? "run" : "시안 " + index,
                  providerId: "codex",
                  state,
                  automatic: index === 2,
                  files: [],
                  note: "",
                  question: false,
                  completedAt: new Date().toISOString(),
                }));
              }
              if (cmd === "set_edge_peek") {
                window.peek = args.peeking;
                return;
              }
              if (cmd === "take_startup_warnings" || cmd === "get_inbox")
                return [];
              if (cmd === "save_secret") return s;
              if (cmd === "cancel_refresh") return;

              if (cmd === "fetch_live_activities") return {};
              if (cmd === "save_settings") {
                s = args.settings;
                return s;
              }
              if (cmd === "plugin:event|listen") {
                events[args.event] = cb[args.handler];
                return ++n;
              }
              if (
                cmd === "plugin:event|unlisten" ||
                cmd === "set_window_size" ||
                cmd === "plugin:updater|check"
              )
                return null;
              throw Error("unexpected " + cmd);
            },
          };
        },
        {
          s: {
            ...DEFAULT_SETTINGS,
            autoUpdate: false,
            characterMotion: "on",
            ...settings,
          },
          data,
          delay,
        },
      );
      await p.goto(url);
      await p.locator(".overview-item").first().waitFor();
      return p;
    };
    const snap = (p, n) =>
      process.env.OFFICE_TEST_OUTPUT
        ? p.locator(".shell").screenshot({
            path: require("path").join(
              process.env.OFFICE_TEST_OUTPUT,
              n + ".png",
            ),
          })
        : Promise.resolve();
    let p = await pageFor(
      {
        showLiveActivity: false,
        notifyTaskComplete: false,
        showSystemMonitor: false,
      },
      undefined,
      260,
    );
    assert.equal(await p.locator(".pc-quick").count(), 0);
    assert.equal(
      await p.evaluate(() => records.includes("fetch_system_resources")),
      false,
    );
    results.bothOff = await p.evaluate(() => ({
      initialActivityScans: records.filter((x) => x === "fetch_live_activities")
        .length,
      workTab: [...document.querySelectorAll("nav button")].some((b) =>
        b.innerText.includes("작업"),
      ),
    }));
    await p.close();
    const dropped = createPreviewDashboard();
    const g = dropped.providers.find((x) => x.id === "grok");
    Object.assign(g, {
      status: "expired",
      windows: [],
      todayTokens: 0,
      source: "토큰 만료",
    });
    const recovered = {
      ...g,
      status: "ok",
      source: "Grok CLI API",
      fetchedAt: new Date(Date.now() + 5000).toISOString(),
    };
    p = await pageFor({ autoReconnect: true }, dropped);
    const grokCard = p.locator('[data-limit="grok"]');
    assert.match(await grokCard.innerText(), /로그인 만료/);
    await p.evaluate((arg) => window.connectionUpdate(arg), recovered);
    await grokCard.getByText("연결됨").waitFor();
    await p.evaluate((arg) => window.connectionUpdate(arg), g);
    assert.match(await grokCard.innerText(), /연결됨/);
    await grokCard.click();
    await p.getByText("Grok 연결됨 · 사용률 미제공").waitFor();
    assert.equal(await p.locator(".provider.grok .limit").count(), 0);
    assert.equal(
      await p.locator(".provider.grok").getByText("설치·로그인 열기").count(),
      0,
    );
    await p.close();
    p = await pageFor({ autoReconnect: false }, dropped);
    await p.evaluate((arg) => window.connectionUpdate(arg), recovered);
    assert.match(
      await p.locator('[data-limit="grok"]').innerText(),
      /로그인 만료/,
    );
    await p.close();
    p = await pageFor({
      enabledProviders: { ...DEFAULT_SETTINGS.enabledProviders, codex: false },
      notifyTaskComplete: false,
    });
    await p.evaluate(() => window.finishJob("codex"));
    await p.waitForTimeout(120);
    results.disabledProvider = {
      seats: await p.locator(".seat.codex").count(),
      banner: await p.locator(".banner").allInnerTexts(),
    };
    await snap(p, "disabled");
    await p.locator(".quota-news>button").click();
    await p.getByText(/Claude 보관 리셋권 사용 조건/).waitFor();
    await p.locator(".news-status button").click();
    await p.locator(".quota-news>button").click();
    await p.close();
    let data = createPreviewDashboard();
    data.providers.forEach((x) => {
      x.windows = [
        {
          label: "주간",
          usedPercent: x.id === "codex" ? 100 : 30,
          resetsAt: new Date(
            Date.now() + (x.id === "codex" ? -1 : 1) * 3600000,
          ).toISOString(),
        },
      ];
      x.status = x.id === "codex" ? "local_only" : "ok";
    });
    data.serviceApi = {
      ...data.serviceApi,
      configured: true,
      status: "partial",
      mode: "provider_admin",
      periodLabel: "최근 30일",
      totalTokens: 0,
      totalCalls: 0,
      totalCostUsd: 7,
      totalCostKrw: 9660,
      breakdown: [{ label: "OpenAI API", calls: 0, costUsd: 7, costKrw: 9660 }],
      detail: "Anthropic HTTP 503",
    };
    p = await pageFor({}, data);
    results.oldReset = {
      main: await p.locator(".spotlight").innerText(),
      status: await p.locator(".seat.codex .plate").innerText(),
    };
    await snap(p, "oldLimit");
    await p.locator("nav button").last().click();
    results.partial = await p.locator(".cost").innerText();
    await snap(p, "admin");
    await p.locator(".cost .text-action").click();
    await p.locator(".prefs select").first().selectOption("provider_admin");
    await p.locator("input[type=password]").first().fill("synthetic-dummy");
    await p.getByRole("button", { name: "화면", exact: true }).click();
    await p
      .locator(".prefs button")
      .filter({ hasText: /^API 비용$/ })
      .first()
      .click();
    results.draftLost =
      (await p.locator("input[type=password]").first().inputValue()).length ===
      0;
    await p.locator("input[type=password]").first().fill("synthetic-dummy");
    await p
      .getByRole("button", { name: "키와 설정 저장", exact: true })
      .click();
    await p.waitForTimeout(150);
    results.generalSave = await p.evaluate(() => ({
      open: !!document.querySelector(".prefs"),
      saved: records.filter((x) => x.startsWith("save_")),
    }));
    await p.close();
    for (const count of [1, 2, 3, 4, 5, 6]) {
      const entries = Object.keys(DEFAULT_SETTINGS.enabledProviders);
      p = await pageFor(
        {
          nicknames: Object.fromEntries(
            entries.map((id) => [id, "한글여섯글자"]),
          ),
          fontSize: "large",
          enabledProviders: Object.fromEntries(
            entries.map((id, i) => [id, i < count]),
          ),
        },
        undefined,
        0,
        { width: 408, height: 756 },
      );
      await p.evaluate(
        (ids) => ids.forEach((id) => window.finishJob(id)),
        entries.slice(0, count),
      );
      await p.waitForTimeout(350);
      results["seats" + count] = await p.evaluate(() => ({
        bubbles: document.querySelectorAll(".hooray").length,
        clip: [
          ...document.querySelectorAll(
            ".shell,.seat,.office-scene,.plate,.plate b,.hooray,.overview-item,.work-lines",
          ),
        ]
          .filter((e) => e.scrollWidth > e.clientWidth + 1 && e.clientWidth)
          .map((e) => e.className),
        scene: document.querySelector(".office-scene")?.offsetHeight,
      }));
      if (count === 6 || count === 1) await snap(p, "large" + count);
      await p.close();
    }
    p = await pageFor({}, undefined, 77);
    await p.locator(".overview-item.codex strong").waitFor();
    assert.equal(await p.locator(".overview-item.claude strong").count(), 0);
    await p.evaluate(() => window.release());
    await p.locator(".overview-item.claude strong").waitFor();
    await p.close();
    assert.deepEqual(results.bothOff, {
      initialActivityScans: 0,
      workTab: false,
    });
    assert.deepEqual(results.disabledProvider, { seats: 0, banner: [] });
    assert(!results.oldReset.main.includes("코덱이"));
    assert.match(results.partial, /일부만 집계/);
    assert.match(results.partial, /호출 미제공/);
    assert.equal(results.draftLost, false);
    assert.deepEqual(results.generalSave, {
      open: false,
      saved: ["save_secret", "save_settings"],
    });
    for (let i = 1; i <= 6; i++) {
      assert.equal(results["seats" + i].bubbles, i);
      assert.deepEqual(results["seats" + i].clip, []);
    }
    const docked = await pageFor({ edgeAutoHide: true, dockedEdge: "left" });
    await docked.locator(".mail-strip").click();
    assert.equal(await docked.locator(".mail-count").innerText(), "1");
    assert.equal(await docked.locator(".slip").count(), 1);
    assert.equal(await docked.locator(".legacy-runs>div").count(), 1);
    await docked.locator(".approve-all").click();
    assert.match(await docked.locator(".bulk-check").innerText(), /미확인 1건/);
    await snap(docked, "bulk-confirm");
    await docked.locator(".bulk-check button").first().click();
    await docked.locator(".review-filters button").nth(1).click();
    await docked
      .getByRole("button", { name: "수정 요청", exact: true })
      .click();
    await docked.locator(".write-note textarea").fill("보관할 초안");
    await docked.locator(".write-note textarea").evaluate((el) => el.blur());
    // Move the pointer outside, otherwise the new peek strip immediately receives mouseenter.
    await docked.mouse.move(108, 33);
    await docked.mouse.move(600, 33);
    await docked.locator(".peek").waitFor();
    assert.equal(await docked.evaluate(() => window.peek), true);
    await docked.locator(".peek").hover();
    await docked.locator(".write-note textarea").waitFor();
    assert.equal(await docked.evaluate(() => window.peek), false);
    assert.equal(
      await docked
        .locator(".review-filters button")
        .nth(1)
        .getAttribute("aria-pressed"),
      "true",
    );
    assert.equal(
      await docked.locator(".write-note textarea").inputValue(),
      "보관할 초안",
    );
    await docked.close();
    const sample = await browser.newPage({
      viewport: { width: 430, height: 800 },
      locale: "ko-KR",
    });
    sample.setDefaultTimeout(3500);
    await sample.goto(url);
    await sample.locator(".office-scene").waitFor();
    assert(
      await sample
        .locator(".topbar img")
        .evaluate((image) => image.complete && image.naturalWidth > 0),
    );
    assert.equal(await sample.locator(".seat.is-work").count(), 2);
    assert.equal(await sample.locator(".work-lines .line.finished").count(), 1);
    await sample.locator(".line.finished").click();
    await sample.locator(".task-entry.selected .task.done").waitFor();
    await sample.keyboard.press("Escape");
    await sample.locator(".office-scene").waitFor();
    await sample.locator(".try-cheer").click();
    await sample.locator(".seat.is-cheer .hooray").waitFor();
    await sample
      .locator(".seat.is-cheer")
      .waitFor({ state: "detached", timeout: 5200 });
    assert.equal(await sample.locator(".seat.is-work").count(), 2);
    assert.equal(await sample.locator(".seat.codex .backlog").count(), 1);
    assert.equal(await sample.locator(".seat.codex .coffee-boost").count(), 1);
    assert.equal(await sample.locator(".paper-hold").count(), 1);
    await sample.locator(".mail-strip").click();
    assert.equal(await sample.locator(".slip").count(), 3);
    assert.equal(await sample.locator(".slip.attention").count(), 1);
    const batch = sample.getByRole("button", {
      name: "전체 결재",
      exact: true,
    });
    await batch.click();
    await sample.locator(".bulk-check button").first().click();
    assert.equal(await sample.locator(".slip").count(), 3);
    await batch.click();
    await sample.locator(".bulk-check input").uncheck();
    await sample.getByRole("button", { name: "2건 결재" }).click();
    assert.equal(await sample.locator(".slip").count(), 1);
    assert.equal(await sample.locator(".slip.attention").count(), 1);
    await sample.getByRole("button", { name: "전체 결재 취소" }).click();
    assert.equal(await sample.locator(".slip").count(), 3);
    await batch.click();
    await sample.getByRole("button", { name: "3건 결재" }).click();
    assert.equal(await sample.locator(".slip").count(), 0);
    await sample.locator(".review-filters button").last().click();
    assert.equal(await sample.locator(".slip").count(), 4);
    await sample.getByRole("button", { name: "전체 결재 취소" }).click();
    assert.equal(await sample.locator(".slip").count(), 1);
    await sample.locator(".review-filters button").first().click();
    assert.equal(await sample.locator(".slip").count(), 3);
    await sample.locator(".slip-actions .approve").first().click();
    assert.equal(await sample.locator(".slip").count(), 2);
    await sample.locator(".decision-feedback button").click();
    assert.equal(await sample.locator(".slip").count(), 3);
    await sample.locator(".slip-actions button:last-child").first().click();
    assert.equal(await sample.locator(".slip").count(), 2);
    await sample.locator(".slip-actions button:nth-child(2)").first().click();
    await sample.locator(".write-note textarea").fill("1쪽 제목을 확인하세요.");
    await sample.locator(".office-nav button").first().click();
    await sample.locator(".mail-strip").click();
    await sample.getByRole("button", { name: "이어서 쓰기" }).click();
    assert.equal(
      await sample.locator(".write-note textarea").inputValue(),
      "1쪽 제목을 확인하세요.",
    );
    await sample.getByRole("button", { name: "메모 저장" }).click();
    await sample.locator(".review-filters button").nth(2).click();
    assert.equal(
      await sample.locator(".saved-note").innerText(),
      "1쪽 제목을 확인하세요.",
    );
    await sample.locator(".office-nav button").nth(2).click();
    await sample.getByRole("button", { name: "오늘의 실적" }).click();
    await sample.locator(".day-totals").waitFor();
    assert.equal(await sample.locator(".day-row").count(), 7);
    await sample.locator(".office-nav button").nth(1).click();
    await sample.locator(".advisor-head").click();
    await sample.locator(".forecast").first().waitFor();
    assert.match(
      await sample.locator(".advisor-content").innerText(),
      /소진 예상/,
    );
    await sample.locator(".pc-quick").click();
    const pc = sample.locator(".pc-panel");
    await pc.locator(".pc-row").first().waitFor();
    await pc.getByText("AI만", { exact: true }).click();
    assert.ok((await pc.locator(".pc-row").count()) > 0);
    assert.match(await pc.innerText(), /강인T 조교실/);
    await pc.locator(".pc-sort button").last().click();
    assert.equal(
      await pc.locator(".pc-sort button").last().getAttribute("aria-pressed"),
      "true",
    );
    await pc.getByTitle("사무실로 돌아가기").click();
    assert.equal(await sample.locator(".seat.codex").count(), 1);
    await sample.close();
    assert.deepEqual(errors, []);
    console.log("Office interaction and provider state checks passed.");
  } finally {
    if (process.env.OFFICE_TEST_OUTPUT)
      console.log(JSON.stringify({ results, errors }));
    await server.close();
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
