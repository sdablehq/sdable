import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { Tooltip } from "@base-ui/react/tooltip";
import { ChangeQueryRequests, changeQueryKey } from "../../actions/changeQueryRequests";
import { readBoardSummaryRevisions, subscribeBoardSummaries } from "../../actions/boardSummarySubscriptions";
import { getChangeQueryMatches, queryChangeCounts, queryChanges, readChangeSummaries } from "../../lib/desktop";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { blockedAction } from "../../lib/errors";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import type { BoardChange, ChangeStage } from "../../types/change";
import type { PendingWorkRoundBlockers } from "../../types/projection";
import { draftApproveAndRunEligible } from "./draftStartEligibility";
import { AcceptInteractionProvider } from "./AcceptInteraction";
import { ChangeBoard, type ChangeBoardView } from "./ChangeBoard";
import "../../styles/app.scss";
import "./board-query.scss";

const hooks = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owner: null as ReturnType<typeof createProjectStore> | null }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(hooks.cache!, key).bind(hooks.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => hooks.owner }));

let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  hooks.cache?.releaseProject("P");

  clearMocks();
  vi.unstubAllGlobals();

  container = undefined;
});
const t = locales["zh-CN"];
const noop = () => {};
const range = { start: "2026-10-01T00:00", end: "2026-10-31T23:59" };
const relativeRange = { start: "now-7d", end: "now" };
const reading = t.boardColumnReading;
const updating = t.boardColumnUpdating;
const stale = t.changePageStale;

type Read = { query: ChangeListQuery; resolve: (page: ChangeQueryPage) => void; reject: (error: unknown) => void };
const reads: Read[] = [];

function stateFor(stage: ChangeStage) {
  return stage === "Cancelled" ? { stage: "cancelled" as const }
    : stage === "Done" ? { stage: "done" as const }
    : stage === "Ready" ? { stage: "ready" as const, acceptance: { kind: "awaitingHuman" as const } }
    : stage === "Running" ? { stage: "running" as const, activity: { kind: "idle" as const }, attention: null, notices: [] }
    : { stage: "draft" as const, activity: "editable" as const };
}

function pageFor(query: ChangeListQuery, changed: boolean): ChangeQueryPage {
  const stage = query.stage ?? "Draft";
  return {
    items: [{ ...changeRuntimeFixture({ state: stateFor(stage) }),
      change: { ...changeFixture({ projectId: "P", id: `card-${stage}`, title: `${changed ? "Updated" : "Existing"} ${stage}`, stage }), hasDescription: true } }],
    matchedCount: changed ? 4 : 3, totalCount: changed ? 6 : 5, nextCursor: null, version: changed ? "v2" : "v1",
  };
}

function installCache() {
  hooks.cache = new ChangeQueryRequests(async (_project, query) => new Promise<ChangeQueryPage>((resolve, reject) => {
    reads.push({ query, resolve, reject });
  }), () => hooks.owner!);
  reads.length = 0;
}

let workspace: ReturnType<typeof createWorkspaceStore> | undefined;

async function renderBoard(view: ChangeBoardView, boardRange: typeof range, onOpenBlocker?: (changeId: string, blocker: PendingWorkRoundBlockers) => void, isDraftRunnable: (change: BoardChange) => boolean = () => false) {
  await renderReact(<WorkspaceStoreContext.Provider value={workspace!}>
    <Tooltip.Provider>
      <AcceptInteractionProvider t={t} desktop={false} projectId="P" operations={{}} executionFor={() => null}
        begin={() => true} finish={noop} dispatch={async () => {}}>
        <ChangeBoard view={view} projectId="P" range={boardRange} refreshRevision={0} selectedChangeId={null} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={isDraftRunnable} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}}
        onPrepareAccept={noop} onOpenChange={noop} onOpenBlocker={onOpenBlocker} changeStageLabel={stage => stage} t={t} />
      </AcceptInteractionProvider>
    </Tooltip.Provider>
  </WorkspaceStoreContext.Provider>, { container: container! });
}

async function mount(view: ChangeBoardView, boardRange: typeof range = range, isDraftRunnable?: (change: BoardChange) => boolean, emptyInitiatives: { initiativeId: string; number: number; title: string }[] = []) {
  vi.stubGlobal("IntersectionObserver", undefined);
  hooks.owner = createProjectStore("P");
  installCache();
  mockIPC(async (command, payload) => {
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "read_empty_initiatives") return emptyInitiatives;
    if (command === "get_orchestration") return {
      snapshot: { configuration: { projectId: String((payload as { projectId?: string }).projectId), revision: 0,
        workLimit: 2, blockedLimit: 2, authorization: null },
      tasks: [], requests: [], markers: [], backpressure: false }, paused: true, failure: null, merged: [],
    };
    if (command === "get_projection_invalidation_revision") return 0;
    throw new Error(`Unexpected card IPC: ${command}`);
  }, { shouldMockEvents: true });
  workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "1100px";

  await renderBoard(view, boardRange, undefined, isDraftRunnable);
  const columns = view === "cancelled" ? 1 : 4;
  await vi.waitFor(() => expect(reads.length).toBe(columns));
  return columns;
}

async function settleRun(changed: boolean) {
  const batch = reads.splice(0, reads.length);
  expect(batch.length).toBeGreaterThan(0);
  for (const read of batch) read.resolve(pageFor(read.query, changed));
  await vi.waitFor(() => expect(reads.length).toBe(0));
}

function headerLabels() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column__header .tooltip-icon")].map(node => node.getAttribute("aria-label"));
}

function counts() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column__count")].map(node => node.textContent);
}

function measure() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column")].map(column => {
    const header = column.querySelector<HTMLElement>(".board-column__header")!.getBoundingClientRect();
    const cards = column.querySelector<HTMLElement>(".board-column__cards, .board-cancelled-grid")!.getBoundingClientRect();
    const slot = column.querySelector<HTMLElement>(".board-column__status-slot")!.getBoundingClientRect();
    return { headerHeight: header.height, cardsOffset: cards.top - header.bottom, statusSlotWidth: slot.width };
  });
}

test("Draft 卡片按生产资格置灰启动并说明缺少或需更新方案", async () => {
  await mount("current", range, draftApproveAndRunEligible);
  await vi.waitFor(() => expect(headerLabels()).toEqual(Array(4).fill(reading)));
  await settleRun(false);
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const start = () => [...container!.querySelectorAll<HTMLButtonElement>(".board-card__actions button")].find(button => button.title === t.draftStartNeedsPlan);
  await vi.waitFor(() => expect(start()).toBeTruthy());
  expect(start()!.disabled).toBe(true);
});

for (const view of ["current", "cancelled"] as const) {
  test(`${view}: loading and stale states live in the column header without moving the cards`, async () => {
    const columns = await mount(view);
    const countedColumns = view === "cancelled" ? 1 : columns - 1;

    expect(counts()).toEqual(Array(countedColumns).fill("—"));
    await vi.waitFor(() => expect(headerLabels()).toEqual(Array(columns).fill(reading)));
    const trigger = container!.querySelector<HTMLElement>(".board-column__header .tooltip-icon")!;
    trigger.focus();
    await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup")?.textContent).toBe(reading));
    trigger.blur();
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);

    await settleRun(false);
    await vi.waitFor(() => expect(headerLabels()).toEqual([]));
    expect(counts()).toEqual(Array(countedColumns).fill("3 / 5"));
    expect(container!.querySelectorAll(".change-column-feedback").length).toBe(0);
    const baseline = measure();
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
  await vi.waitFor(() => expect(entry()?.textContent).toBe(`2 项待处理${t.changeTaskStillRunning}`));
  expect(entry()?.title).toBe(pendingBlockers.firstTitle);
  expect(entry()?.querySelector("[role=img]")?.getAttribute("aria-label")).toBe(pendingBlockers.firstTitle);
  expect(entry()?.closest("[data-blocker-attention]")).not.toBeNull();
  entry()!.click();
  expect(open).toHaveBeenCalledExactlyOnceWith("card-Running", pendingBlockers);
});

test("筛选或阶段分散时按连续可见分段显示同一专项短号", async () => {
  await mount("current");
  container!.style.width = "420px";
  const initiative = { initiativeId: "initiative:alpha", number: 12 };
  for (const read of reads.splice(0, reads.length)) {
    const original = pageFor(read.query, false);
    const card = original.items[0]!;
    const make = (id: string, grouped: boolean) => ({
      ...card, change: { ...card.change, id, title: id }, ...(grouped ? { initiative } : {}),
    });
    read.resolve({
      ...original,
      nextCursor: read.query.stage === "Draft" ? "draft-next" : null,
      items: read.query.stage === "Draft" ? [make("A", true), make("B", true), make("C", false), make("D", true)]
        : read.query.stage === "Running" ? [make("E", true)] : original.items,
    });
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const draft = container!.querySelector(".board-column--draft")!;
  const running = container!.querySelector(".board-column--running")!;
  expect([...draft.querySelectorAll(".board-card__title")].map(title => title.textContent)).toEqual(["A", "B", "C", "D"]);
  expect([...draft.querySelectorAll(".board-initiative-card__open")].map(button => button.textContent)).toEqual(["查看专项 #12", "查看专项 #12"]);
  expect(running.querySelector(".board-initiative-card__open")?.textContent).toBe("查看专项 #12");
  expect(draft.querySelectorAll(".board-initiative-card[data-last]")).toHaveLength(2);
  const readInitiative = vi.fn((_payload: unknown) => ({
    initiativeId: initiative.initiativeId, title: "完整专项", description: "", status: "Active",
    members: ["A", "B", "D", "E"].map(id => ({ changeId: id, title: id, dependsOn: [], stage: id === "E" ? "Running" : "Draft" })),
    source: { initiativePlanId: initiative.initiativeId, versionId: "v", fingerprint: "fp" }, versions: [], mappings: [],
  }));
  flushSync(() => draft.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  const read = reads.shift()!;
  expect(read.query.cursor).toBe("draft-next");
  const page = pageFor(read.query, false);
  const next = page.items[0]!;
  read.resolve({ ...page, items: [{ ...next, initiative, change: { ...next.change, id: "F", title: "F" } }] });
  await vi.waitFor(() => expect(draft.querySelectorAll(".board-initiative-card__open")).toHaveLength(3));
  expect([...draft.querySelectorAll(".board-card__title")].map(title => title.textContent)).toEqual(["A", "B", "C", "D", "F"]);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return readInitiative(payload);
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  }, { shouldMockEvents: true });
  const entry = draft.querySelector<HTMLButtonElement>(".board-initiative-card__open")!;
  entry.focus();
  await userEvent.keyboard("{Enter}");
  await vi.waitFor(() => expect(document.querySelector("dialog .initiative-canvas")?.textContent).toContain("E"));
  expect(readInitiative).toHaveBeenCalledWith({ projectId: "P", initiativeId: initiative.initiativeId });
});

function dragStart(target: HTMLElement) {
  const dataTransfer = new DataTransfer();
  target.dispatchEvent(new DragEvent("dragstart", { bubbles: true, cancelable: true, dataTransfer }));
  return dataTransfer;
}

test("Draft 列按短号显示零成员专项矮框，确认后按完整基准纳入", async () => {
  await mount("current", range, undefined, [
    { initiativeId: "initiative:b", number: 12, title: "专项 B" },
    { initiativeId: "initiative:a", number: 3, title: "专项 A" },
  ]);
  await settleRun(false);
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect([...draft.querySelectorAll(".board-empty-initiative")].map(frame => frame.textContent))
    .toEqual(["#3专项 A", "#12专项 B"]));
  const record = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: true,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [], versions: [], currentVersion: null, mappings: [],
  };
  const update = vi.fn((_payload: unknown) => record);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return record;
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const frame = draft.querySelector<HTMLElement>(".board-empty-initiative")!;
  const draftCards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(draftCards.getAttribute("data-initiative-drag")).toBe("include"));
  frame.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  await vi.waitFor(() => expect(frame.getAttribute("data-drop-target")).toBe("true"));
  frame.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  const dialog = page.getByRole("dialog", { name: "纳入专项" });
  await expect.element(dialog.getByText("Existing Draft → 专项 A")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "取消" }));
  expect(update).not.toHaveBeenCalled();
  frame.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "纳入专项" }).getByRole("button", { name: "纳入专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update).toHaveBeenCalledWith(expect.objectContaining({
    initiativeId: "initiative:a",
    members: [{ changeId: "card-Draft", dependsOn: [] }],
    basis: { title: "专项 A", description: "目标", members: [], memberStages: {} },
  }));
});

test("移出成员同时清理相连依赖，依据变化时展示当前事实并重新确认", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3 }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const original = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: true,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: "Draft" },
    ], versions: [], currentVersion: null, mappings: [],
  };
  const current = { ...original, members: [
    { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
    { changeId: "other", title: "Other", dependsOn: [], stage: "Draft" },
  ] };
  const readsDone: unknown[] = [];
  const update = vi.fn((_payload: unknown) => {
    if (update.mock.calls.length === 1) throw blockedAction(1, "initiative changed");
    return original;
  });
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") { readsDone.push(command); return readsDone.length === 1 ? original : current; }
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  await vi.waitFor(() => expect(cards.getAttribute("data-drop-target")).toBe("true"));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  const dialog = page.getByRole("dialog", { name: "移出专项" });
  await expect.element(dialog.getByText("Member → 专项 A")).toBeVisible();
  await expect.element(dialog.getByText("移出后将解除该 Change 的相连依赖。")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "移出专项" }));
  await expect.element(dialog.getByText("确认依据已变化", { exact: false })).toBeVisible();
  await expect.element(dialog.getByText("Other")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "移出专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(2));
  expect(update.mock.calls[1]?.[0]).toMatchObject({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
    basis: { members: [{ changeId: "member", dependsOn: [] }, { changeId: "other", dependsOn: [] }] },
  });
});

test("移出最后一个未完成成员时追加完成确认，取消保留原图", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3 }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const record = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: false,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: "Done" },
    ], versions: [], currentVersion: null, mappings: [],
  };
  const update = vi.fn((_payload: unknown) => record);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return record;
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  const completion = page.getByRole("dialog", { name: "移除并完成专项" });
  await expect.element(completion.getByText("「专项 A」将解除活动归属并转为已完成", { exact: false })).toBeVisible();
  expect(update).not.toHaveBeenCalled();
  await userEvent.click(completion.getByRole("button", { name: "取消" }));
  await expect.element(completion).not.toBeInTheDocument();
  expect(update).not.toHaveBeenCalled();

  const again = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: again }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: again }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  await userEvent.click(page.getByRole("dialog", { name: "移除并完成专项" }).getByRole("button", { name: "移除并完成专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update).toHaveBeenCalledWith(expect.objectContaining({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
  }));
});

test("成员在拖放与确认之间完成时仍要求完成确认且不提交", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3 }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const record = (otherStage: "Draft" | "Done") => ({
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: false,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: otherStage },
    ], versions: [], currentVersion: null, mappings: [],
  });
  let readCount = 0;
  const update = vi.fn((_payload: unknown) => record("Done"));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") {
      readCount++;
      return record(readCount === 1 ? "Draft" : "Done");
    }
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  const completion = page.getByRole("dialog", { name: "移除并完成专项" });
  await expect.element(completion).toBeVisible();
  expect(update).not.toHaveBeenCalled();
  await userEvent.click(completion.getByRole("button", { name: "移除并完成专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update.mock.calls[0]?.[0]).toMatchObject({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
    basis: { memberStages: { member: "Draft", other: "Done" } },
  });
});
