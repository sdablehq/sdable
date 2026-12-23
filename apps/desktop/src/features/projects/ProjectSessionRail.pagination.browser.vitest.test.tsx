import { useSessionNavigation } from "./useSessionNavigation";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { useStore } from "zustand";
import { agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { projectScopes } from "../../lib/desktop";
import { changeQueries } from "../../state/project/changeQueries";
import { useProjectScope } from "../../state/project/useProjectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import type { ChangeSummaryProjection, SessionProjection } from "../../types/projection";
import { ProjectSessionRail } from "./ProjectSessionRail";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { SessionViews } from "./SessionViews";
import { ChangePageControls } from "./ChangePageControls";
import { useChangeQueryPage } from "./useChangeQueryPage";


let container: HTMLDivElement | undefined;
let projectId: string;
afterEach(async () => {
  await cleanupReact();
  changeQueries.releaseProject(projectId);


  container = undefined;
  clearMocks();
});
const noop = () => {};
const t = locales["zh-CN"];
const boardScope = { stage: "Draft" as const, limit: 20 };

test("Rail 第二页关联 Session 在 Board 刷新后保持可选、阶段、视图与独立分页", async () => {
  projectId = `rail-pages:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  const changes: ChangeSummaryProjection[] = Array.from({ length: 20 }, (_, index) => {
    const stage = index < 10 ? "Draft" : "Ready";
    const full = changeFixture({ id: `change-${index}`, projectId, stage, title: `分页 Change ${index}` });
    const { description: _description, requirements: _requirements, specImpacts: _impacts, ...summary } = full;
    const { attempt: _attempt, actionExecutions: _actions, actionApplicability: _applicability, acceptProgress: _accept, ...runtime } = changeRuntimeFixture({
      state: stage === "Draft" ? { stage: "draft", activity: "editable" } : { stage: "ready", acceptance: { kind: "awaitingHuman" } },
    });
    return { ...runtime, change: { ...summary, hasDescription: false } };
  });
  const sessions: SessionProjection[] = changes.map(({ change }, index) => ({
    session: agentSessionFixture({ id: `session-${index}`, projectId, adapter: "codex", status: "disconnected",
      title: `分页 Session ${index}`, subject: { kind: "change", changeId: change.id }, createdStage: "Draft" }),
    sessionViews: change.stage === "Draft" ? ["definition-plan"] : [],
    activeTurn: false, eventCount: 1, unreadCount: 0,
  }));
  const calls: { command: string; windows?: ChangeListQuery[]; railQuery?: ChangeListQuery }[] = [];
  const globalPageCalls: number[] = [];
  let failGlobalNext = true;
  const globals: SessionProjection[] = Array.from({ length: 21 }, (_, index) => ({ session: agentSessionFixture({ id: `global-${index}`, title: `总体历史 ${index}`, projectId, adapter: "codex", status: "disconnected" }), eventCount: 1, unreadCount: 0, activeTurn: false, sessionViews: [] }));
  const matching = (query: ChangeListQuery) => changes.filter(({ change }) => !query.stage || change.stage === query.stage);
  function page(query: ChangeListQuery): ChangeQueryPage {
    const all = matching(query);
    const start = query.cursor ? Number(query.cursor) : 0;
    return { items: all.slice(start, start + query.limit), nextCursor: start + query.limit < all.length ? String(start + query.limit) : null,
      matchedCount: all.length, totalCount: all.length, version: "snapshot-0" };
  }
  mockIPC((command, payload) => {
    if (command === "get_session_navigation_projection") return [...sessions, ...globals].find(row => row.session.id === (payload as { sessionId: string }).sessionId);
    if (command === "get_session_rail_changes") {
      const { cursor } = payload as { cursor: string | null };
      const railQuery = { activeOnly: true, limit: 10, cursor };
      calls.push({ command, railQuery });
      const rail = page(railQuery);
      const ids = new Set(rail.items.map(item => item.change.id));
      return { items: rail.items, nextCursor: rail.nextCursor,
        sessions: sessions.filter(row => row.session.subject?.kind === "change" && ids.has(row.session.subject.changeId)) };
    }
    if (command === "get_project_session_page") {
      const { cursor } = payload as { cursor: { sessionId: string } | null };
      const start = cursor ? Number(cursor.sessionId) : 0;
      globalPageCalls.push(start);
      if (start === 10 && failGlobalNext) { failGlobalNext = false; throw new Error("总体历史读取失败"); }
      const rows = globals.slice(start, start + 10).map(row => {
        if (!["global-3", "global-4", "global-5"].includes(row.session.id)) return row;
        return { ...row, session: { ...row.session, dispatchOrigin: "global-0", lastError: row.session.id === "global-4" ? "Connection lost" : null } };
      });
      return { sessions: rows, nextCursor: start + 10 < globals.length ? { sessionId: String(start + 10), startedAtMs: 0 } : null };
    }
    if (command === "query_changes") {
      const { query } = payload as { query: ChangeListQuery };
      calls.push({ command, windows: [query] });
      return page(query);
    }
    if (command === "read_session_realtime_snapshot") {
      return { epoch: "fixture", sequence: 0, sessionId: null, changeId: null, queues: [], interactions: [],
        permissionAttention: [], connectionStates: {}, definition: { sessionRevision: 0, changeRevision: 0 },
        activity: [...sessions, ...globals].filter(row => row.activeTurn).map(row => ({ sessionId: row.session.id, active: true })) };
    }
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "query_change_counts") {
      const { queries } = payload as { queries: ChangeListQuery[] };
      return queries.map(query => ({ matchedCount: matching(query).length, totalCount: matching(query).length, hasStoppableChanges: false }));
    }
    throw new Error(`Unexpected Host IPC: ${command}`);
  }, { shouldMockEvents: true });

  function Harness() {
    const scope = useProjectScope(projectId);
    const facts = useStore(scope.store, state => state.facts);
    const selectedChangeId = useWorkspaceValue(projectId, state => state.selectedChangeId);
    const chatSurface = useWorkspaceValue(projectId, state => state.chatSurface);
    const sessionOrder = useWorkspaceValue(projectId, state => state.chatRailSessionOrder);
    const navigation = useSessionNavigation(scope, chatSurface.kind === "established" ? chatSurface.sessionId : null);
    const selectedSession = navigation.value?.session ?? facts.sessions.find(session => chatSurface.kind === "established" && session.id === chatSurface.sessionId) ?? null;
    const [refresh, setRefresh] = useState(0);
    const board = useChangeQueryPage(projectId, boardScope, undefined, refresh);
    return <>
      <ProjectSessionRail projectId={projectId} activeSpace="changes" behaviorSpace={null}
        sessions={facts.sessions} initializedSessions={facts.sessions.filter(session => (facts.eventCounts[session.id] ?? 0) > 0)} behaviorSessions={[]}
        selectedChangeId={selectedChangeId} connectedSessionId={chatSurface.kind === "established" ? chatSurface.sessionId : null}
        permissionCounts={{ "global-5": 1 }} changeOrder={[]} sessionOrder={sessionOrder} collapsedChanges={{}} expandedChanges={{}} t={t}
        intentReady={() => true} agentConfigurationRequired={false} onConfigureAgent={noop}
        openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop}
        selectOverallSession={noop} selectProjectSession={id => { workspace.selectChange(projectId, null); workspace.selectChat(projectId, { kind: "established", sessionId: id }); }} selectRailChange={id => workspace.selectChange(projectId, id)}
        selectRailSession={(changeId, sessionId) => { workspace.selectChange(projectId, changeId); workspace.selectChat(projectId, { kind: "established", sessionId }); }}
        toggleCollapsed={noop} toggleExpanded={noop} startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop}
        enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop} startNewSessionPointer={noop}
        moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      <section data-board><button onClick={() => setRefresh(value => value + 1)}>刷新 Board</button>
        {board.page?.items.map(item => <p key={item.change.id}>{item.change.title}</p>)}
        <ChangePageControls query={board} t={t} />
      </section>
      {selectedSession && <ProjectChatWorkspace projectId={projectId} chatSurface={chatSurface} selectedSession={selectedSession}
        changes={changes.map(({ change }) => change)} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
        onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onOpenPreview={noop} onArchive={noop}
        content={<SessionViews
          definition={{ identity: selectedSession.id, locale: "zh-CN", renderActions: () => null,
            materialRead: { loaded: true, loading: false, error: null }, retainMaterials: () => noop }}><p>已选择 {selectedSession.title}</p></SessionViews>} />}
    </>;
  }
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<WorkspaceStoreContext.Provider value={workspace}><Harness /></WorkspaceStoreContext.Provider>, { container: container! });
  const rail = () => container!.querySelector(".session-rail") ?? container!.querySelector(".chat-session-scroll")!;
  const button = (within: Element, title: string) => [...within.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === title)!;
  await vi.waitFor(() => expect(button(rail(), "分页 Session 0")).toBeDefined());
  await userEvent.click(button(rail(), "分页 Session 0"));
  await vi.waitFor(() => expect(container!.textContent).toContain("已选择 分页 Session 0"));
  const railControls = () => container!.querySelector(".chat-session-scroll .change-page-controls")!;
  await vi.waitFor(() => expect(button(railControls(), t.nextChangePage).disabled).toBe(false));
  await userEvent.click(button(railControls(), t.nextChangePage));
  await vi.waitFor(() => expect(button(rail(), "分页 Session 10")).toBeDefined());
  expect(container.querySelectorAll(".chat-change-list > .chat-change-group")).toHaveLength(10);
  expect(button(rail(), "分页 Session 0")).toBeUndefined();
  await userEvent.click(button(rail(), "分页 Session 10"));
  await vi.waitFor(() => expect(container!.textContent).toContain("已选择 分页 Session 10"));
  expect(container.querySelector(".definition-plan-entry")).toBeNull();
  expect(button(rail(), "分页 Session 10").querySelector<HTMLElement>(".global-work-item__title span")!.style.opacity).toBe("0.6");
  const railPositionId = "session-rail-changes";
  const retainedRailPosition = workspace.read(projectId).queryPositions[railPositionId];
  expect(retainedRailPosition?.cursor).toBe("10");
  const callCount = calls.length;
  await userEvent.click(button(container.querySelector("[data-board]")!, "刷新 Board"));
  await vi.waitFor(() => expect(calls.length).toBeGreaterThan(callCount));
  await vi.waitFor(() => expect(container!.querySelector("[data-board] .change-page-controls")?.getAttribute("aria-busy")).not.toBe("true"));
  expect(calls.slice(callCount).every(call => call.command === "query_changes")).toBe(true);
  expect(calls.slice(callCount).some(call => call.windows?.some(query => query.stage === "Draft" && query.limit === 20 && query.cursor === null))).toBe(true);
  expect(workspace.read(projectId).queryPositions[railPositionId]).toEqual(retainedRailPosition);
  expect(workspace.read(projectId).queryPositions[JSON.stringify(boardScope)]?.cursor).toBeNull();
  expect(workspace.read(projectId).selectedChangeId).toBe("change-10");
  expect(workspace.read(projectId).chatSurface).toEqual({ kind: "established", sessionId: "session-10" });
  const facts = projectScopes.scope(projectId).store.getState().facts;
  expect(facts.changes).toHaveLength(0);
  expect(facts.sessions.map(session => session.id)).not.toContain("session-0");
  expect(container.textContent).toContain("已选择 分页 Session 10");
  expect(container.querySelector(".definition-plan-entry")).toBeNull();
  expect(button(railControls(), t.firstChangePage)).toBeDefined();
  expect(button(railControls(), t.nextChangePage)).toBeUndefined();
  await userEvent.click(button(rail(), "分页 Session 11"));
  await vi.waitFor(() => expect(container!.textContent).toContain("已选择 分页 Session 11"));
  expect(workspace.read(projectId).queryPositions[railPositionId]?.cursor).toBe("10");
  const globalGroup = () => container!.querySelector(".chat-change-group--project")!;
  const globalProjectToggle = () => globalGroup().querySelector<HTMLButtonElement>(".chat-change-group__project-toggle")!;
  const globalRowCount = () => globalGroup().querySelectorAll(".global-work-item").length;
  const expectNoGlobalFirstAction = () => {
    expect(button(globalGroup(), t.firstChangePage)).toBeUndefined();
    expect([...globalGroup().querySelectorAll<HTMLElement>("button, [tabindex]")].some(node =>
      node.textContent === t.firstChangePage || node.getAttribute("aria-label") === t.firstChangePage)).toBe(false);
  };
  const changeCallsBeforeGlobals = calls.length;
  await vi.waitFor(() => expect(button(globalGroup(), "总体历史 9")).toBeDefined());
  const edits = globalGroup().querySelector<HTMLDetailsElement>(".rail-annotation-edits")!;
  expect(edits.open).toBe(false);
  expect(edits.querySelectorAll(".global-work-item")).toHaveLength(1);
  expect(edits.textContent).toContain("总体历史 3");
  expect(button(globalGroup(), "总体历史 4")?.closest("details")).toBeNull();
  await userEvent.click(edits.querySelector("summary")!);
  expect(edits.open).toBe(true);
  await userEvent.click(globalGroup().querySelector(".rail-search-toggle")!);
  await userEvent.type(globalGroup().querySelector("input")!, "总体历史 3");
  expect(globalGroup().querySelector(".rail-annotation-edits")).toBeNull();
  expect(button(globalGroup(), "总体历史 3")).toBeDefined();
  await userEvent.keyboard("{Escape}");
  expect(button(globalGroup(), "总体历史 10")).toBeUndefined();
  expect(button(globalGroup(), t.showMoreSessions)).toBeDefined();
  expectNoGlobalFirstAction();
  await userEvent.click(button(globalGroup(), t.showMoreSessions));
  await vi.waitFor(() => expect(globalGroup().querySelector('[role="alert"]')).not.toBeNull());
  expect(button(globalGroup(), "总体历史 9")).toBeDefined();
  expectNoGlobalFirstAction();
  await userEvent.click(button(globalGroup(), t.changePageRetry));
  await vi.waitFor(() => expect(button(globalGroup(), "总体历史 10")).toBeDefined());
  expect(button(globalGroup(), "总体历史 0")).toBeDefined();
  expect(globalRowCount()).toBe(20);
  expectNoGlobalFirstAction();
  expect(globalProjectToggle().getAttribute("aria-expanded")).toBe("true");
  await userEvent.click(globalProjectToggle());
  await vi.waitFor(() => expect(globalProjectToggle().getAttribute("aria-expanded")).toBe("false"));
  expect(globalRowCount()).toBe(0);
  expect(button(globalGroup(), t.showMoreSessions)).toBeUndefined();
  expectNoGlobalFirstAction();
  await userEvent.click(globalProjectToggle());
  await vi.waitFor(() => expect(globalProjectToggle().getAttribute("aria-expanded")).toBe("true"));
  await vi.waitFor(() => expect(globalRowCount()).toBe(20));
  expect(button(globalGroup(), t.showMoreSessions)).toBeDefined();
  expect(container!.textContent).toContain("已选择 分页 Session 11");
  expectNoGlobalFirstAction();
  const newlyStarted = globals.pop()!;
  globals.unshift(newlyStarted);
  failGlobalNext = true;
  workspace.orderRailSessions(projectId, { project: [newlyStarted.session.id] });
  await vi.waitFor(() => expect(globalGroup().querySelector('[role="alert"]')).not.toBeNull());
  expect(globalGroup().querySelectorAll(".global-work-item").length).toBe(20);
  expect(button(globalGroup(), "总体历史 20")).toBeUndefined();
  expectNoGlobalFirstAction();
  await userEvent.click(button(globalGroup(), t.changePageRetry));
  await vi.waitFor(() => expect(button(globalGroup(), "总体历史 20")).toBeDefined());
  expect(globalGroup().querySelectorAll(".global-work-item").length).toBe(20);
  await userEvent.click(button(globalGroup(), t.showMoreSessions));
  await vi.waitFor(() => expect(button(globalGroup(), "总体历史 19")).toBeDefined());
  expect(button(globalGroup(), t.showMoreSessions)).toBeUndefined();
  expect(globalGroup().querySelectorAll(".global-work-item").length).toBe(21);
  expectNoGlobalFirstAction();
  await userEvent.click(button(globalGroup(), "总体历史 19"));
  await vi.waitFor(() => expect(container!.textContent).toContain("已选择 总体历史 19"));
  expect(workspace.read(projectId).chatSurface).toEqual({ kind: "established", sessionId: "global-19" });
  expect(globalPageCalls).toEqual([0, 10, 10, 0, 10, 0, 10, 20]);
  expect(calls.length).toBe(changeCallsBeforeGlobals);
  expect(workspace.read(projectId).queryPositions[railPositionId]?.cursor).toBe("10");
  expect(workspace.read(projectId).queryPositions[JSON.stringify(boardScope)]?.cursor).toBeNull();
  expectNoGlobalFirstAction();
});
