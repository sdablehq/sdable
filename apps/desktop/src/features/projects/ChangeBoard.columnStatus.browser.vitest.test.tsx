import { hooks, container, t, noop, createChange, openChange, range, relativeRange, reading, updating, stale, reads, stateFor, pageFor, renderBoard, mount, settleRun, headerLabels, counts, measure } from "./ChangeBoard.columnStatus.fixture.test";
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { ChangeQueryRequests, changeQueryKey } from "../../actions/changeQueryRequests";
import { readBoardSummaryRevisions, subscribeBoardSummaries } from "../../actions/boardSummarySubscriptions";
import { getChangeQueryMatches, queryChangeCounts, queryChanges, readChangeSummaries } from "../../lib/desktop";
import { createProjectStore } from "../../state/project/projectStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import type { ChangeStage } from "../../types/change";
import { draftApproveAndRunEligible } from "./draftStartEligibility";

test("每列固定 240px，宽屏两端对齐，窄窗横滚，只有 Draft 列头可新建，Done 逐日回看", async () => {
  await mount("current");
  for (const read of reads.splice(0)) {
    const result = pageFor(read.query, false);
    const card = result.items[0]!;
    if (read.query.stage === "Done") {
      result.items = [4, 4, 3].map((day, index) => ({ ...card, change: {
        ...card.change, id: `done-${index}`, stageEnteredAtMs: new Date(2026, 9, day, 15 - index, 5).getTime(),
      } }));
    } else card.change.title = "UnbrokenLongTitle".repeat(4);
    read.resolve(result);
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const columns = [...container!.querySelectorAll<HTMLElement>(".board-column")];
  expect(columns.map(column => column.getAttribute("aria-label"))).toEqual(["Draft", "Active", "Ready", "Done"]);
  for (const width of [1866, 1008, 964, 720]) {
    container!.style.width = `${width}px`;
    const rects = columns.map(column => column.getBoundingClientRect());
    expect(rects[3]!.right - rects[0]!.left).toBe(Math.max(width, 1008));
    expect(rects.map(rect => rect.width)).toEqual([240, 240, 240, 240]);
    for (const column of columns) expect(column.scrollWidth).toBe(column.clientWidth);
  }
  const create = container!.querySelectorAll<HTMLButtonElement>(`button[aria-label="${t.createChange}"]`);
  expect(create).toHaveLength(1);
  expect(create[0]!.closest(".board-column--draft .board-column__header")).not.toBeNull();
  create[0]!.focus();
  await userEvent.keyboard("{Enter}");
  expect(createChange).toHaveBeenCalledTimes(1);
  expect(container!.querySelectorAll("input[type=checkbox]")).toHaveLength(1);
  const done = columns[3]!;
  expect([...done.querySelectorAll("h3")].map(node => node.textContent)).toEqual(["2026-10-04", "2026-10-03"]);
  expect([...done.querySelectorAll(".board-card time")].map(node => node.textContent)).toEqual(["15:05", "14:05", "13:05"]);
  expect(done.querySelector(".board-card__actions")).toBeNull();
  done.querySelector<HTMLButtonElement>(".board-card")!.click();
  expect(openChange).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: "done-0", stage: "Done" }));
});

test("等待执行者、暂停和未知保持静态，无轮次时不占操作空间", async () => {
  await mount("current");
  for (const read of reads.splice(0)) {
    const result = pageFor(read.query, false);
    if (read.query.stage === "Running") {
      const card = result.items[0]!;
      const idle = { playing: true, working: false, awaitingHuman: false };
      result.items = [
        { ...card, workRound: { ...idle, executorWait: "waiting" } },
        { ...card, change: { ...card.change, id: "paused" }, workRound: { ...idle, playing: false } },
        { ...card, change: { ...card.change, id: "unknown" }, workRound: null },
      ];
    }
    read.resolve(result);
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const active = container!.querySelector(".board-column--running")!;
  expect([...active.querySelectorAll(".change-activity")].map(node => node.textContent))
    .toEqual([t.workRoundExecutorWaiting, t.workRoundPaused, t.workRoundStatusUnknown]);
  expect(active.querySelector(".change-activity--running")).toBeNull();
  expect(active.querySelectorAll(".board-card__actions")).toHaveLength(2);
});

test("英文窄列内的专项不挤出准备与启动，空结果保留唯一列头新建", async () => {
  await mount("current");
  await renderBoard("current", range, undefined, () => true, "en-US");
  container!.style.width = "720px";
  for (const read of reads.splice(0)) {
    const result = pageFor(read.query, false);
    result.items[0]!.initiative = { initiativeId: "alpha", number: 1, title: "Shared work" };
    read.resolve(result);
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  for (const size of [12, 14]) {
    container!.style.setProperty("--appearance-ui-size", `${size}px`);
    const card = draft.querySelector<HTMLElement>(".board-card-shell")!.getBoundingClientRect();
    for (const selector of [".prepared-control__box", ".board-card__actions button"]) {
      const control = draft.querySelector<HTMLElement>(selector)!.getBoundingClientRect();
      expect(control.width).toBeGreaterThan(0);
      expect(control.left).toBeGreaterThanOrEqual(card.left);
      expect(control.right).toBeLessThanOrEqual(card.right);
    }
  }
  hooks.cache!.invalidate("P", null, 1);
  await vi.waitFor(() => expect(reads.length).toBe(4));
  for (const read of reads.splice(0)) read.resolve({ ...pageFor(read.query, true), items: [], matchedCount: 0, totalCount: 0 });
  await vi.waitFor(() => expect(container!.querySelector(".board-card-shell")).toBeNull());
  expect(container!.querySelectorAll(`button[aria-label="${locales["en-US"].createChange}"]`)).toHaveLength(1);
  expect(container!.querySelector(".board-empty-initiative")).toBeNull();
});

test("Draft 卡片按生产资格置灰启动并说明缺少或需更新方案", async () => {
  await mount("current", range, draftApproveAndRunEligible);
  await vi.waitFor(() => expect(headerLabels()).toEqual(Array(4).fill(reading)));
  await settleRun(false);
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const start = () => [...container!.querySelectorAll<HTMLButtonElement>(".board-card__actions button")].find(button => button.title === t.draftStartNeedsPlan);
  await vi.waitFor(() => expect(start()).toBeTruthy());
  expect(start()!.disabled).toBe(true);
});

async function checkStatusTargets(label: string) {
  container!.style.width = "720px";
  container!.style.overflow = "auto";
  expect(container!.scrollWidth).toBe(1008);
  for (const size of [12, 14]) {
    container!.style.setProperty("--appearance-ui-size", `${size}px`);
    container!.querySelector<HTMLButtonElement>(".board-column__header button")!.focus();
    await userEvent.tab({ shift: true });
    const triggers = [...container!.querySelectorAll<HTMLElement>(".board-column__header .tooltip-icon")];
    expect(document.activeElement).toBe(triggers[0]);
    const measured = triggers.map(trigger => {
      trigger.focus();
      const box = trigger.getBoundingClientRect(), header = trigger.closest(".board-column__header")!.getBoundingClientRect();
      const canvas = container!.getBoundingClientRect();
      expect(Math.min(box.left - canvas.left, canvas.right - box.right)).toBeGreaterThanOrEqual(4);
      const style = getComputedStyle(trigger);
      expect([box.width, box.height, trigger.parentElement!.clientWidth]).toEqual([24, 24, 24]);
      expect([style.outlineStyle, style.outlineWidth, style.outlineOffset]).toEqual(["solid", "2px", "2px"]);
      expect(Math.min(box.left - header.left, header.right - box.right, box.top - header.top, header.bottom - box.bottom)).toBeGreaterThanOrEqual(4);
      expect(document.elementFromPoint(box.left + 2, box.top + 2)).toBe(trigger);
      expect(trigger.querySelector("svg")!.getBoundingClientRect().width).toBeLessThan(17);
      return [box.width, box.height, style.outlineWidth, style.outlineOffset];
    });
    expect(container!.scrollLeft).toBeGreaterThan(0);
    await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup:not([data-ending-style])")?.textContent).toBe(label));
    console.info("Board status", label, size, JSON.stringify(measured));
    triggers.at(-1)!.blur();
  }
}

for (const view of ["current", "cancelled"] as const) {
  test(`${view}: loading and stale states live in the active header without moving the cards`, async () => {
    const columns = await mount(view);
    const countedColumns = view === "cancelled" ? 1 : columns - 1;

    expect(counts()).toEqual(Array(countedColumns).fill("—"));
    await vi.waitFor(() => expect(headerLabels()).toEqual(Array(columns).fill(reading)));
    if (view === "current") await checkStatusTargets(reading);
    const trigger = container!.querySelector<HTMLElement>(".board-column__header .tooltip-icon, header .tooltip-icon")!;
    trigger.focus();
    await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup")?.textContent).toBe(reading));
    trigger.blur();
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);

    await settleRun(false);
    await vi.waitFor(() => expect(headerLabels()).toEqual([]));
    expect(counts()).toEqual(Array(countedColumns).fill("3 / 5"));
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);
    const baseline = measure();
    if (view === "cancelled") {
      expect(container!.querySelector(`button[aria-label="${t.createChange}"]`)).toBeNull();
      expect(container!.querySelector(".board-card__actions")).toBeNull();
      container!.querySelector<HTMLButtonElement>(".board-card")!.click();
      expect(openChange).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ stage: "Cancelled" }));
    }
    const titles = [...container!.querySelectorAll(".board-card__title")].map(node => node.textContent);
    expect(new Set(baseline.map(item => item.headerHeight)).size).toBe(1);
    expect(baseline.every(item => item.cardsOffset === 0)).toBe(true);

    hooks.cache!.invalidate("P", null, 1);
    await vi.waitFor(() => expect(reads.length).toBe(columns));
    await vi.waitFor(() => expect(headerLabels()).toEqual(Array(columns).fill(updating)));
    expect(counts()).toEqual(Array(countedColumns).fill("3 / 5"));
    expect(measure()).toEqual(baseline);
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);

    await settleRun(false);
    await vi.waitFor(() => expect(headerLabels()).toEqual([]));
    expect(counts()).toEqual(Array(countedColumns).fill("3 / 5"));
    expect(measure()).toEqual(baseline);
    expect([...container!.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(titles);

    if (view === "current") {
      hooks.cache!.invalidate("P", "card-Draft", 2);
      await vi.waitFor(() => expect(reads.length).toBe(1));
      await vi.waitFor(() => expect(headerLabels()).toEqual([updating]));
      await settleRun(false);
      await vi.waitFor(() => expect(headerLabels()).toEqual([]));
      expect(measure()).toEqual(baseline);
    }

    hooks.cache!.invalidate("P", null, 3);
    await vi.waitFor(() => expect(reads.length).toBe(columns));
    for (const read of reads.splice(0, columns)) read.reject(new Error("Controlled query read failed"));
    await vi.waitFor(() => expect(container!.querySelectorAll(".change-column-feedback > [role=alert]").length).toBe(columns));
    expect(counts()).toEqual(Array(countedColumns).fill("3 / 5"));
    expect(headerLabels()).toEqual(Array(columns).fill(stale));
    if (view === "current") await checkStatusTargets(stale);
    expect(container!.querySelectorAll(".board-column__status-icon").length).toBe(0);
    expect(measure().map(item => item.headerHeight)).toEqual(baseline.map(item => item.headerHeight));
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(columns);

    const retries = [...container!.querySelectorAll<HTMLButtonElement>(".change-column-feedback button")]
      .filter(button => button.textContent === t.changePageRetry);
    expect(retries.length).toBe(columns);
    flushSync(() => retries.forEach(button => button.click()));
    await vi.waitFor(() => expect(reads.length).toBe(columns));
    await vi.waitFor(() => expect(headerLabels()).toEqual(Array(columns).fill(updating)));
    await settleRun(true);
    await vi.waitFor(() => expect(headerLabels()).toEqual([]));
    expect(counts()).toEqual(Array(countedColumns).fill("4 / 6"));
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);
    expect(container!.querySelectorAll(".change-column-feedback > [role=alert]").length).toBe(0);

    await renderBoard(view, { start: "2026-11-01T00:00", end: "2026-11-02T00:00" });
    await vi.waitFor(() => expect(reads.length).toBe(columns));
    expect(container!.querySelectorAll(".board-card-shell").length).toBe(0);
    expect(counts()).toEqual(Array(countedColumns).fill("—"));
    await vi.waitFor(() => expect(headerLabels()).toEqual(Array(columns).fill(reading)));
    for (const read of reads.splice(0, columns)) read.reject(new Error("New scope read failed"));
    await vi.waitFor(() => expect(container!.querySelectorAll(".change-column-feedback > [role=alert]").length).toBe(columns));
    expect(container!.querySelectorAll(".board-card-shell").length).toBe(0);
    expect(counts()).toEqual(Array(countedColumns).fill("—"));
    expect(headerLabels()).toEqual([]);
  });
}

function appendedPage(query: ChangeListQuery, stage: ChangeStage, suffix = ""): ChangeQueryPage {
  return { ...pageFor(query, false), items: [{ ...changeRuntimeFixture({ state: stateFor(stage) }),
    change: { ...changeFixture({ projectId: "P", id: `appended-${stage}${suffix}`, title: `Appended ${stage}`, stage }), hasDescription: true } }],
    nextCursor: null };
}

async function mountWithDoneHistory(boardRange: typeof range = range) {
  const columns = await mount("current", boardRange);
  for (const read of reads.splice(0, columns)) {
    read.resolve({ ...pageFor(read.query, false), nextCursor: read.query.stage === "Done" ? "done-page-2" : null });
  }
  await vi.waitFor(() => expect(reads.length).toBe(0));
  const done = container!.querySelector<HTMLElement>(".board-column--done")!;
  await vi.waitFor(() => expect(done.querySelector(".change-load-more")).not.toBeNull());
  return done;
}

test("加载更多只读取本列下一页并追加到已有卡片之后", async () => {
  const done = await mountWithDoneHistory();
  expect(container!.querySelectorAll(".change-load-more").length).toBe(1);
  const before = [...done.querySelectorAll(".board-card__title")].map(node => node.textContent);
  const button = done.querySelector<HTMLButtonElement>(".change-load-more")!;
  flushSync(() => button.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  expect(reads[0]!.query.stage).toBe("Done");
  expect(reads[0]!.query.cursor).toBe("done-page-2");
  await vi.waitFor(() => expect(button.getAttribute("aria-busy")).toBe("true"));
  expect(button.disabled).toBe(true);
  expect([...done.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(before);
  reads.shift()!.resolve(appendedPage({ stage: "Done", limit: 50, cursor: "done-page-2" }, "Done"));
  await vi.waitFor(() => expect(done.querySelectorAll(".board-card__title").length).toBe(before.length + 1));
  expect([...done.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual([...before, "Appended Done"]);
  expect(done.querySelector(".change-load-more")).toBeNull();
  expect(done.querySelector(".board-column__count")).toBeNull();
});

test("继续加载失败保留已加载卡片并在原位置重试同一游标", async () => {
  const done = await mountWithDoneHistory();
  const before = done.querySelectorAll(".board-card__title").length;
  flushSync(() => done.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  reads.shift()!.reject(new Error("load more failed"));
  await vi.waitFor(() => expect(done.querySelector(".change-load-more__error")).not.toBeNull());
  expect(done.querySelectorAll(".board-card__title").length).toBe(before);
  const retry = [...done.querySelectorAll<HTMLButtonElement>(".change-load-more__error button")]
    .find(node => node.textContent === t.changePageRetry)!;
  flushSync(() => retry.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  expect(reads.map(read => read.query.cursor)).toEqual(["done-page-2"]);
  reads.shift()!.resolve(appendedPage({ stage: "Done", limit: 50, cursor: "done-page-2" }, "Done"));
  await vi.waitFor(() => expect(done.querySelectorAll(".board-card__title").length).toBe(before + 1));
  expect(reads.length).toBe(0);
  expect(done.querySelector(".change-load-more")).toBeNull();
});

test("相对时间窗口下继续加载失败重试复用同一游标与已求值范围", async () => {
  const done = await mountWithDoneHistory(relativeRange);
  const before = [...done.querySelectorAll(".board-card__title")].map(node => node.textContent);
  flushSync(() => done.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  const attempt = reads.shift()!;
  expect(attempt.query.cursor).toBe("done-page-2");
  const evaluated = [attempt.query.stageEnteredFromMs, attempt.query.stageEnteredBeforeMs];
  expect(evaluated.every(value => typeof value === "number")).toBe(true);
  attempt.reject(new Error("load more failed"));
  await vi.waitFor(() => expect(done.querySelector(".change-load-more__error")).not.toBeNull());
  expect([...done.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(before);
  const retry = [...done.querySelectorAll<HTMLButtonElement>(".change-load-more__error button")]
    .find(node => node.textContent === t.changePageRetry)!;
  flushSync(() => retry.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  const retried = reads.shift()!;
  expect(retried.query.cursor).toBe("done-page-2");
  expect([retried.query.stageEnteredFromMs, retried.query.stageEnteredBeforeMs]).toEqual(evaluated);
  expect([...done.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(before);
  retried.resolve(appendedPage({ ...retried.query, cursor: "done-page-2" }, "Done"));
  await vi.waitFor(() => expect(done.querySelectorAll(".board-card__title").length).toBe(before.length + 1));
  expect(reads.length).toBe(0);
  expect([...done.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual([...before, "Appended Done"]);
  expect(done.querySelector(".change-load-more")).toBeNull();
});

async function mountWithThreeDonePages() {
  const done = await mountWithDoneHistory();
  flushSync(() => done.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  reads.shift()!.resolve({ ...appendedPage({ stage: "Done", limit: 50, cursor: "done-page-2" }, "Done", "-2"), nextCursor: "done-page-3" });
  await vi.waitFor(() => expect(done.querySelectorAll(".board-card__title").length).toBe(2));
  await vi.waitFor(() => expect(done.querySelector<HTMLButtonElement>(".change-load-more")!.disabled).toBe(false));
  flushSync(() => done.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  reads.shift()!.resolve(appendedPage({ stage: "Done", limit: 50, cursor: "done-page-3" }, "Done"));
  await vi.waitFor(() => expect(done.querySelectorAll(".board-card__title").length).toBe(3));
  expect(done.querySelector(".change-load-more")).toBeNull();
  return done;
}

test("Cancelled 列仅在激活加载更多时追加下一页", async () => {
  const columns = await mount("cancelled");
  expect(columns).toBe(1);
  const first = reads.shift()!;
  expect(first.query.stage).toBe("Cancelled");
  first.resolve({ ...pageFor(first.query, false), nextCursor: "cancelled-page-2" });
  await vi.waitFor(() => expect(reads.length).toBe(0));
  const column = container!.querySelector<HTMLElement>(".board-column--cancelled")!;
  await vi.waitFor(() => expect(column.querySelector(".change-load-more")).not.toBeNull());
  const before = [...column.querySelectorAll(".board-card__title")].map(node => node.textContent);
  flushSync(() => column.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  expect(reads[0]!.query.stage).toBe("Cancelled");
  expect(reads[0]!.query.cursor).toBe("cancelled-page-2");
  reads.shift()!.resolve(appendedPage({ stage: "Cancelled", limit: 50, cursor: "cancelled-page-2" }, "Cancelled"));
  await vi.waitFor(() => expect(column.querySelectorAll(".board-card__title").length).toBe(before.length + 1));
  expect([...column.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual([...before, "Appended Cancelled"]);
  expect(column.querySelector(".change-load-more")).toBeNull();
});

test("重新进入时中间页后台读取失败显示列错误与重试并保留已加载卡片", async () => {
  const done = await mountWithThreeDonePages();
  const titles = [...done.querySelectorAll(".board-card__title")].map(node => node.textContent);
  await cleanupReact();
  document.body.append(container!);
  await renderBoard("current", range);
  await vi.waitFor(() => expect(reads.length).toBe(4));
  const remounted = container!.querySelector<HTMLElement>(".board-column--done")!;
  await vi.waitFor(() => expect(remounted.querySelectorAll(".board-card__title").length).toBe(3));
  const batch = reads.splice(0, reads.length);
  const first = batch.find(read => read.query.stage === "Done")!;
  expect(first.query.cursor).toBeNull();
  for (const read of batch) read.resolve(pageFor(read.query, false));
  await vi.waitFor(() => expect(reads.map(read => read.query.cursor)).toEqual(["done-page-2"]));
  reads.shift()!.reject(new Error("middle page refresh failed"));
  expect(reads).toEqual([]);
  await vi.waitFor(() => expect(remounted.querySelector(".change-column-feedback > [role=alert]")).not.toBeNull());
  expect(remounted.textContent).toContain("middle page refresh failed");
  expect([...remounted.querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(titles);
  expect(remounted.querySelector(".change-load-more__error")).toBeNull();
  const retry = [...remounted.querySelectorAll<HTMLButtonElement>(".change-column-feedback button")]
    .find(node => node.textContent === t.changePageRetry)!;
  expect(retry).toBeDefined();
  flushSync(() => retry.click());
  for (const cursor of [null, "done-page-2", "done-page-3"]) {
    await vi.waitFor(() => expect(reads.map(read => read.query.cursor)).toEqual([cursor]));
    const read = reads.shift()!;
    read.resolve(cursor
      ? appendedPage(read.query, "Done", cursor === "done-page-2" ? "-2" : "-3")
      : pageFor(read.query, false));
  }
  await vi.waitFor(() => expect(remounted.querySelector(".change-column-feedback")).toBeNull());
  expect(remounted.querySelectorAll(".board-card__title").length).toBe(3);
});

test("the existing Board event channel applies a WorkRound status with no follow-up IPC", async () => {
  const query: ChangeListQuery = { stage: "Running", limit: 20 };
  const key = changeQueryKey(query);
  const initial = pageFor(query, false);
  const card = initial.items[0]!;
  const commands: string[] = [];
  mockIPC(command => {
    commands.push(command);
    if (command === "query_changes") return initial;
    if (command === "get_change_summary_sync_revisions") return [{ projectId: "P", revision: 0 }];
    throw new Error(`Unexpected Board IPC: ${command}`);
  }, { shouldMockEvents: true });
  const owner = createProjectStore("P");
  const cache = new ChangeQueryRequests(queryChanges, () => owner, subscribeBoardSummaries, undefined,
    getChangeQueryMatches, queryChangeCounts, readChangeSummaries, readBoardSummaryRevisions);
  hooks.cache = cache;
  const release = cache.retain(owner, key, { identity: key, query }, noop);
  try {
    await cache.read("P", query, 0);
    commands.length = 0;
    await emit("sdable-change-summaries-changed", {
      projectId: "P", changeId: card.change.id, revision: 1,
      workRound: { changeRevision: card.change.revision, status: { playing: true, working: true, awaitingHuman: false } },
    });
    await expect.poll(() => owner.store.getState().queryPages[key]?.page?.items[0]?.workRound?.working).toBe(true);
    expect(commands).toEqual([]);
  } finally { release(); }
});


test("Board keeps the attention style while working and opens the exact blocker", async () => {
  await mount("current");
  const open = vi.fn();
  await renderBoard("current", range, open);
  const pendingBlockers = { count: 2, firstId: "blocker:first", firstTitle: "请确认下一轮执行时应如何处理旧配置与新配置之间的兼容性，以及默认值应当采用哪个版本", workerSessionId: "worker:1" };
  for (const read of reads.splice(0)) {
    const page = pageFor(read.query, false);
    if (read.query.stage === "Running") {
      page.items[0]!.workRound = { playing: true, working: true, awaitingHuman: true, pendingBlockers };
    }
    read.resolve(page);
  }
  const entry = () => container!.querySelector<HTMLButtonElement>(".board-card__blocker-entry");
  await vi.waitFor(() => expect(entry()?.textContent).toBe(`2 项待处理${t.changeTaskStillRunning}${pendingBlockers.firstTitle}去答复 →`));
  expect(entry()?.querySelector(".change-activity--running")).not.toBeNull();
  expect(entry()?.querySelector(".board-card__question")?.textContent).toBe(pendingBlockers.firstTitle);
  expect(entry()?.title).toBe(pendingBlockers.firstTitle);
  expect(entry()?.querySelector("[role=img]")?.getAttribute("aria-label")).toBe(t.workRoundBlockerPending);
  expect(entry()?.closest("[data-blocker-attention]")).not.toBeNull();
  entry()!.click();
  expect(openChange).not.toHaveBeenCalled();
  expect(open).toHaveBeenCalledExactlyOnceWith("card-Running", pendingBlockers);
  hooks.cache!.invalidate("P", "card-Running", 1);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  const refresh = reads.shift()!;
  const result = pageFor(refresh.query, true);
  result.items[0]!.workRound = { playing: false, working: false, awaitingHuman: true, pendingBlockers };
  refresh.resolve(result);
  await vi.waitFor(() => expect(entry()?.textContent).toBe(`2 项待处理${pendingBlockers.firstTitle}去答复 →`));
  expect(entry()?.querySelector(".change-activity--running")).toBeNull();
});
