import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { useStore } from "zustand";
import { cleanup, render } from "vitest-browser-react/pure";
import { agentSessionFixture, changeFixture, sessionEventFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { locales } from "../../i18n/locales";
import { projectScopes } from "../../lib/desktop";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { AgentSession } from "../../types/session";
import { ExecutionDecisions } from "./ExecutionDecisions";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { ProjectSessionRail } from "./ProjectSessionRail";
import { SessionViews } from "./SessionViews";
import { ReadOnlyConversation } from "./ReadOnlyConversation";
import { useSessionNavigation } from "./useSessionNavigation";
import "../../styles/app.scss";

const t = locales["zh-CN"];
const noop = () => {};
const emptyMaterials = { definitionPlans: [], governanceEvents: [], governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [] };
afterEach(async () => { await cleanup(); clearMocks(); });

function transcript(content: string) {
  return { messages: [sessionEventFixture({ eventId: "original", sequence: 1, kind: "assistantMessage",
    content, parts: [] })], messageRevisions: {}, hasMore: false, beforeCursor: null, historySnapshotGeneration: 1,
    history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [] };
}

test("终态 Change 从历史原件打开会话，显式重试导航及正文后活跃 Rail 保留原成员", async () => {
  const projectId = crypto.randomUUID();
  const change = changeFixture({ id: "finished", projectId, stage: "Done" });
  const historical = agentSessionFixture({ id: "former-worker", title: "历史执行会话", projectId,
    adapter: "codex", status: "disconnected", subject: { kind: "change", changeId: change.id } });
  const current = agentSessionFixture({ id: "active-project-session", title: "当前项目会话", projectId,
    adapter: "codex", status: "connected" });
  const scope = projectScopes.scope(projectId);
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  const metadata = { projectId, changeId: change.id, historyVersion: 4, observedLastSequence: 2,
    completeFromSequence: 1, hasEarlierGap: false, hasRawEvents: true, currentRevision: 3,
    currentDefinitionRevision: 1, currentCandidateBasis: null, nextCursor: null, endCursor: null };
  const summary = { eventId: "started", projectId, changeId: change.id, sequence: 1, kind: "actionStarted",
    schemaVersion: 1, source: { kind: "action", executionId: "original-execution", revision: 1 },
    occurredAtMs: 1, recordedAtMs: 1 };
  const reads: string[] = [];
  const unknown: string[] = [];
  const navigationIds: string[] = [], transcriptIds: string[] = [];
  mockIPC((command, input) => {
    const args = input as { sessionId?: string; projectId?: string; changeId?: string; eventId?: string };
    reads.push(command);
    switch (command) {
      case "get_change_history_nodes": return { ...metadata, items: [] };
      case "get_change_history": return { ...metadata, items: [summary] };
      case "get_change_history_detail":
        expect(args).toEqual({ projectId, changeId: change.id, eventId: summary.eventId, historyVersion: 4 });
        return { ...summary, historyVersion: 4, applicability: "historical",
          data: { kind: "actionStarted", key: "implementChange", actor: { kind: "agent", sessionId: historical.id },
            sessionId: historical.id, attemptId: "original-attempt", supersedesExecutionId: null, steps: [] } };
      case "get_session_rail_changes": return { items: [], sessions: [], nextCursor: null };
      case "get_project_session_page": return { sessions: [{ session: current, sessionViews: [], activeTurn: true,
        eventCount: 1, unreadCount: 0 }], nextCursor: null };
      case "get_session_navigation_projection":
        expect(args).toMatchObject({ projectId, sessionId: historical.id });
        navigationIds.push(historical.id);
        if (navigationIds.length === 1) throw new Error("历史会话视图读取中断");
        return { session: historical, sessionViews: [], activeTurn: false, eventCount: 1, unreadCount: 0 };
      case "list_agent_events":
        expect(args.sessionId).toBe(historical.id);
        transcriptIds.push(historical.id);
        if (transcriptIds.length === 1) throw new Error("历史会话正文读取中断");
        return transcript("原执行会话的持久正文");
      case "get_projection_invalidation_revision": return 0;
      case "get_change_summary_sync_revisions": return [];
      case "read_session_realtime_snapshot": return sessionRealtimeSnapshot({ sessionId: args.sessionId ?? null });
      case "list_agent_turns": return [];
      case "read_definition_materials": return emptyMaterials;
      case "read_project_plan_entry": return { epoch: "fixture-epoch", sessionRevision: 0, available: false };
      default: unknown.push(command); throw new Error(`Unexpected ${command}`);
    }
  }, { shouldMockEvents: true });
  function Surface() {
    const chatSurface = useWorkspaceValue(projectId, state => state.chatSurface);
    const id = chatSurface.kind === "established" ? chatSurface.sessionId : null;
    const facts = useStore(scope.store, state => state.facts);
    const navigation = useSessionNavigation(scope, id);
    const session = navigation.value?.session ?? null;
    return <>
      <ProjectSessionRail projectId={projectId} activeSpace="changes" behaviorSpace={null}
        sessions={facts.sessions} initializedSessions={facts.sessions} behaviorSessions={[]} selectedChangeId={change.id}
        connectedSessionId={id} changeOrder={[]} sessionOrder={{}} collapsedChanges={{}} expandedChanges={{}} t={t}
        intentReady={() => true} agentConfigurationRequired={false} onConfigureAgent={noop}
        openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop}
        selectOverallSession={noop} selectProjectSession={noop} selectRailChange={noop} selectRailSession={noop}
        toggleCollapsed={noop} toggleExpanded={noop} startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop}
        enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop} startNewSessionPointer={noop}
        moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      {id === null ? <ExecutionDecisions change={change} active locale="zh-CN" onOpenSession={sessionId => workspace.selectChat(projectId, { kind: "established", sessionId })} />
        : <ProjectChatWorkspace projectId={projectId} chatSurface={chatSurface}
          selectedSession={session} changes={[change]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
          onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop}
          content={session && <ReadOnlyConversation session={session} locale="zh-CN" t={t} />} />}
    </>;
  }
  const { container } = await render(<WorkspaceStoreContext.Provider value={workspace}><Surface /></WorkspaceStoreContext.Provider>);
  const railTitles = () => [...container.querySelectorAll(".global-work-item__title")].map(item => item.textContent);
  const checkRail = () => {
    expect(railTitles()).toEqual([current.title]);
    expect(scope.store.getState().facts.sessions.map(row => row.id)).not.toContain(historical.id);
  };
  await vi.waitFor(() => expect(railTitles()).toEqual([current.title]));
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await page.getByRole("button", { name: /原始事件 #1/ }).click();
  await page.getByRole("button", { name: "查看会话" }).click();
  await expect.element(page.getByRole("button", { name: "重试读取会话视图" })).toBeVisible();
  await userEvent.click(container.querySelector<HTMLElement>(".error-projection__details > summary")!);
  await expect.element(page.getByText("历史会话视图读取中断", { exact: false }).first()).toBeVisible();
  checkRail();
  await page.getByRole("button", { name: "重试读取会话视图" }).click();
  await expect.element(page.getByRole("button", { name: t.retry, exact: true })).toBeVisible();
  await userEvent.click(container.querySelector<HTMLElement>(".agent-history .error-projection__details > summary")!);
  await expect.element(page.getByText("历史会话正文读取中断", { exact: false }).first()).toBeVisible();
  checkRail();
  await page.getByRole("button", { name: t.retry, exact: true }).click();
  await expect.element(page.getByText("原执行会话的持久正文", { exact: true })).toBeVisible();
  checkRail();
  expect(navigationIds).toEqual([historical.id, historical.id]);
  expect(transcriptIds).toEqual([historical.id, historical.id]);
  expect(reads.filter(command => command === "get_change_history_detail")).toHaveLength(1);
  expect(unknown).toEqual([]);
});

test("窄窗放大字号时键盘打开子会话并返回原展开项、位置、焦点和父草稿", async () => {
  const initialViewport = { width: window.innerWidth, height: window.innerHeight };
  const root = document.documentElement;
  const originalSize = root.style.getPropertyValue("--font-size-body");
  onTestFinished(async () => {
    root.style.setProperty("--font-size-body", originalSize);
    await page.viewport(initialViewport.width, initialViewport.height);
  });
  await page.viewport(390, 580);
  root.style.setProperty("--font-size-body", "24px");
  const projectId = crypto.randomUUID();
  const base = { projectId, adapter: "codex", status: "disconnected" as const,
    subject: { kind: "change" as const, changeId: "finished-round" } };
  const parent = agentSessionFixture({ ...base, id: "parent", title: "父会话" });
  const children = Array.from({ length: 12 }, (_, i) => agentSessionFixture({
    ...base, id: `child-${i}`, parentSessionId: parent.id, title: `子任务 ${i}`, delegatedOrder: i,
  }));
  const target = children[10]!;
  const transcriptReads: string[] = [], unknown: string[] = [];
  mockIPC((command, input) => {
    const args = input as { sessionId: string };
    switch (command) {
      case "get_session_navigation_projection": {
        const session = [parent, ...children].find(row => row.id === args.sessionId);
        return { session, sessionViews: session === parent ? ["subsessions"] : [],
          activeTurn: false, eventCount: 1, unreadCount: 0 };
      }
      case "list_agent_events":
        transcriptReads.push(args.sessionId);
        return transcript("子会话自己的轮次结果");
      case "get_projection_invalidation_revision": return 0;
      case "read_session_realtime_snapshot": return sessionRealtimeSnapshot({ sessionId: args.sessionId });
      case "list_agent_turns": return [];
      case "read_definition_materials": return emptyMaterials;
      case "read_project_plan_entry": return { epoch: "fixture-epoch", sessionRevision: 0, available: false };
      default: unknown.push(command); throw new Error(`Unexpected ${command}`);
    }
  }, { shouldMockEvents: true });
  function Surface() {
    const [viewed, open] = useState<AgentSession | null>(null);
    return <ProjectChatWorkspace projectId={projectId} chatSurface={{ kind: "established", sessionId: parent.id }}
      selectedSession={parent} viewedSubagent={viewed} onReturnFromSubagent={() => open(null)} changes={[]} t={t}
      locale="zh-CN" sending={false} archivingSessionId={null} onBack={noop} onOpenDiscussion={noop}
      onOpenDetail={noop} onArchive={noop} content={<SessionViews
        definition={{ identity: parent.id, locale: "zh-CN", renderActions: () => null }}
        subsessions={{ session: parent, sessions: [parent, ...children], events: [], governanceEvents: [],
          locale: "zh-CN", active: !viewed, onOpenSubagent: open }}>
        <textarea aria-label="父会话草稿" />
      </SessionViews>} />;
  }
  const { container } = await render(<Surface />);
  const composer = container.querySelector("textarea")!;
  await userEvent.fill(composer, "留在父会话的草稿");
  async function tabTo(target: Element, backwards = false) {
    const limit = document.querySelectorAll("button, textarea, [tabindex]").length + 3;
    for (let i = 0; i < limit && document.activeElement !== target; i++) {
      await userEvent.tab({ shift: backwards });
    }
    expect(document.activeElement).toBe(target);
  }

  const entry = page.getByRole("button", { name: /子会话 · 12/ });
  await expect.element(entry).toBeVisible();
  await tabTo(entry.element(), true);
  await userEvent.keyboard("{Enter}");
  const panelEntry = page.getByRole("dialog", { name: /子会话/ });
  await expect.element(panelEntry).toBeVisible();
  const panel = panelEntry.element() as HTMLElement;
  expect(getComputedStyle(panel).fontSize).toBe("24px");
  expect(panel.getBoundingClientRect().right).toBeLessThanOrEqual(window.innerWidth);
  const firstToggle = panel.querySelector<HTMLButtonElement>('[data-session-id="child-0"] .compact-subagents__toggle')!;
  await tabTo(firstToggle);
  await userEvent.keyboard("{Enter}");
  expect(firstToggle.getAttribute("aria-expanded")).toBe("true");
  await tabTo(page.getByRole("button", { name: "再显示十个子会话" }).element());
  await userEvent.keyboard("{Enter}");
  const row = panel.querySelector<HTMLButtonElement>(`[data-session-id="${target.id}"] .compact-subagents__name`)!;
  await tabTo(row);
  expect(row.matches(":focus-visible")).toBe(true);
  await vi.waitFor(() => expect(panel.scrollTop).toBeGreaterThan(0));
  const position = panel.scrollTop;
  await userEvent.keyboard("{Enter}");
  await expect.element(page.getByText("子会话自己的轮次结果", { exact: true })).toBeVisible();
  expect(document.querySelectorAll("textarea:not([hidden])")).toHaveLength(1);
  expect(composer.closest("[hidden]")).not.toBeNull();
  const back = page.getByRole("button", { name: t.back, exact: true });
  await tabTo(back.element());
  await userEvent.keyboard("{Enter}");
  await vi.waitFor(() => expect(document.activeElement).toBe(row));
  expect(row.matches(":focus-visible")).toBe(true);
  expect(panel.scrollTop).toBeCloseTo(position, 0);
  expect(firstToggle.getAttribute("aria-expanded")).toBe("true");
  expect(panel.querySelectorAll(".compact-subagents")).toHaveLength(12);
  expect(composer.value).toBe("留在父会话的草稿");
  expect(composer.closest("[hidden]")).toBeNull();
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.activeElement).toBe(entry.element()));
  expect(transcriptReads).toEqual([target.id]);
  expect(unknown).toEqual([]);
});
