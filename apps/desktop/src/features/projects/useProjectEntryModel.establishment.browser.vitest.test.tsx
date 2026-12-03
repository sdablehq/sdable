import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { useState } from "react";
import { flushSync } from "react-dom";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { page as browser, userEvent } from "vitest/browser";
import { useProjectEntryModel } from "./useProjectEntryModel";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import { useGeneralDiscussionDraftTransport } from "./useGeneralDiscussionDraftTransport";
import { AgentHistoryStatus } from "../chat/AgentHistoryStatus";
import { projectEntryChatModel } from "./projectEntryChatModel";
import { projectEntryAgentActionsFixture, projectEntrySessionActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { locales } from "../../i18n/locales";
import { applicationStore } from "../../state/application/applicationStore";
import { historyIdentity } from "../../state/project/sessionState";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture, agentSessionFixture, messagePartFixture, sessionEventFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentEventPage, AgentSession } from "../../types/session";
import type { Project } from "../../types/project";
import "../../styles/app.scss";

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   container = undefined; clearMocks(); });

test.each(["changesNewSession", "changeNewSession"] as const)("早到的首段正文接管到已建立会话，迟到历史与重进保留正文 (%s)", async (trigger) => {
  const subject = trigger === "changeNewSession" ? { kind: "change" as const, changeId: "discussion" } : null;
  const project: Project = { id: `establishment:${crypto.randomUUID()}`, name: "Test", sourcePath: "/test", sdablePath: "/test/.sdable",
    managementPath: "/test/.sdable", gitStatus: "existing", available: true };
  const session = agentSessionFixture({ id: "established-session", projectId: project.id, adapter: "codex", status: "connected",
    providerSessionId: null, providerWorkspace: null, trigger, subject });
  const page: AgentEventPage = { messages: [sessionEventFixture({ eventId: "user:first", sequence: 0, kind: "userMessage", content: "首条已接纳正文" })],
    messageRevisions: { "user:first": 0 }, historySnapshotGeneration: 1, history: { kind: "notStarted" }, beforeCursor: null, hasMore: false,
    governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [] };
  const workspace = createWorkspaceStore(); workspace.selectProject(project.id);
  let observedSession: AgentSession | null = null, proseReads = 0;
  let releaseFirstRead!: (value: AgentEventPage) => void;
  const delayedFirstRead = new Promise<AgentEventPage>(resolve => { releaseFirstRead = resolve; });
  const draftTransportRequests: unknown[] = [];
  const catalog = { ...applicationStore.getState().agentCatalog,
    configurationRevision: "verified", definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
    entries: { codex: agentMetadataEntryFixture({ adapter: "codex", probe: agentProbeFixture({ id: "codex" }), models: [agentModelFixture({ id: "model", name: "Model" })] }) },
    initializationStates: { codex: "ready" as const }, conversationAvailable: { codex: true }, permissionModes: { codex: ["requestApproval" as const] } };
  applicationStore.setState({ agentCatalog: catalog });
  mockIPC((command, args) => {
    if (command === "prepare_changes_draft_transport") { draftTransportRequests.push(args); return (args as { enabled: boolean }).enabled ? "reserved-session" : null; }
    if (command === "get_application_configuration") return {};
    if (command === "get_agent_catalog") return catalog;
    if (command === "get_agent_connector_updates") return [];
    if (command === "get_agent_intents") return { triggerIntents: { [trigger]: "chat" }, resolutions: { chat: { selection: { agent: "codex", model: "model", reasoningEffort: null, serviceTier: null } } } };
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "inspect_project_git") return [];
    if (command === "inspect_project_openspec") return { specsRoot: "openspec/specs", entries: [] };
    if (command === "list_project_principles") return [];
    if (command === "get_session_navigation_projection") return { session: observedSession, sessionViews: [], activeTurn: false, eventCount: 1, unreadCount: 0 };
    if (command === "get_project_related_projection") return { revision: 1, sessions: observedSession
      ? [{ session: observedSession, sessionViews: [], activeTurn: false, eventCount: 1, unreadCount: 0 }] : [] };
    if (command === "list_agent_turns") return [];
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
    if (command === "read_definition_materials") return { governanceEvents: [], governanceReadThroughSequence: null,
      definitionSaveCommands: [], definitionSaveResults: [], };
    if (command === "list_agent_events") return ++proseReads === 1 ? delayedFirstRead : page;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  let model!: ReturnType<typeof useProjectEntryModel>;
  function Harness() {
    model = useProjectEntryModel({ selectedProject: project, onProjectSelected: () => {} });
    return <ProjectEntryChatContent conversation={projectEntryChatModel(model)}
      commands={{ ...projectEntryAgentActionsFixture(), ...projectEntrySessionActionsFixture() }}
      definitionRecovery={{ feedback: null, resume: async () => {} }} agentPermissionMode="requestApproval"
      setPreferredAgentPermissionMode={() => {}} sessionHasActiveWork={model.conversation.sessionHasActiveTurn}
      openAgentSettings={() => {}} openDetailSection={() => {}} publishAction={() => {}}/>;
  }
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><Harness/></WorkspaceStoreContext.Provider>, { container: container! }));
  await vi.waitFor(() => expect(model.project.loadingChanges).toBe(false));
  flushSync(() => model.navigation.setChatSurface({ kind: "draft", draft: { instanceId: "first-draft", sessionSpace: "changes", subject, trigger } }));
  if (subject) {
    const input = browser.getByRole("textbox");
    await input.click();
    expect(draftTransportRequests).toEqual([]);
    flushSync(() => applicationStore.setState({ agentCatalog: { ...catalog, initializationStates: { codex: "initializing" } } }));
    await userEvent.fill(input, "讨论当前 Change");
    expect(draftTransportRequests).toEqual([]);
    flushSync(() => applicationStore.setState({ agentCatalog: catalog }));
    await vi.waitFor(() => expect(draftTransportRequests).toHaveLength(1));
  }
  model.navigation.activeDraftSessionIdRef.current = "draft-stream";
  flushSync(() => model.conversation.beginAgentTurn({ streamSessionId: "draft-stream", sessionId: "draft-stream", startedAtMs: 1000, requestedTurnId: "first" }));
  const draftScope = model.conversation.chatPresentationScope;
  const update = { sessionId: session.id, streamSessionId: "draft-stream", eventId: "assistant:first",
    sequence: 1, historySnapshotGeneration: page.historySnapshotGeneration, revision: 1, partCount: 1,
    parts: [{ index: 0, part: messagePartFixture({ id: "reply", kind: "text", status: "running", text: "历史未返回时的首段正文" }), appendText: false }] };
  await emit("sdable-agent-message-updated", { ...update, sessionId: "foreign-session", eventId: "foreign-assistant" });
  await emit("sdable-agent-message-updated", { ...update, historySnapshotGeneration: 0, eventId: "stale-assistant" });
  await emit("sdable-agent-message-updated", update);
  expect(container.textContent).not.toContain("历史未返回时的首段正文");
  observedSession = session;
  await emit("sdable-agent-session-established", { streamSessionId: "draft-stream", session, page, eventCount: 1 });
  await vi.waitFor(() => expect(model.conversation.selectedChatSession?.id).toBe(session.id));
  await vi.waitFor(() => expect(model.conversation.chatHistory?.kind).toBe("notStarted"));
  await vi.waitFor(() => expect(container!.textContent).toContain("首条已接纳正文"));
  expect(container.querySelector(".agent-history__loading")).toBeNull();
  expect(container.textContent).not.toContain(locales["zh-CN"].agentHistoryNotStarted);
  await vi.waitFor(() => expect(container!.textContent).toContain("历史未返回时的首段正文"));
  await vi.waitFor(() => expect(container!.querySelector(".assistant-turn-time__status")).toBeNull());
  expect(container.querySelector(".assistant-turn-time__value")).toBeNull();
  const key = historyIdentity(session);
  const accepted = model.project.projectScope.store.getState().sessions.histories[key]!;
  expect(accepted.snapshotGeneration).toBe(page.historySnapshotGeneration);
  expect(accepted.loadedPages).toBe(1);
  expect(accepted.events[0]!.liveRevision).toBe(0);
  expect(accepted.presentationScope).toBe(draftScope);
  await vi.waitFor(() => expect(container!.textContent).toContain("历史未返回时的首段正文"));
  releaseFirstRead(page);
  await vi.waitFor(() => {
    const messages = model.project.projectScope.store.getState().sessions.histories[key]!.events;
    expect(messages.map(message => message.eventId)).toEqual(["user:first", "assistant:first"]);
    expect(messages[1]!.liveRevision).toBe(1);
  });
  flushSync(() => model.navigation.setChatSurface({ kind: "closed" }));
  await vi.waitFor(() => expect(model.project.projectScope.store.getState().sessions.retainedHistories).toContain(key));
  flushSync(() => model.navigation.setChatSurface({ kind: "established", sessionId: session.id }));
  await vi.waitFor(() => expect(model.conversation.chatHistory?.kind).toBe("notStarted"));
  expect(model.conversation.chatPresentationScope).toBe(accepted.presentationScope);
  await vi.waitFor(() => expect(container!.textContent).toContain("首条已接纳正文"));
  expect(container.querySelector(".agent-history__loading")).toBeNull();
  expect(container.textContent).not.toContain(locales["zh-CN"].agentHistoryNotStarted);
  flushSync(() => model.conversation.finishAgentTurn("draft-stream"));
  expect(model.conversation.chatHistory?.kind).toBe("notStarted");
  expect(container.textContent).not.toContain(locales["zh-CN"].agentHistoryNotStarted);
  expect(container.textContent).toContain("首条已接纳正文");
  expect(container.querySelector(".assistant-turn-time__status")).toBeNull();
  expect(proseReads).toBeGreaterThanOrEqual(1);
  await vi.waitFor(() => expect(draftTransportRequests).toEqual([
    { projectId: project.id, adapter: "codex", draftId: "first-draft", permission: "requestApproval", enabled: true, ...(subject ? { changeId: subject.changeId } : {}) },
    { projectId: project.id, adapter: "codex", draftId: "first-draft", permission: "requestApproval", enabled: false, reservation: "reserved-session" },
  ]));
});

test("总体讨论从 Board 接管预留，离开后可接管不同的新预留", async () => {
  const reservations: { draftId: string; enabled: boolean; reservation?: string }[] = [];
  mockIPC((command, args) => {
    if (command !== "prepare_changes_draft_transport") throw new Error(command);
    const request = args as typeof reservations[number];
    reservations.push(request);
    return request.enabled ? `reserved:${request.draftId}` : null;
  });
  function Board() {
    const [draftId, setDraftId] = useState<string>();
    const takeDraft = useGeneralDiscussionDraftTransport("board-project", "codex", "requestApproval", draftId);
    return <><output>{draftId}</output><button onClick={() => setDraftId(takeDraft())}>Open</button>
      <button onClick={() => setDraftId(undefined)}>Leave</button></>;
  }
  container = document.body.appendChild(document.createElement("div"));

  (await renderReact(<Board />, { container: container! }));
  await vi.waitFor(() => expect(reservations).toHaveLength(1));
  const first = reservations[0]!.draftId;
  await userEvent.click(browser.getByRole("button", { name: "Open" }));
  expect(container.querySelector("output")?.textContent).toBe(first);
  await userEvent.click(browser.getByRole("button", { name: "Leave" }));
  await vi.waitFor(() => expect(reservations).toHaveLength(3));
  expect(reservations.find(item => !item.enabled)?.reservation).toBe(`reserved:${first}`);
  const second = reservations.find(item => item.enabled && item.draftId !== first)!.draftId;
  await userEvent.click(browser.getByRole("button", { name: "Open" }));
  expect(container.querySelector("output")?.textContent).toBe(second);
});

test("没有执行和适用内容窗口时，真实notStarted提示仍然可读", async () => {
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<AgentHistoryStatus history={{ kind: "notStarted" }}
    governanceEvents={[]} locale="zh-CN" onRetry={() => {}} />, { container: container! }));
  expect(container.querySelector(".agent-history__notice")?.textContent).toContain(locales["zh-CN"].agentHistoryNotStarted);
});
