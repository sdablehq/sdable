import { assert, beforeEach } from "vitest";
import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";

import { afterEach, onTestFinished, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore, type ProjectStore } from "../../../state/project/projectStore";
import { changeFixture } from "../../../../../../quality/fixtures/data/domain-data";
import type { HistoryCursor, HistoryEvent, HistoryMemberTarget, HistoryNodeCursor, HistoryNodePage, HistoryPage, HistoryTimelineNode } from "../../../types/history";
import { AppResponseError } from "../../../lib/errors";
import { useHistoryReading } from "./useHistoryReading";
import { getProjectionSignal } from "../../../actions/subscriptions";
import { setProjectionExitPaused } from "../../../actions/readAdmission";

const hooks = vi.hoisted(() => ({
  projects: new Map<string, ProjectStore>(),
}));
vi.mock("../../../state/project/useProjectStore", () => ({ useProjectScope: (id: string) => hooks.projects.get(id) }));
vi.mock("./useHistoryScrollAnchor", () => ({ useHistoryScrollAnchor: () => () => {} }));

let endHostReads: () => void;
let hostClosed: Promise<null>;
beforeEach(() => {
  localStorage.setItem("sdable.locale", "zh-CN");
  hostClosed = new Promise<null>(resolve => { endHostReads = () => resolve(null); });
});
afterEach(async () => {
  endHostReads();
  await cleanup();
  setProjectionExitPaused(false);
  hooks.projects.clear();
  clearMocks();
  vi.unstubAllGlobals();
});
const mockHistoryIPC = (handle: Parameters<typeof mockIPC>[0]) => mockIPC((command, args) =>
  command === "get_projection_invalidation_revision" ? getProjectionSignal().revision : Promise.race([handle(command, args), hostClosed]),
  { shouldMockEvents: true },
);
const change = changeFixture({ id: "change", projectId: "project", stage: "Running" });

function consumer(project: ProjectStore, target = change, root: HTMLElement | null = null) {
  hooks.projects.set(project.projectId, project);
  const scrollRoot = { current: root };
  const read = ({ selected, active }: { selected: typeof target; active: boolean }) => useHistoryReading(selected, active, scrollRoot);
  let view: RenderHookResult<ReturnType<typeof read>, Parameters<typeof read>[0]> | undefined;
  let act!: RenderHookResult<unknown, unknown>["act"];
  return {
    act(callback: () => unknown) { return act(callback); },
    async release() { await view?.unmount(); view = undefined; },
    async render(selected = target, active = true) {
      if (view) await view.rerender({ selected, active });
      else view = await renderHook(props => read(props!), { initialProps: { selected, active } });
      act = view.act;
      return view.result.current;
    },
  };
}

function node(id: string, sequence: number): HistoryTimelineNode {
  return { id, anchorEventId: `event:${id}`, firstSequence: sequence, orderSequence: sequence, orderSlot: 0,
    display: "main", lane: "system", actor: null, timeKind: "instant", endRecorded: true, endAtMs: 1,
    durationMs: null, result: "succeeded", fragment: false, memberCount: 1, stepCount: 0, summariesTruncated: false,
    title: { zhCN: id, enUS: id }, summaries: [], content: { kind: "event", eventKind: "observed" } };
}
function page(items: HistoryTimelineNode[], nextCursor: HistoryNodeCursor | null): HistoryNodePage {
  return { projectId: "project", changeId: "change", historyVersion: 1, completeFromSequence: 1,
    hasEarlierGap: false, observedLastSequence: 2, hasRawEvents: true, currentRevision: change.revision,
    currentDefinitionRevision: null, currentCandidateBasis: null, items, nextCursor, endCursor: nextCursor };
}

test("共享分页失败后发起者卸载，剩余消费者以原cursor重试并共享事实，不发业务命令", async () => {
  const project = createProjectStore("project");
  const calls: { command: string; args: unknown }[] = [];
  const requests: { resolve: (value: HistoryNodePage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC((command, args) => {
    calls.push({ command, args });
    assert.equal(command, "get_change_history_nodes", "Only Host history reads are allowed");
    return new Promise<HistoryNodePage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  const first = consumer(project), second = consumer(project);
  await first.render(); (await second.render());
  assert.equal(calls.length, 1, "Two visible consumers share the initial read");
  const cursor: HistoryNodeCursor = { projectId: "project", changeId: "change", historyVersion: 1, orderSequence: 1, orderSlot: 0, nodeId: "first" };
  requests[0]!.resolve(page([node("first", 1)], cursor)); await second.act(() => {});
  assert.equal((await first.render()).main.items, (await second.render()).main.items);
  const failed = (await first.render()).mainPage(cursor);
  const coalesced = (await second.render()).mainPage(cursor);
  assert.equal(calls.length, 2, "The same in-flight page is shared");
  const reason = new Error("History page read failed");
  requests[1]!.reject(reason); await failed; await coalesced;
  const reported = (await first.render()).main.error;
  assert.ok(reported instanceof AppResponseError);
  assert.equal(reported.data?.technicalDetail, reason.message);
  assert.equal((await second.render()).main.error, reported);
  assert.deepEqual((await second.render()).main.items.map(item => item.id), ["first"]);
  await first.release();
  assert.ok((await second.render()).main.retry);
  (await second.render()).main.retry!(); await second.act(() => {});
  assert.equal(calls.length, 3, "Retry remains executable after its original consumer unmounts");
  assert.deepEqual(calls[2], calls[1], "Retry keeps the original Project, Change, cursor and limit");
  requests[2]!.resolve(page([node("second", 2)], null)); await second.act(() => {});
  const restored = (await second.render());
  assert.equal(restored.main.error, null);
  assert.equal(restored.main.pending, false);
  assert.deepEqual(restored.main.items.map(item => item.id), ["first", "second"]);
  const third = consumer(project);
  assert.equal((await third.render()).main.items, restored.main.items);
  assert.equal(calls.length, 3, "Reading shared recovered facts does not replay any command");
  await second.release(); await third.release();
  assert.equal(project.canRelease(), true);
  assert.deepEqual(project.store.getState().history, {});
});

function notify(projectId = "project") {
  return emit("sdable-projection-invalidated", {
    revision: getProjectionSignal().revision + 1, domain: "change", projectId, resourceId: "change",
  });
}

type Mode = "timeline" | "raw";
type AnyPage = HistoryNodePage | HistoryPage;
const modes: Mode[] = ["timeline", "raw"];
const historyCommand = (mode: Mode) => mode === "timeline" ? "get_change_history_nodes" : "get_change_history";
const selectedSlot = (reading: ReturnType<typeof useHistoryReading>, mode: Mode) => mode === "timeline" ? reading.main : reading.raw;
async function start(reader: ReturnType<typeof consumer>, mode: Mode, target = change) {
  (await reader.render(target, false)).setMode(mode);
  return (await reader.render(target));
}
function resultPage(mode: Mode, id: string, historyVersion = 1, target = change): AnyPage {
  const metadata = { ...page([], null), nextCursor: null, endCursor: null, projectId: target.projectId, changeId: target.id, historyVersion };
  return mode === "timeline" ? { ...metadata, items: [node(id, 1)] }
    : { ...metadata, items: [{ eventId: id, projectId: target.projectId, changeId: target.id, sequence: 1,
      kind: "observed", schemaVersion: 1, source: { kind: "observed" }, occurredAtMs: 1, recordedAtMs: 1 }] };
}

test.each(modes)("首次%s读取失败后，新投影通知恢复读取；恢复再次失败不会忙重试", async mode => {
  const project = createProjectStore("project"), reader = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(reader, mode);
  requests[0]!.reject(new Error("Initial history unavailable")); await reader.act(() => {});
  const error = selectedSlot((await reader.render()), mode).error;
  assert.ok(error instanceof AppResponseError);
  for (let count = 0; count < 3; count++) { await reader.render(); await reader.act(() => {}); }
  assert.equal(requests.length, 1, "No new update means no automatic retry");
  assert.equal(selectedSlot((await reader.render()), mode).error, error, "The original error identity is retained");
  await notify("other-project"); await reader.render(); await reader.act(() => {});
  assert.equal(requests.length, 1, "Another Project cannot recover this scope");
  await notify(); await reader.act(() => {});
  assert.equal(requests.length, 2, "A new same-scope update retries the failed initial read");
  requests[1]!.reject(new Error("Recovery still unavailable")); await reader.act(() => {});
  for (let count = 0; count < 3; count++) { await reader.render(); await reader.act(() => {}); }
  assert.equal(requests.length, 2, "A failed recovery consumes the update only once");
  await notify(); await reader.act(() => {});
  const recovered = resultPage(mode, "restored");
  requests[2]!.resolve(recovered); await reader.act(() => {});
  const restored = selectedSlot((await reader.render()), mode);
  assert.equal(restored.error, null);
  assert.equal(restored.loaded, true);
  assert.deepEqual(restored.items, recovered.items);
});

test.each(modes)("%s读取中多次更新合并为一次失败后对账，离开页面不重放", async mode => {
  const project = createProjectStore("project"), reader = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(reader, mode);
  await notify(); await notify(); await notify();
  assert.equal(requests.length, 1, "Updates do not overlap the pending initial read");
  requests[0]!.reject(new Error("Initial read failed after updates")); await reader.act(() => {});
  await reader.render(); await reader.act(() => {});
  assert.equal(requests.length, 2, "The pending updates cause one reconciliation after failure");
  const recovered = resultPage(mode, "reconciled");
  requests[1]!.resolve(recovered); await reader.act(() => {});
  for (let count = 0; count < 3; count++) { await reader.render(); await reader.act(() => {}); }
  assert.equal(requests.length, 2, "Consumed updates are not replayed after success");
  assert.deepEqual(selectedSlot((await reader.render()), mode).items, recovered.items);
  await reader.release();
  await notify(); await reader.act(() => {});
  assert.equal(requests.length, 2);
  assert.deepEqual(project.store.getState().history, {});
  assert.equal(project.canRelease(), true);
});

test.each(modes)("%s显式重试保留原cursor；新历史版本丢弃旧分页并从头读取", async mode => {
  const project = createProjectStore("project"), reader = consumer(project);
  const calls: unknown[] = [];
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC((command, args) => {
    assert.equal(command, historyCommand(mode)); calls.push(args);
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(reader, mode);
  const oldPage = resultPage(mode, "old");
  requests[0]!.resolve(oldPage); await reader.act(() => {});
  const cursor: HistoryCursor = { projectId: "project", changeId: "change", historyVersion: 1, afterSequence: 1 };
  const nodeCursor: HistoryNodeCursor = { projectId: "project", changeId: "change", historyVersion: 1, orderSequence: 1, orderSlot: 0, nodeId: "old" };
  const reading = (await reader.render());
  const failed = mode === "timeline" ? reading.mainPage(nodeCursor) : reading.rawPage(cursor);
  requests[1]!.reject(new Error("Page read failed")); await failed;
  assert.deepEqual(selectedSlot((await reader.render()), mode).items, oldPage.items, "Failure preserves loaded facts");
  selectedSlot((await reader.render()), mode).retry!(); await reader.act(() => {});
  assert.deepEqual(calls[2], calls[1], "Retry keeps the Project, Change, version and original cursor");
  const epoch = (await reader.render()).epoch;
  requests[2]!.resolve(resultPage(mode, "must-not-merge", 2)); await reader.act(() => {});
  assert.equal(requests.length, 4, "A version change restarts the selected page once");
  assert.deepEqual(calls[3], calls[0], "A changed version restarts without the obsolete cursor");
  assert.equal((await reader.render()).epoch, epoch + 1);
  assert.deepEqual(selectedSlot((await reader.render()), mode).items, []);
  const latest = resultPage(mode, "new", 2);
  requests[3]!.resolve(latest); await reader.act(() => {});
  const restored = (await reader.render());
  assert.equal(restored.metadata?.historyVersion, 2);
  assert.deepEqual(selectedSlot(restored, mode).items, latest.items);
  assert.equal(selectedSlot(restored, mode).error, null);
});

test.each(modes)("%s恢复迟到结果不替换新Change，错误身份保留错误并允许原请求重试", async mode => {
  const project = createProjectStore("project"), reader = consumer(project);
  const other = changeFixture({ ...change, id: "other-change" });
  const calls: unknown[] = [];
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC((command, args) => {
    assert.equal(command, historyCommand(mode)); calls.push(args);
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(reader, mode);
  requests[0]!.reject(new Error("Initial read failed")); await reader.act(() => {});
  await reader.render(); await notify(); await reader.act(() => {});
  assert.equal(requests.length, 2);
  await reader.render(other);
  assert.equal(requests.length, 3, "The new Change has its own initial read");
  requests[1]!.resolve(resultPage(mode, "old-scope")); await reader.act(() => {});
  assert.deepEqual(selectedSlot((await reader.render(other)), mode).items, [], "A late recovery cannot publish into the selected Change");
  assert.equal(selectedSlot((await reader.render(other)), mode).pending, true);
  assert.equal(project.store.getState().history[change.id], undefined, "The released original scope is reclaimed after settlement");
  requests[2]!.resolve(resultPage(mode, "wrong-scope")); await reader.act(() => {});
  const rejected = selectedSlot((await reader.render(other)), mode);
  assert.ok(rejected.error instanceof Error);
  assert.equal(rejected.error.message, "History response belongs to another Change");
  assert.deepEqual(rejected.items, []);
  rejected.retry!(); await reader.act(() => {});
  assert.deepEqual(calls[3], calls[2], "Explicit retry remains bound to the failed Change and original query");
  const recovered = resultPage(mode, "correct-scope", 1, other);
  requests[3]!.resolve(recovered); await reader.act(() => {});
  assert.deepEqual(selectedSlot((await reader.render(other)), mode).items, recovered.items);
  assert.equal(selectedSlot((await reader.render(other)), mode).error, null);
});

const navigationCases = modes.flatMap(mode => ["success", "failure"].map(outcome => ({ mode, outcome })));
test.each(navigationCases)("$mode / $outcome 跨卸载重入保留已到达通知，结算后只对账一次", async ({ mode, outcome }) => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    if (command === "get_change_history_nodes_by_id") return page([], null);
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode);
  await notify(); await notify();
  await first.release();
  const replacement = consumer(project);
  await start(replacement, mode);
  assert.equal(requests.length, 1, "Reentry shares the original physical request");
  if (outcome === "success") requests[0]!.resolve(resultPage(mode, "initial"));
  else requests[0]!.reject(new Error("Original request failed after navigation"));
  await replacement.act(() => {}); await replacement.render(); await replacement.act(() => {});
  assert.equal(requests.length, 2, "The shared owner retains invalidation after the original consumer leaves");
  requests[1]!.resolve(resultPage(mode, "reconciled")); await replacement.act(() => {});
  for (let count = 0; count < 3; count++) { await replacement.render(); await replacement.act(() => {}); }
  assert.equal(requests.length, 2, "The old notifications are consumed only once");
  assert.equal(selectedSlot((await replacement.render()), mode).error, null);
  assert.ok(selectedSlot((await replacement.render()), mode).items.some(item => "id" in item ? item.id === "reconciled" : item.eventId === "reconciled"));
});

test.each(modes)("%s卸载间隙收到更新且仍在途，重入后保留对账", async mode => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode); await first.release();
  assert.equal(project.canRelease(), false, "The physical request retains its Project");
  await notify();
  const replacement = consumer(project);
  await start(replacement, mode);
  assert.equal(requests.length, 1);
  requests[0]!.reject(new Error("Read failed after a gap update")); await replacement.act(() => {});
  await replacement.render(); await replacement.act(() => {});
  assert.equal(requests.length, 2, "The owner observes updates while only its physical request remains");
  requests[1]!.resolve(resultPage(mode, "gap-recovered")); await replacement.act(() => {});
  assert.equal(selectedSlot((await replacement.render()), mode).error, null);
});

test.each(modes)("%s重入的较新Change revision使原在途读取失效，不靠重复通知", async mode => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode); await first.release();
  const updated = changeFixture({ ...change, revision: change.revision + 1 });
  const replacement = consumer(project, updated);
  await start(replacement, mode, updated);
  assert.equal(requests.length, 1);
  requests[0]!.reject(new Error("Original revision read failed")); await replacement.act(() => {});
  await replacement.render(updated); await replacement.act(() => {});
  assert.equal(requests.length, 2, "A new consumer compares its revision to the retained owner basis");
  requests[1]!.resolve(resultPage(mode, "new-revision", 1, updated)); await replacement.act(() => {});
  assert.equal(selectedSlot((await replacement.render(updated)), mode).error, null);
  await replacement.render(change); await replacement.act(() => {});
  assert.equal(requests.length, 2, "An older consumer revision cannot lower the owner basis or invalidate again");
});

test.each(navigationCases)("$mode / $outcome 无新通知且revision未变，重入只共享原读取", async ({ mode, outcome }) => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode); await first.release();
  const replacement = consumer(project);
  await start(replacement, mode);
  if (outcome === "success") requests[0]!.resolve(resultPage(mode, "original"));
  else requests[0]!.reject(new Error("Failure without new information"));
  await replacement.act(() => {});
  const settledError = selectedSlot((await replacement.render()), mode).error;
  for (let count = 0; count < 3; count++) { await replacement.render(); await replacement.act(() => {}); }
  assert.equal(requests.length, 1, "Reentry and settlement alone do not authorize a second read");
  assert.equal(selectedSlot((await replacement.render()), mode).error, settledError);
  if (outcome === "failure") assert.ok(settledError instanceof AppResponseError);
});

test.each(navigationCases)("$mode / $outcome 无人消费时记录间隙通知，结算只释放；再次进入才补读", async ({ mode, outcome }) => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode); await first.release();

  await notify(); await first.act(() => {});
  if (outcome === "success") requests[0]!.resolve(resultPage(mode, "departed"));
  else requests[0]!.reject(new Error("Departed read failed"));
  await first.act(() => {});
  assert.equal(requests.length, 1, "A dirty owner with no consumer cannot schedule another read");


  assert.equal(project.canRelease(), true);
  assert.deepEqual(project.store.getState().history, {});
  const replacement = consumer(project);
  await start(replacement, mode);
  assert.equal(requests.length, 2, "A reclaimed scope reads facts again only when consumed");
  requests[1]!.resolve(resultPage(mode, "reentered")); await replacement.act(() => {});
  assert.equal(selectedSlot((await replacement.render()), mode).error, null);
});

test("多消费者共享一次通知，timeline与raw独立保留失效且不忙重试", async () => {
  const project = createProjectStore("project");
  const first = consumer(project), rawReader = consumer(project), timelineReader = consumer(project);
  const requests = { timeline: [] as { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[],
    raw: [] as { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] };
  mockHistoryIPC(command => {
    const mode = command === historyCommand("timeline") ? "timeline" : "raw";
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>((resolve, reject) => requests[mode].push({ resolve, reject }));
  });
  await start(first, "timeline"); await start(rawReader, "raw"); await start(timelineReader, "timeline");
  assert.equal(requests.timeline.length, 1); assert.equal(requests.raw.length, 1);

  await notify(); await notify(); await first.release();
  requests.timeline[0]!.reject(new Error("Timeline initial read failed")); await timelineReader.act(() => {});
  assert.equal(requests.timeline.length, 2);
  assert.equal(requests.raw.length, 1, "Recovering timeline does not consume raw invalidation or overlap raw");
  requests.raw[0]!.reject(new Error("Raw initial read failed")); await timelineReader.act(() => {});
  assert.equal(requests.raw.length, 2);
  requests.timeline[1]!.reject(new Error("Timeline recovery failed"));
  requests.raw[1]!.resolve(resultPage("raw", "raw-restored")); await timelineReader.act(() => {});
  for (let count = 0; count < 3; count++) { await rawReader.render(); (await timelineReader.render()); await timelineReader.act(() => {}); }
  assert.equal(requests.timeline.length, 2); assert.equal(requests.raw.length, 2);
  assert.equal((await rawReader.render()).mode, "raw"); assert.equal((await timelineReader.render()).mode, "timeline");
  assert.equal((await rawReader.render()).raw.error, null);
  assert.ok((await timelineReader.render()).main.error instanceof AppResponseError);
  await rawReader.release(); await timelineReader.release();
  assert.equal(project.canRelease(), true);
});

test.each(modes)("%s原consumer离开后返回不同历史版本，由新consumer完成重置补读", async mode => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand(mode));
    return new Promise<AnyPage>(resolve => requests.push({ resolve }));
  });
  await start(first, mode);
  requests[0]!.resolve(resultPage(mode, "old")); await first.act(() => {});
  const reading = (await first.render());
  if (mode === "timeline") void reading.mainPage(); else void reading.rawPage();
  await notify(); await first.release();
  const replacement = consumer(project);
  await start(replacement, mode);
  assert.equal(requests.length, 2);
  const oldEpoch = (await replacement.render()).epoch;
  requests[1]!.resolve(resultPage(mode, "must-not-merge", 2)); await replacement.act(() => {});
  assert.equal(requests.length, 3, "The surviving consumer loads the reset history without the old closure");
  const reset = (await replacement.render());
  assert.equal(reset.epoch, oldEpoch + 1);
  assert.deepEqual(selectedSlot(reset, mode).items, []);
  requests[2]!.resolve(resultPage(mode, "new-version", 2)); await replacement.act(() => {});
  assert.deepEqual(selectedSlot((await replacement.render()), mode).items, resultPage(mode, "new-version", 2).items);
  assert.equal(requests.length, 3);
});

test("暂停准入跨导航保留dirty，恢复后仅对当前consumer发起一次补读", async () => {
  const project = createProjectStore("project"), first = consumer(project);
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC(command => {
    assert.equal(command, historyCommand("raw"));
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, "raw"); setProjectionExitPaused(true);
  await notify(); await first.release();
  const replacement = consumer(project);
  await start(replacement, "raw");
  requests[0]!.reject(new Error("Accepted read failed while paused")); await replacement.act(() => {});
  await replacement.render(); await replacement.act(() => {});
  assert.equal(requests.length, 1);
  assert.ok((await replacement.render()).raw.error instanceof AppResponseError, "Closing admission cannot hide the accepted failure");
  setProjectionExitPaused(false); await replacement.act(() => {});
  assert.equal(requests.length, 2);
  requests[1]!.resolve(resultPage("raw", "resumed")); await replacement.act(() => {});
  assert.equal((await replacement.render()).raw.error, null);
});

test.each(navigationCases)("$mode / $outcome 已加载历史的刷新中再次更新并导航，原cursor恢复不丢失", async ({ mode, outcome }) => {
  const project = createProjectStore("project"), first = consumer(project);
  const calls: unknown[] = [];
  const requests: { resolve: (value: AnyPage) => void; reject: (error: Error) => void }[] = [];
  mockHistoryIPC((command, args) => {
    if (command === "get_change_history_nodes_by_id") return page([], null);
    assert.equal(command, historyCommand(mode)); calls.push(args);
    return new Promise<AnyPage>((resolve, reject) => requests.push({ resolve, reject }));
  });
  await start(first, mode);
  const initial: AnyPage = mode === "timeline"
    ? { ...resultPage(mode, "initial") as HistoryNodePage, endCursor: { projectId: "project", changeId: "change", historyVersion: 1, orderSequence: 1, orderSlot: 0, nodeId: "initial" } }
    : { ...resultPage(mode, "initial") as HistoryPage, endCursor: { projectId: "project", changeId: "change", historyVersion: 1, afterSequence: 1 } };
  requests[0]!.resolve(initial); await first.act(() => {});
  await notify(); await first.act(() => {});
  await vi.waitFor(() => assert.equal(requests.length, 2, "The first update starts a refresh of loaded history"));
  await notify(); await first.release();
  const replacement = consumer(project);
  await start(replacement, mode);
  assert.equal(requests.length, 2, "Reentry cannot overlap the shared refresh");
  if (outcome === "success") requests[1]!.resolve(resultPage(mode, "first-refresh"));
  else requests[1]!.reject(new Error("Refresh failed after another update"));
  await replacement.act(() => {}); await replacement.render(); await replacement.act(() => {});
  assert.equal(requests.length, 3, "A second update survives settlement of the departed refresh");
  if (outcome === "failure") assert.deepEqual(calls[2], calls[1], "Failure recovery reuses the exact original cursor");
  requests[2]!.resolve(resultPage(mode, "latest")); await replacement.act(() => {});
  for (let count = 0; count < 3; count++) { await replacement.render(); await replacement.act(() => {}); }
  assert.equal(requests.length, 3);
  assert.equal(selectedSlot((await replacement.render()), mode).error, null);
});

function visibleRoot(expanded: boolean, details: boolean, execution = false): HTMLElement {
  const root = document.body.appendChild(document.createElement("div"));
  onTestFinished(() => root.remove());
  const node = root.appendChild(document.createElement("article"));
  node.dataset.nodeId = "node";
  node.textContent = "Visible history";
  if (expanded) {
    const disclosure = node.appendChild(document.createElement("button"));
    disclosure.setAttribute("aria-expanded", "true");
    disclosure.textContent = "Details";
  }
  if (details) node.appendChild(document.createElement("div")).dataset.detailId = "event:node";
  if (execution) node.appendChild(document.createElement("div")).dataset.executionId = "exec";
  return root;
}
const detailEvent = (): HistoryEvent => ({ eventId: "event:node", projectId: "project", changeId: "change", sequence: 1,
  kind: "observed", schemaVersion: 1, source: { kind: "observed" }, occurredAtMs: 1, recordedAtMs: 1,
  historyVersion: 1, data: { kind: "observed" }, applicability: "current" });
const visibleCursor: HistoryNodeCursor = { projectId: "project", changeId: "change", historyVersion: 1,
  orderSequence: 1, orderSlot: 0, nodeId: "node" };

test.each(["nodes", "steps", "members", "executionMembers", "detail"] as const)("可见历史%s失败后由新通知恢复原查询，失败不循环且跨消费者保留", async kind => {
  const project = createProjectStore("project");
  const root = visibleRoot(kind === "steps" || kind.includes("Members") || kind === "members", kind === "detail", kind === "executionMembers");
  const first = consumer(project, change, root);
  const displayed = { ...node("node", 1), stepCount: kind === "steps" ? 1 : 0 };
  if (kind === "executionMembers") displayed.content = { kind: "action", executionId: "exec", key: "approveAndRun", domain: "change", status: "completed", supersedesExecutionId: null };
  const command = kind === "nodes" ? "get_change_history_nodes_by_id" : kind === "steps" ? "get_change_history_steps"
    : kind === "detail" ? "get_change_history_detail" : "get_change_history_members";
  const memberTarget: HistoryMemberTarget = kind === "executionMembers" ? { kind: "execution", executionId: "exec" } : { kind: "node", nodeId: "node" };
  const calls: unknown[] = [];
  let failing = true;
  mockHistoryIPC((name, args) => {
    const observedTarget = (args as { query?: { target?: HistoryMemberTarget } } | undefined)?.query?.target;
    const sameTarget = name === command && (kind !== "executionMembers" || observedTarget?.kind === "execution");
    if (sameTarget) { calls.push(args); if (failing) throw new Error("Visible history read unavailable"); }
    if (name === "get_change_history_nodes") return page([displayed], visibleCursor);
    if (name === "get_change_history_nodes_by_id") return page([{ ...displayed, title: { zhCN: "restored", enUS: "restored" } }], null);
    if (name === "get_change_history_detail") return detailEvent();
    assert.ok(name === "get_change_history_steps" || name === "get_change_history_members");
    return { ...page([], null), items: [], nextCursor: null, endCursor: null };
  });
  await first.render(); await first.act(() => {});
  const view = (await first.render());
  if (kind === "nodes") { await notify(); await first.act(() => {}); }
  else if (kind === "steps") await view.stepPage("node", { projectId: "project", changeId: "change", historyVersion: 1, nodeId: "node", firstSequence: 4, stepId: "last" });
  else if (kind === "detail") await view.detail("event:node", true);
  else await view.memberPage(memberTarget, { projectId: "project", changeId: "change", historyVersion: 1, target: memberTarget, afterSequence: 4 });
  const errorOf = (value: ReturnType<typeof useHistoryReading>) => kind === "nodes" ? value.main.error : kind === "steps"
    ? value.stepSlot("node").error : kind === "detail" ? value.details["event:node"]?.error : value.memberSlot(memberTarget).error;
  assert.equal(calls.length, 1); assert.ok(errorOf((await first.render())));
  const second = consumer(project, change, root); await second.render(); await first.release();
  for (let count = 0; count < 3; count++) { await second.render(); await second.act(() => {}); }
  assert.equal(calls.length, 1, "An existing error is not an automatic retry trigger");
  await notify(); await second.act(() => {});
  assert.equal(calls.length, 2, "A new notification retries the failed visible query once");
  assert.deepEqual(calls[1], calls[0], "Recovery preserves the failed cursor and target");
  assert.ok(errorOf((await second.render())));
  await second.act(() => {}); await second.act(() => {}); assert.equal(calls.length, 2);
  failing = false; await notify(); await second.act(() => {});
  assert.equal(calls.length, 3);
  assert.equal(errorOf((await second.render())), null);
});

test("展开详情在途时新通知等待原读取结算再补读，不重复并发或丢失更新", async () => {
  const project = createProjectStore("project"), reader = consumer(project, change, visibleRoot(false, true));
  const requests: { resolve: (value: HistoryEvent) => void }[] = [];
  mockHistoryIPC(command => {
    if (command === "get_change_history_nodes") return page([node("node", 1)], visibleCursor);
    if (command === "get_change_history_nodes_by_id") return page([node("node", 1)], null);
    assert.equal(command, "get_change_history_detail");
    return new Promise<HistoryEvent>(resolve => requests.push({ resolve }));
  });
  await reader.render(); await reader.act(() => {}); await notify(); await reader.act(() => {});
  assert.equal(requests.length, 1);
  await notify(); await notify(); await reader.act(() => {});
  assert.equal(requests.length, 1, "New updates must share the visible detail's in-flight read");
  requests[0]!.resolve(detailEvent()); await reader.act(() => {});
  assert.equal(requests.length, 2, "The pending update survives until detail settlement");
  requests[1]!.resolve(detailEvent()); await reader.act(() => {});
  assert.equal((await reader.render()).details["event:node"]?.error, null);
  assert.equal(requests.length, 2);
});
