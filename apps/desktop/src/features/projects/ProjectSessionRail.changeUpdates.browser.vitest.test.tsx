import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { getProjectionSignal } from "../../actions/subscriptions";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { changeQueries } from "../../state/project/changeQueries";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import type { BoardCard } from "../../types/projection";
import type { WorkRoundListSummary } from "../../types/projection";
import type { ChangeStage } from "../../types/change";
import { ProjectSessionRail } from "./ProjectSessionRail";
import type { SessionNavigationPage } from "./sessionNavigationPage";
import type { RailChangePage } from "./useRailChangePage";

const t = locales["zh-CN"];
const noop = () => {};
const settle = () => new Promise(resolve => setTimeout(resolve, 80));

let container: HTMLDivElement | undefined;
let projectId: string;
afterEach(async () => {
  await cleanupReact();
  if (projectId) changeQueries.releaseProject(projectId);
  container = undefined;
  clearMocks();
});

type RailSessionRow = RailChangePage["sessions"][number];

function change(id: string, title: string, stage: ChangeStage = "Running", createdAtMs = 1, revision = 1): RailChangePage["items"][number]["change"] {
  return { id, title, stage, revision, createdAtMs, stageEnteredAtMs: createdAtMs };
}

function round(overrides: Partial<WorkRoundListSummary> = {}): WorkRoundListSummary {
  return {
    playing: true, pauseReason: null, working: true, awaitingHuman: false,
    round: { roundId: "round:pinned", ordinal: 1, role: "worker", expectedOutcome: "readyOrBlockerCommand", outcome: null },
    workerSessionId: "session:pinned", latestSessionId: "session:pinned", boundSessionIds: ["session:pinned"],
    ...overrides,
  };
}

function sessionRow(changeId: string, id: string): RailSessionRow {
  return {
    session: agentSessionFixture({ id, projectId, adapter: "codex", status: "connected", title: `Session ${id}`,
      subject: { kind: "change", changeId } }),
    activeTurn: false,
    evidenceReview: false,
  };
}

function cardOf(item: RailChangePage["items"][number], revision = 2, title = item.change.title): BoardCard {
  return { change: { id: item.change.id, projectId, title, stage: item.change.stage, revision,
    createdAtMs: item.change.createdAtMs, stageEnteredAtMs: item.change.stageEnteredAtMs, hasDescription: false }, workRound: null };
}

async function setup(options: { nextCursor?: string | null; sessions?: RailSessionRow[]; activeSessions?: string[];
  globalPage?: (cursor: string) => SessionNavigationPage } = {}) {
  projectId = `rail-updates:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  const rail: RailChangePage = {
    items: [
      { change: change("pinned", "Pinned change"), workRound: round() },
      { change: change("alpha", "Alpha change", "Running", 2), workRound: null },
      { change: change("beta", "Beta change", "Running", 3), workRound: null },
      { change: change("gamma", "Gamma change", "Ready", 4), workRound: null },
    ],
    nextCursor: options.nextCursor ?? null,
    sessions: options.sessions ?? [],
  };
  const reads: { cursor: string | null }[] = [];
  const sessionPageReads: string[] = [];
  const activeSessionIds = new Set(options.activeSessions ?? []);
  let summaryRevision = 0;
  let failNextRead: unknown = null;
  let failNextActivityRead: unknown = null;
  let holdNext = false;
  let releaseHeldRead: (() => void) | null = null;
  mockIPC((command, payload) => {
    const args = payload as Record<string, unknown>;
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_session_rail_changes") {
      const cursor = (args.cursor as string | null | undefined) ?? null;
      reads.push({ cursor });
      const snapshot = structuredClone(rail);
      const failure = failNextRead;
      failNextRead = null;
      if (failure) throw failure;
      if (releaseHeldRead === null && holdNext) {
        holdNext = false;
        return new Promise(resolve => { releaseHeldRead = () => resolve(snapshot); });
      }
      return snapshot;
    }
    if (command === "get_project_session_page") {
      const cursor = String((args.cursor as { sessionId?: string } | null)?.sessionId ?? "");
      sessionPageReads.push(cursor);
      return options.globalPage?.(cursor) ?? { sessions: [], nextCursor: null };
    }
    if (command === "get_change_summary_sync_revisions") return [{ projectId, revision: summaryRevision }];
    if (command === "read_session_realtime_snapshot") {
      const sessionIds = Array.isArray(args.sessionIds) ? args.sessionIds.filter((id): id is string => typeof id === "string") : [];
      const failure = failNextActivityRead;
      failNextActivityRead = null;
      if (failure) throw failure;
      return { epoch: "test-epoch", sequence: 0, sessionId: null, changeId: null, queues: [], interactions: [],
        permissionAttention: [], connectionStates: {}, activity: sessionIds.map(sessionId => ({ sessionId, active: activeSessionIds.has(sessionId) })) };
    }
    throw new Error(`Unexpected Host IPC: ${command}`);
  }, { shouldMockEvents: true });

  const emitSummary = async (payload: Record<string, unknown>) => {
    await emit("sdable-change-summaries-changed", { projectId, membership: false, metadata: false, total: false, removed: false, unresolved: false, ...payload });
  };
  const emitSignal = async (payload: Record<string, unknown>) => {
    await emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 1, domain: "change", projectId, ...payload });
  };

  function Harness() {
    const [collapsedChanges, setCollapsedChanges] = useState<Record<string, boolean>>({});
    return <ProjectSessionRail projectId={projectId} activeSpace="changes" behaviorSpace={null}
      sessions={rail.sessions.map(row => row.session)} initializedSessions={rail.sessions.map(row => row.session)} behaviorSessions={[]}
      selectedChangeId={null} connectedSessionId={null} changeOrder={[]} sessionOrder={{}} collapsedChanges={collapsedChanges} expandedChanges={{}} t={t}
      intentReady={() => true} agentConfigurationRequired={false} onConfigureAgent={noop}
      openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop}
      selectOverallSession={noop} selectProjectSession={noop} selectRailChange={noop} selectRailSession={noop}
      toggleCollapsed={(id, value) => setCollapsedChanges(current => ({ ...current, [id]: !value }))} toggleExpanded={noop}
      startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop}
      startNewSessionPointer={noop} moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />;
  }

  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<WorkspaceStoreContext.Provider value={workspace}><Harness /></WorkspaceStoreContext.Provider>, { container: container! });
  const scroll = () => container!.querySelector(".chat-session-scroll")!;
  const pinned = () => container!.querySelector(".chat-change-running")!;
  const group = (within: Element, title: string) => [...within.querySelectorAll<HTMLElement>(".chat-change-group")].find(node =>
    node.querySelector(".chat-change-group__title")?.textContent?.includes(title));
  const summary = (within: Element, title: string) => group(within, title)?.querySelector<HTMLButtonElement>(".chat-change-group__work-round");
  const button = (within: Element, label: string) => [...within.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === label);
  await vi.waitFor(() => expect(group(scroll(), "Alpha change")).toBeDefined());
  return {
    rail, reads, sessionPageReads, emitSummary, emitSignal, scroll, pinned, group, summary, button,
    failNext: (error: unknown) => { failNextRead = error; },
    failNextActivity: (error: unknown) => { failNextActivityRead = error; },
    setActive: (sessionId: string, active: boolean) => { if (active) activeSessionIds.add(sessionId); else activeSessionIds.delete(sessionId); },
    holdNext: () => { holdNext = true; releaseHeldRead = null; },
    pendingRead: () => releaseHeldRead !== null,
    release: () => { const release = releaseHeldRead; releaseHeldRead = null; release?.(); },
    setSummaryRevision: (revision: number) => { summaryRevision = revision; },
  };
}

test("全局讨论空缓存分页与恢复只重读已载入根，子会话和根错误按通知更新", async () => {
  let failed = true, task = "第二页已完成", created = false;
  const family = (id: string, title: string) => ({
    session: { id, projectId, title: id, sessionSpace: "changes" as const, lastError: failed ? "root error" : null },
    children: (created && id === "first" ? [title, "新委派任务"] : [title]).map((delegatedTask, index) =>
      agentSessionFixture({ id: id + ":child" + index, projectId, parentSessionId: id, adapter: "codex",
        status: "disconnected", delegatedTask, delegatedOrder: index + 1 })),
  });
  const rail = await setup({ globalPage: cursor => ({
    sessions: cursor ? [family("second", task)] : [family("first", "第一页已完成")],
    nextCursor: { sessionId: cursor ? "unloaded" : "next", startedAtMs: 1 },
  }) });
  const group = () => rail.scroll().querySelector(".chat-change-group--project")!;
  const toggles = () => group().querySelectorAll<HTMLButtonElement>(".subagent-rail-group__toggle");
  const errors = () => group().querySelectorAll(".global-work-item__attention");
  await vi.waitFor(() => expect(errors()).toHaveLength(1));
  await userEvent.click(toggles()[0]!);
  expect(group().textContent).toContain("第一页已完成");
  await userEvent.click(group().querySelector<HTMLButtonElement>(".chat-change-group__next-page")!);
  await vi.waitFor(() => expect(errors()).toHaveLength(2));
  await userEvent.click(toggles()[1]!);
  expect(group().textContent).toContain(task);
  expect(rail.sessionPageReads).toEqual(["", "next"]);
  failed = false;
  task = "通知后更新";
  await emit("sdable-subagent-updated", { parentSessionId: "second", sessionId: "second:child0" });
  await vi.waitFor(() => expect(group().textContent).toContain(task));
  expect(errors()).toHaveLength(0);
  expect(group().textContent).not.toContain("第二页已完成");
  failed = true;
  await rail.emitSignal({ domain: "session", resourceId: "first" });
  await vi.waitFor(() => expect(errors()).toHaveLength(2));
  task = "恢复时更新";
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitFor(() => expect(group().textContent).toContain(task));
  expect(group().textContent).toContain("第一页已完成");
  expect(rail.sessionPageReads).toEqual(Array(4).fill(["", "next"]).flat());
  created = true;
  await emit("sdable-subagent-created", { parentSessionId: "first", sessionId: "first:child1" });
  await vi.waitFor(() => expect(group().textContent).toContain("新委派任务"));
  await emit("sdable-subagent-updated", { parentSessionId: "outside", sessionId: "outside:child" });
  await settle();
  expect(rail.sessionPageReads).toEqual(Array(5).fill(["", "next"]).flat());
});

test("无关材料写回、裸控制、历史与其他项目通知不重读也不提示陈旧", async () => {
  const rail = await setup();
  const initialReads = rail.reads.length;
  const initialSessionPages = rail.sessionPageReads.length;
  await rail.emitSignal({ domain: "change", resourceId: "alpha" });
  await rail.emitSignal({ domain: "change", resourceId: "alpha", coordinatorOnly: true, workflowControl: { changeId: "alpha", playing: false } });
  await rail.emitSignal({ domain: "change", resourceId: "alpha", coordinatorOnly: true, workRoundHistory: { roundIds: ["round:alpha"] } });
  await rail.emitSummary({ changeId: "outside", revision: 1, summary: cardOf({ change: change("outside", "Outside change"), workRound: null }) });
  await rail.emitSummary({ projectId: "another-project", changeId: "alpha", revision: 2, summary: cardOf(rail.rail.items[1]!) });
  await rail.emitSummary({ changeId: "alpha", revision: 2, summary: cardOf(rail.rail.items[1]!) });
  await settle();
  expect(rail.reads).toHaveLength(initialReads);
  expect(rail.sessionPageReads).toHaveLength(initialSessionPages);
  expect(rail.group(rail.scroll(), "Outside change")).toBeUndefined();
  expect(rail.group(rail.scroll(), "Alpha change")).toBeDefined();
  expect(container!.textContent).not.toContain(t.changePageStale);
});

test("可见标题就地更新，保留折叠状态且不重读", async () => {
  const rail = await setup();
  const title = rail.group(rail.scroll(), "Alpha change")!.querySelector<HTMLButtonElement>(".chat-change-group__title")!;
  await userEvent.click(title);
  expect(title.getAttribute("aria-expanded")).toBe("false");
  const reads = rail.reads.length;
  await rail.emitSummary({ changeId: "alpha", revision: 1, summary: cardOf(rail.rail.items[1]!, 2, "Alpha renamed") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Alpha renamed")).toBeDefined());
  expect(rail.reads).toHaveLength(reads);
  expect(rail.group(rail.scroll(), "Alpha renamed")!.querySelector(".chat-change-group__title")!.getAttribute("aria-expanded")).toBe("false");
  expect(container!.textContent).not.toContain(t.changePageStale);
});

test("重启后的首次发布就地更新可见标题，页外发布不重读", async () => {
  const rail = await setup({ nextCursor: "cursor-1" });
  const reads = rail.reads.length;
  await rail.emitSummary({ changeId: "alpha", revision: 1, membership: true, total: true,
    summary: cardOf(rail.rail.items[1]!, 2, "Alpha first publication") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Alpha first publication")).toBeDefined());
  expect(rail.reads).toHaveLength(reads);

  await rail.emitSummary({ changeId: "outside", revision: 2, membership: true, total: true,
    summary: cardOf({ change: change("outside", "Outside change", "Running", 0), workRound: null }) });
  await settle();
  expect(rail.group(rail.scroll(), "Outside change")).toBeUndefined();
  expect(rail.reads).toHaveLength(reads);
});

test("页内阶段变化仍对账当前窗口，终止阶段不重读", async () => {
  const rail = await setup();
  const reads = rail.reads.length;
  await rail.emitSummary({ changeId: "alpha", revision: 1, membership: true,
    summary: cardOf({ change: change("alpha", "Alpha ready", "Ready", 2), workRound: null }, 2) });
  await vi.waitFor(() => expect(rail.reads).toHaveLength(reads + 1));

  await rail.emitSummary({ changeId: "outside", revision: 2, membership: true,
    summary: cardOf({ change: change("outside", "Outside done", "Done", 0), workRound: null }, 2) });
  await settle();
  expect(rail.reads).toHaveLength(reads + 1);
});

test("迟到的旧变更版本不覆盖较新的页内标题", async () => {
  const rail = await setup();
  const reads = rail.reads.length;
  await rail.emitSummary({ changeId: "alpha", revision: 1, summary: cardOf(rail.rail.items[1]!, 1) });
  await rail.emitSummary({ changeId: "alpha", revision: 2, summary: cardOf(rail.rail.items[1]!, 5, "Alpha newer") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Alpha newer")).toBeDefined());
  await rail.emitSummary({ changeId: "alpha", revision: 3, summary: cardOf(rail.rail.items[1]!, 4, "Alpha older") });
  await settle();
  expect(rail.group(rail.scroll(), "Alpha older")).toBeUndefined();
  expect(rail.group(rail.scroll(), "Alpha newer")).toBeDefined();
  expect(rail.reads).toHaveLength(reads);
});

test("新成员与终态移出只对账当前窗口一次，Board 与全局讨论不重读", async () => {
  const rail = await setup();
  const initialReads = rail.reads.length;
  const initialSessionPages = rail.sessionPageReads.length;
  rail.rail.items.push({ change: change("new", "New change", "Draft", 5), workRound: null });
  await rail.emitSummary({ changeId: "new", revision: 1, membership: true, total: true });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "New change")).toBeDefined());
  expect(rail.reads).toHaveLength(initialReads + 1);
  expect(rail.sessionPageReads).toHaveLength(initialSessionPages);
  rail.rail.items = rail.rail.items.filter(item => item.change.id !== "gamma");
  await rail.emitSummary({ changeId: "gamma", revision: 2, membership: true, removed: true, previousStage: "Ready" });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Gamma change")).toBeUndefined());
  expect(rail.reads).toHaveLength(initialReads + 2);
  expect(rail.sessionPageReads).toHaveLength(initialSessionPages);
});

test("续页边界随对账更新，游标失效按既有规则恢复首页", async () => {
  const rail = await setup({ nextCursor: "cursor-1" });
  const controls = () => rail.scroll().querySelector(".change-page-controls")!;
  await vi.waitFor(() => expect(rail.button(controls(), t.nextChangePage)).toBeDefined());
  await userEvent.click(rail.button(controls(), t.nextChangePage)!);
  await vi.waitFor(() => expect(rail.reads.at(-1)?.cursor).toBe("cursor-1"));
  rail.rail.nextCursor = null;
  await rail.emitSummary({ changeId: "beta", revision: 1, membership: true });
  await vi.waitFor(() => expect(rail.button(controls(), t.nextChangePage)).toBeUndefined());
  expect(rail.button(controls(), t.firstChangePage)).toBeDefined();
  rail.failNext({ code: 24200, message: "Change window read failed", data: { technicalDetail: "CHANGE_CURSOR_EXPIRED" } });
  await rail.emitSummary({ changeId: "beta", revision: 2, membership: true });
  await vi.waitFor(() => expect(rail.reads.at(-1)?.cursor).toBe(null));
  await vi.waitFor(() => expect(rail.scroll().querySelector(".change-page-controls")).toBeNull());
  expect(container!.querySelector(".change-page-controls [role='alert']")).toBeNull();
});

test("在途摘要增量不被迟到的页结果覆盖", async () => {
  const rail = await setup({ sessions: [sessionRow("alpha", "session:alpha")] });
  rail.holdNext();
  await rail.emitSignal({ domain: "session", resourceId: "session:alpha" });
  await vi.waitFor(() => expect(rail.pendingRead()).toBe(true));
  await rail.emitSummary({ changeId: "alpha", revision: 1, summary: cardOf(rail.rail.items[1]!, 2, "Alpha in flight") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Alpha in flight")).toBeDefined());
  rail.release();
  await settle();
  expect(rail.group(rail.scroll(), "Alpha in flight")).toBeDefined();
});

test("摘要版本断档与恢复缺失时只补当前窗口一次", async () => {
  const rail = await setup();
  const initialReads = rail.reads.length;
  await rail.emitSummary({ changeId: "alpha", revision: 1, summary: cardOf(rail.rail.items[1]!, 2, "Alpha v1") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Alpha v1")).toBeDefined());
  expect(rail.reads).toHaveLength(initialReads);
  rail.rail.items[2]!.change = change("beta", "Beta v3", "Running", 3);
  await rail.emitSummary({ changeId: "beta", revision: 3, summary: cardOf(rail.rail.items[2]!, 3, "Beta v3") });
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Beta v3")).toBeDefined());
  expect(rail.reads).toHaveLength(initialReads + 1);
  rail.rail.items.push({ change: change("late", "Late change", "Draft", 6), workRound: null });
  rail.setSummaryRevision(6);
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "Late change")).toBeDefined());
  expect(rail.reads).toHaveLength(initialReads + 2);
});

test("对账失败保留已有页、显示错误并可重试", async () => {
  const rail = await setup();
  const initialReads = rail.reads.length;
  rail.rail.items.push({ change: change("new", "New change", "Draft", 5), workRound: null });
  rail.failNext({ code: 24200, message: "Change window read failed", data: { technicalDetail: "rail read failed" } });
  await rail.emitSummary({ changeId: "new", revision: 1, membership: true });
  await vi.waitFor(() => expect(container!.querySelector(".change-page-controls [role='alert']")).not.toBeNull());
  expect(rail.group(rail.scroll(), "Alpha change")).toBeDefined();
  await userEvent.click(rail.button(rail.scroll().querySelector(".change-page-controls")!, t.changePageRetry)!);
  await vi.waitFor(() => expect(rail.group(rail.scroll(), "New change")).toBeDefined());
  expect(rail.reads).toHaveLength(initialReads + 2);
  expect(container!.querySelector(".change-page-controls [role='alert']")).toBeNull();
});

test("轮次摘要就地更新 Running 固定区，旧轮次活动不重读或改写当前轮次", async () => {
  const rail = await setup();
  const initialReads = rail.reads.length;
  expect(rail.summary(rail.pinned(), "Pinned change")!.textContent).toContain(t.workRoundActivityImplementing);
  await emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 1, domain: "change", projectId,
    resourceId: "pinned", coordinatorOnly: true,
    workRoundSummary: { summary: round({ playing: false, working: false, awaitingHuman: true, pauseReason: "humanBlocker",
      pendingBlockers: { count: 1, firstId: "blocker:first", firstTitle: "确认事项", workerSessionId: "session:pinned" } }) } });
  await vi.waitFor(() => expect(rail.summary(rail.pinned(), "Pinned change")!.textContent).toContain(t.workRoundBlockerPending));
  expect(rail.reads).toHaveLength(initialReads);
  await emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 1, domain: "change", projectId,
    resourceId: "pinned", coordinatorOnly: true,
    workRoundSummary: { scope: { roundId: "round:stale", sessionId: "session:pinned" },
      status: { playing: true, working: true, awaitingHuman: false, pendingBlockers: null } } });
  await settle();
  expect(rail.summary(rail.pinned(), "Pinned change")!.textContent).toContain(t.workRoundBlockerPending);
  expect(rail.reads).toHaveLength(initialReads);
});

test("同一执行者解除等待时省略的 executorWait 会撤掉固定区，不重读列表", async () => {
  const rail = await setup();
  const reads = rail.reads.length;
  const send = (waiting: boolean) => rail.emitSignal({
    resourceId: "pinned", coordinatorOnly: true,
    workRoundSummary: { scope: { roundId: "round:pinned", sessionId: "session:pinned" },
      status: { playing: true, working: false, awaitingHuman: false, pendingBlockers: null,
        ...(waiting ? { executorWait: "waiting" as const } : {}) } },
  });
  await send(true);
  await settle();
  expect(rail.pinned()).not.toBeNull();
  await send(false);
  await vi.waitFor(() => expect(rail.pinned()).toBeNull());
  expect(rail.group(rail.scroll(), "Pinned change")).toBeDefined();
  expect(rail.reads).toHaveLength(reads);
});

test("在途读取中迟到的旧轮次活动不能挤掉已匹配的活动", async () => {
  const rail = await setup({ sessions: [sessionRow("alpha", "session:alpha")] });
  rail.holdNext();
  await rail.emitSignal({ domain: "session", resourceId: "session:alpha" });
  await vi.waitFor(() => expect(rail.pendingRead()).toBe(true));
  const activity = (roundId: string, working: boolean) => rail.emitSignal({
    resourceId: "pinned", coordinatorOnly: true,
    workRoundSummary: { scope: { roundId, sessionId: "session:pinned" },
      status: { playing: false, working, awaitingHuman: false, pendingBlockers: null } },
  });
  await activity("round:pinned", false);
  await vi.waitFor(() => expect(rail.pinned()).toBeNull());
  await activity("round:old", true);
  rail.release();
  await vi.waitFor(() => expect(rail.scroll().getAttribute("aria-busy")).toBe("false"));
  expect(rail.pinned()).toBeNull();
  expect(rail.summary(rail.scroll(), "Pinned change")!.textContent).toContain(t.workRoundPaused);
  expect(rail.reads).toHaveLength(2);
});

test("活动读取失败保留旧图标，错误可重试且恢复后更新", async () => {
  const rail = await setup({ sessions: [sessionRow("alpha", "session:alpha")], activeSessions: ["session:alpha"] });
  const alpha = () => rail.group(rail.scroll(), "Alpha change")!;
  const running = () => alpha().querySelector(".global-work-item__running");
  const alert = () => rail.scroll().querySelector<HTMLElement>(":scope > [role='alert']");
  await vi.waitFor(() => expect(running()).not.toBeNull());
  rail.failNextActivity({ code: 24200, message: "Session activity read failed" });
  await rail.emitSignal({ domain: "session", resourceId: "session:alpha" });
  await vi.waitFor(() => expect(alert()).not.toBeNull());
  expect(running()).not.toBeNull();
  rail.setActive("session:alpha", false);
  await userEvent.click(rail.button(alert()!, t.changePageRetry)!);
  await vi.waitFor(() => expect(running()).toBeNull());
  expect(alert()).toBeNull();
});

test("折叠的子会话仍以真实活动更新父行，不改变所属 Change 分区", async () => {
  const child = sessionRow("alpha", "session:child");
  child.session.parentSessionId = "session:parent";
  const rail = await setup({ sessions: [sessionRow("alpha", "session:parent"), child], activeSessions: ["session:child"] });
  const alpha = () => rail.group(rail.scroll(), "Alpha change")!;
  await vi.waitFor(() => expect(alpha().querySelector(".global-work-item__running")).not.toBeNull());
  expect(alpha().querySelectorAll(".global-work-item")).toHaveLength(1);
  rail.setActive("session:child", false);
  await rail.emitSignal({ domain: "session", resourceId: "session:child" });
  await vi.waitFor(() => expect(alpha().querySelector(".global-work-item__running")).toBeNull());
});
