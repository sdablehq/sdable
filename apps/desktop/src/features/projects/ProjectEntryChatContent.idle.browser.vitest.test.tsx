import { afterEach, beforeEach, expect, onTestFinished, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { useCallback, useRef, useState } from "react";
import { useStore } from "zustand";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { emit } from "@tauri-apps/api/event";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { agentConnectionLayersFixture, agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture, agentSessionFixture, agentTurnFixture, messagePartFixture, sessionEventFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import { page as browserPage } from "vitest/browser";
import { PreviewConversation } from "../../components/preview/PreviewConversation";
import { ExecutionPreview } from "./ExecutionPreview";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { useAgentHistory } from "./useAgentHistory";
import { useAgentSessionRuntime } from "./useAgentSessionRuntime";
import { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { refreshAgentCatalog, selectAgentModels, useApplicationAgents } from "../settings/useApplicationAgents";
import { projectScopes } from "../../lib/desktop";
import { predefinedMessageFields } from "../../lib/predefinedMessage";
import { stringArgument } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { publishEstablishedSession } from "../../state/project/projectStore";
import { publishSessionQueue } from "../../state/project/sessionQueue";
import { historyIdentity, publishHistory } from "../../state/project/sessionState";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { projectionMetrics, resetProjectionMetrics } from "../chat/presentation/projectEvent";
import { applicationStore } from "../../state/application/applicationStore";
import { useLocale } from "../../i18n";
import { locales } from "../../i18n/locales";
import { ERROR_CODES } from "../../lib/errorCatalog";
import type { IntentProjection } from "../../types/agentIntent";
import type { AgentEventPage, AgentMetadataCache, AgentPartPage, AgentSession, AgentTurn } from "../../types/session";
import type { Project } from "../../types/project";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

const layoutStyle = document.createElement("style");
layoutStyle.textContent = ".assistant-thread { height: 640px !important; } .assistant-thread__viewport { max-height: 520px; }";
document.head.append(layoutStyle);

const selection = { agent: "codex", model: "model", reasoningEffort: null, serviceTier: null };
const intent = { triggerIntents: { changesNewSession: "chat" }, resolutions: { chat: { selection } } } as unknown as IntentProjection;
let project: Project;
beforeEach(() => { project = { id: `idle-component:${crypto.randomUUID()}`, available: true } as Project; });
const bound = () => agentSessionFixture({ id: "original-session", projectId: project.id, adapter: "codex", status: "connected",
  model: "model", trigger: "changesNewSession", providerSessionId: "original-provider", providerWorkspace: "/workspace" });
function catalog(connected = false): AgentMetadataCache {
  const adapters = ["codex", "claude"] as const;
  const entries = Object.fromEntries(adapters.map(adapter => [adapter,
    agentMetadataEntryFixture({ adapter, probe: agentProbeFixture({ id: adapter, name: adapter }), models: [agentModelFixture({ id: "model", name: "Verified model" })] })]));
  return { configurationRevision: "verified", entries,
    definitions: adapters.map(adapter => agentDefinitionFixture({ adapter, name: adapter, mode: "conversational" })),
    initializationStates: { codex: "ready", claude: "ready" }, conversationAvailable: { codex: true, claude: true },
    permissionModes: { codex: ["requestApproval"], claude: ["requestApproval"] },
    modelDiscovery: { codex: { state: "ready", detail: null }, claude: { state: "ready", detail: null } },
    connectionLayers: adapters.map(adapter => agentConnectionLayersFixture({ adapter, nextAction: connected ? "none" : "connect",
      connection: { state: connected ? "connected" : "disconnected", detail: null, version: null } })),
  };
}
function historyPage(history: AgentEventPage["history"] = { kind: "loaded" }): AgentEventPage {
  return { messages: [sessionEventFixture({ eventId: "original-message", sequence: 1, kind: "userMessage", content: "原会话保留的正文" })],
    messageRevisions: {}, historySnapshotGeneration: 1, beforeCursor: null, hasMore: false, history,
    governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [] };
}
type Call = { command: string; args: Record<string, unknown> };

let container: HTMLDivElement | undefined;
afterEach(async () => {
  vi.useRealTimers();
  await cleanupReact();
  container = undefined;
  clearMocks();
});

type PageReader = (args: Record<string, unknown>) => AgentEventPage | Promise<AgentEventPage>;
type PartPageReader = (args: Record<string, unknown>) => AgentPartPage | Promise<AgentPartPage>;
type SurfaceOptions = { withPreview?: boolean; readContent?: (args: Record<string, unknown>) => unknown; withWorkspace?: boolean; waitForSessionDetails?: Promise<void>; send?: (command: string, args: Record<string, unknown>) => unknown; emptyQueue?: boolean; settledTurns?: boolean; runningTurn?: AgentTurn; steering?: boolean; sidebarActive?: boolean; partPage?: AgentPartPage; readPartPage?: PartPageReader };
async function surface(session: AgentSession | null = null, metadata = catalog(Boolean(session)), readPage?: PageReader, options: SurfaceOptions = {}) {
  const scope = projectScopes.scope(project.id);
  const workspace = createWorkspaceStore();
  workspace.selectProject(project.id);
  if (session) {
    if (!options.waitForSessionDetails) publishEstablishedSession(scope, session, 1);
    workspace.selectChat(project.id, { kind: "established", sessionId: session.id });
  } else workspace.selectChat(project.id, { kind: "closed" });
  const calls: Call[] = [];
  const unexpected: string[] = [];
  const copied: string[] = [];
  const fullReads: string[] = [];
  const clipboard = vi.spyOn(navigator.clipboard, "writeText").mockImplementation(async text => { copied.push(text); });
  onTestFinished(() => clipboard.mockRestore());
  const paused = { paused: true, error: null, messages: [{ turnId: "paused-turn", revision: 1, state: "pending" as const,
    input: { content: "保留的暂停消息", images: [], model: "model", reasoningEffort: null, serviceTier: null,
      outputLocale: "zh-CN", permissionMode: "requestApproval" } }] };
  if (options.emptyQueue) { paused.messages = []; paused.paused = false; }
  let page = historyPage();
  applicationStore.setState({ locale: "zh-CN", agentCatalog: metadata, agentConfiguration: null });
  mockIPC((command, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>;
    calls.push({ command, args });
    if (command === "get_session_navigation_projection") {
      const projection = { session, sessionViews: ["definition-plan"], activeTurn: false, eventCount: 0, unreadCount: 0 };
      return options.waitForSessionDetails ? options.waitForSessionDetails.then(() => projection) : projection;
    }
    if (command === "list_action_executions" && options.withPreview) return [];
    if (command === "read_project_plan_entry" && options.withPreview) return { epoch: "test", sessionRevision: 0, available: false };
    if (command === "get_agent_catalog") return applicationStore.getState().agentCatalog;
    if (command === "prepare_agent_target") return "connected";
    if (command === "get_agent_connector_updates") return [];
    if (command === "release_agent_draft_scope") return null;
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_agent_content" && options.readContent) return options.readContent(args);
    if (command === "list_agent_events") return readPage ? readPage(args) : page;
    if (command === "read_definition_materials") return {
      governanceEvents: page.governanceEvents, governanceReadThroughSequence: page.governanceReadThroughSequence,

      definitionSaveCommands: page.definitionSaveCommands, definitionSaveResults: page.definitionSaveResults,
    };
    if (command === "read_agent_message_parts") {
      if (options.readPartPage) return options.readPartPage(args);
      if (options.partPage) return { ...options.partPage, sessionId: stringArgument(args, "sessionId"), eventId: stringArgument(args, "eventId") };
      const eventId = stringArgument(args, "eventId");
      const event = page.messages.find(message => message.eventId === eventId);
      if (!event) throw new Error(`No message ${eventId}`);
      return { sessionId: stringArgument(args, "sessionId"), eventId, historySnapshotGeneration: page.historySnapshotGeneration,
        revision: page.messageRevisions[eventId] ?? 0, start: 0, total: event.parts.length, hasMoreBefore: false,
        parts: event.parts, contentRanges: [] };
    }
    if (command === "plugin:clipboard-manager|write_text") {
      copied.push(stringArgument(args, "text"));
      return null;
    }
    if (command === "list_agent_turns") return options.runningTurn ? [options.runningTurn] : [];
    if (command === "list_agent_sessions" || command === "get_agent_interaction") return [];
    if (command === "cancel_agent_turn" && options.runningTurn) return null;
    if (command === "read_session_realtime_snapshot") {
      const snapshot = sessionRealtimeSnapshot({ sessionId: args.sessionId as string | null ?? null, changeId: args.changeId as string | null ?? null, interactions: [], queue: paused as import("../../lib/desktop").SessionMessageQueue });
      if (options.steering) for (const entry of snapshot.queues) entry.steering = { supported: true, available: true };
      return snapshot;
    }
    if (command === "list_session_messages") return paused;
    if (options.send && ["start_and_send_agent_message", "enqueue_session_message", "cancel_agent_turn"].includes(command)) return options.send(command, args);
    if (command === "start_and_send_agent_message") throw { code: ERROR_CODES.prepare_agent_target, message: "本次发送准备连接失败", data: { technicalDetail: "本次发送准备连接失败" } };
    unexpected.push(command);
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });

  function Conversation() {
    const { locale, setLocale, t } = useLocale();
    const { agentMetadata } = useApplicationAgents({ desktop: true, unknownError: t.unknownError });
    const facts = useStore(scope.store, data => data.facts);
    const route = useStore(workspace.store, data => data.projects[project.id]!.chatSurface);
    const [chatStartError, setChatStartError] = useState<ReturnType<typeof projectEntryModelFixture>["chatStartError"]>(null);
    const pendingSessionRequest = route.kind === "draft" ? route.draft : null;
    const selectedSessionId = route.kind === "established" ? route.sessionId : null;
    const selectedSessionRef = useRef(selectedSessionId); selectedSessionRef.current = selectedSessionId;
    const activeDraftSessionIdRef = useRef<string | null>(null);
    const selectedProjectIdRef = useRef<string | null>(project.id);
    const errorCopy = useRef(t.unknownError); errorCopy.current = t.unknownError;
    const setChatSurface = Object.assign((next: Parameters<typeof workspace.selectChat>[1]) => workspace.selectChat(project.id, next),
      { current: () => workspace.read(project.id).chatSurface });
    const runtime = useAgentSessionRuntime({ projectScope: scope, desktop: true, locale, errorCopy, agentSessions: facts.sessions,
      evidenceReviewBySessionId: {}, selectedChange: null, behaviorPanel: null, selectedChatSessionId: selectedSessionId,
      selectedChatSessionIdRef: selectedSessionRef, pendingSessionRequest,
      projectedActiveSessionIds: options.sidebarActive && session ? [session.id] : [],
      activeDraftSessionIdRef, agentConfiguration: null, intentProjection: intent, agentMetadata, agentModels: selectAgentModels(agentMetadata) });
    const history = useAgentHistory({ projectScope: scope, session: runtime.selectedChatSession, draftId: pendingSessionRequest?.instanceId ?? "",
      enabled: true, refreshKey: `${runtime.selectedChatSession?.revision ?? ""}`, visibleSessionId: () => selectedSessionRef.current,
      onGovernanceRead: useCallback(async () => {}, []) });
    const model = projectEntryModelFixture({ ...runtime, projectScope: scope, selectedProject: project, selectedProjectIdRef,
      locale, t, agentMetadata, agentModels: selectAgentModels(agentMetadata), intentState: { projection: intent, error: null, readError: null, saveError: null, saving: false, save: async () => intent, refresh: async () => {} },
      pendingSessionRequest, selectedChatSessionIdRef: selectedSessionRef, activeDraftSessionIdRef, setChatSurface,
      agentSessions: facts.sessions, chatStartError, setChatStartError, chatEvents: history.events, chatHistory: history.history,
      chatPresentationScope: history.presentationScope,
      chatHistoryError: history.readError, chatGovernanceEvents: history.governanceEvents, chatVisibleGovernanceEvents: history.governanceEvents,
      chatHistoryHasMore: history.hasMore, earlierChatError: history.earlierError,
      loadingEarlierChatEvents: history.loadingEarlier, loadEarlierChatEvents: history.loadEarlier,
      loadMessageParts: history.loadMessageParts,
      copyMessageText: async (eventId: string) => { const text = await history.copyMessageText(eventId); fullReads.push(text); return text; },
      definitionSaveCommands: history.definitionSaveCommands,
      definitionSaveResults: history.definitionSaveResults, retryChatHistory: history.retry,
      workspaceView: "chat", setWorkspaceView: () => {}, setSelectedChangeId: () => {},
      definitionMaterialRead: history.materialRead, retainDefinitionMaterials: history.retainMaterials, retryDefinitionMaterials: history.retryMaterials,
      sessionAgentTurns: options.settledTurns ? history.events.map(event => agentTurnFixture({
        id: `turn:${event.eventId}`, sessionId: runtime.selectedChatSession?.id ?? "", eventId: event.eventId,
        phase: "terminal", status: "completed", outcome: "completed", startedAtMs: 1, finishedAtMs: 2,
      })) : [] });
    const agents = useProjectEntryAgentActions({ desktop: false, settingsOpen: false, t, setChatSurface });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => "requestApproval" });
    const content = <ProjectEntryChatContent conversation={model} commands={{ ...agents, ...actions }} definitionRecovery={{ feedback: null, resume: async () => {} }}
      agentPermissionMode="requestApproval" setPreferredAgentPermissionMode={() => {}} sessionHasActiveWork={() => false}
      openAgentSettings={() => {}} openDetailSection={() => {}} publishAction={() => {}} />;
    if (options.withPreview) return <WorkspaceStoreContext.Provider value={workspace}>
      <PreviewConversation.Provider value={{
        title: "段落阅读体验",
        open: async target => "change" in target && target.change === "change-a",
        matches: target => "change" in target && target.change === "change-a",
        quote: () => {},
        render: active => <ProjectChatWorkspace projectId={project.id} chatSurface={route} selectedSession={runtime.selectedChatSession}
          active={active} embedded preview changes={[]} t={t} locale={locale} sending={false} archivingSessionId={null} content={content}
          onBack={() => {}} onOpenDiscussion={() => {}} onOpenDetail={() => {}} onArchive={() => {}} />,
      }}>
        <ExecutionPreview changeId="change-a" comparison={<p>对照材料</p>} captures={[]} services={[]} t={t} locale={locale} busy={false} presenting={false}
          onService={() => {}} onRefresh={() => {}} onCapture={() => {}} onPresent={() => {}} onDeleteCapture={() => {}} />
      </PreviewConversation.Provider>
    </WorkspaceStoreContext.Provider>;
    return <WorkspaceStoreContext.Provider value={workspace}>
      <nav aria-label="测试路由与语言">{pendingSessionRequest && <button onClick={() => void actions.submitPendingAgentMessage("首条连续输入", [], selection, pendingSessionRequest, "sdable", "预设首条")}>发送预设首条</button>}<button onClick={actions.openNewSession}>打开空白会话</button><button onClick={() => setLocale(locale === "zh-CN" ? "en-US" : "zh-CN")}>切换语言</button></nav>
      {options.withWorkspace ? <ProjectChatWorkspace projectId={project.id} chatSurface={route} selectedSession={runtime.selectedChatSession}
        changes={[]} t={t} locale={locale} sending={false} archivingSessionId={null} content={content}
        onBack={() => {}} onOpenDiscussion={() => {}} onOpenDetail={() => {}} onArchive={() => {}} /> : content}
    </WorkspaceStoreContext.Provider>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.style.height = "640px";
  container.style.width = "900px";

  await renderReact(<Conversation />, { container: container! });
  return { scope, workspace, calls, unexpected, copied, fullReads, paused, setPage: (next: AgentEventPage) => { page = next; },
    reads: () => calls.filter(call => call.command === "list_agent_events"),
    writes: () => calls.filter(call => !["get_agent_catalog", "get_agent_connector_updates", "get_projection_invalidation_revision", "list_agent_events", "read_definition_materials", "list_agent_turns", "list_agent_sessions", "get_agent_interaction", "read_session_realtime_snapshot", "list_session_messages", "get_project_projection", "get_session_navigation_projection"].includes(call.command)),
  };
}
function button(label: string) {
  const node = [...document.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === label || node.getAttribute("aria-label") === label);
  expect(node, `Missing button ${label}`).toBeTruthy(); return node!;
}
function click(label: string) { flushSync(() => button(label).click()); }
function typeMessage(text: string) {
  const node = container!.querySelector<HTMLTextAreaElement>("textarea")!;
  expect(node).toBeTruthy();
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(node, text);
  flushSync(() => node.dispatchEvent(new Event("input", { bubbles: true })));
}
const painted = () => new Promise<void>(resolve => requestAnimationFrame(() => resolve()));


test("在变更预览里读写原有聊天，收起和停靠保留输入且不重读历史", async () => {
  layoutStyle.sheet!.disabled = true;
  onTestFinished(() => { layoutStyle.sheet!.disabled = false; });
  await browserPage.viewport(1100, 760);
  const h = await surface(bound(), catalog(true), undefined, { withPreview: true, emptyQueue: true });
  await browserPage.getByRole("button", {name: /打开对话/}).click();
  await expect.poll(() => container?.textContent).toContain("原会话保留的正文");
  const draft = () => container!.querySelector<HTMLTextAreaElement>(".assistant-composer textarea")!;
  await expect.poll(() => draft()?.disabled).toBe(false);
  typeMessage("这里的字号要再大一点吗？");
  await painted();
  const check = () => {
    const panel = container!.querySelector(".work-pair__panel")!.getBoundingClientRect();
    const input = draft().getBoundingClientRect();
    expect(input.width).toBeGreaterThan(160);
    expect(input.left).toBeGreaterThanOrEqual(panel.left);
    expect(input.right).toBeLessThanOrEqual(panel.right);
    expect(input.bottom).toBeLessThan(panel.bottom);
    expect(input.top).toBeGreaterThan(panel.top + 100);
    expect(draft().value).toBe("这里的字号要再大一点吗？");
  };
  check();
  click("对照与反馈");
  click("沉浸模式");
  const trigger = browserPage.elementLocator(container!.querySelector<HTMLButtonElement>(".agent-model-selection__trigger")!);
  await trigger.click();
  await expect.poll(() => !!container!.querySelector("dialog:modal .agent-model-selection__popover")).toBe(true);
  await trigger.click();
  const reads = h.reads().length;
  expect(container!.querySelector(".work-pair")?.getAttribute("data-float")).toBe("true");
  click("停靠");
  await painted();
  check();
  click("收起对话");
  await browserPage.getByRole("button", {name: /打开对话/}).click();
  click("悬浮");
  await painted();
  check();
  expect(h.reads().length).toBe(reads);
  expect(h.unexpected).toEqual([]);
});

test("预览收起后再打开对话保留长会话的阅读位置", async () => {
  layoutStyle.sheet!.disabled = true;
  onTestFinished(() => { layoutStyle.sheet!.disabled = false; });
  const history = longPage(1, 42, 1, null, false);
  const h = await surface(bound(), catalog(true), () => history, { withPreview: true, emptyQueue: true });
  const open = () => browserPage.getByRole("button", { name: /打开对话/ }).click();
  await open();
  const reading = () => container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  await expect.poll(() => reading()?.scrollHeight).toBeGreaterThan(950);
  await painted();
  reading().dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  flushSync(() => {
    reading().scrollTop = 180;
    reading().dispatchEvent(new Event("scroll"));
  });
  await painted();
  await painted();
  const currentMessage = () => {
    const rect = reading().getBoundingClientRect();
    return Array.from(reading().querySelectorAll<HTMLElement>("[data-reading-message]"))
      .find(message => message.getBoundingClientRect().bottom > rect.top && message.getBoundingClientRect().top < rect.bottom);
  };
  await expect.poll(() => currentMessage()?.textContent).toContain("历史消息");
  const position = currentMessage()!.dataset.readingMessage;
  expect(reading().scrollTop).toBeLessThan(reading().scrollHeight / 2);
  const count = h.reads().length;
  click("收起对话");
  await painted();
  await open();
  await painted();
  await painted();
  await expect.poll(() => currentMessage()?.dataset.readingMessage).toBe(position);
  expect(h.reads().length).toBe(count);
});

test("已有会话详情返回前正文区保持空白", async () => {
  let releaseDetails!: () => void;
  const waitForSessionDetails = new Promise<void>(resolve => { releaseDetails = resolve; });
  const session = bound();
  const h = await surface(session, catalog(true), undefined, { waitForSessionDetails, emptyQueue: true });

  await expect.poll(() => h.calls.some(call => call.command === "get_session_navigation_projection" && call.args.sessionId === session.id)).toBe(true);
  expect(container?.childElementCount).toBe(1);

  releaseDetails();
  await expect.poll(() => container?.textContent).toContain("原会话保留的正文");
});

for (const restored of [false, true]) test(`启动探测结束后 Codex 无需手动连接即可发送一次：恢复会话=${restored}`, async () => {
  const session = { ...bound(), status: "disconnected" as const };
  const h = await surface(restored ? session : null, catalog(false), undefined, {
    emptyQueue: true, send: () => restored ? null : { code: 0, message: "", data: { session, eventCount: 1 } },
  });
  if (!restored) click("打开空白会话");
  await expect.poll(() => container!.querySelector("textarea")).toBeTruthy();
  expect(container!.querySelector(".agent-connection-notice")).toBeNull();
  typeMessage("直接发送");
  click(locales["zh-CN"].agentSend);
  const send = restored ? "enqueue_session_message" : "start_and_send_agent_message";
  await expect.poll(() => h.calls.filter(call => call.command === send).length).toBe(1);
  expect(h.calls.some(call => call.command === "prepare_agent_target")).toBe(false);
});

test("Codex 真实连接失败保留重试与诊断，恢复后保留草稿且不自动发送", async () => {
  const metadata = catalog(false);
  const t = locales["zh-CN"];
  await browserPage.viewport(1200, 760);
  metadata.definitions.find(definition => definition.adapter === "codex")!.name = "Codex";
  const layer = metadata.connectionLayers!.find(value => value.adapter === "codex")!;
  layer.connection = { state: "failed", detail: "Protocol handshake failed", version: null };
  layer.maintenance = { action: "refreshUpdate", detail: layer.connection.detail };
  const h = await surface(null, metadata, undefined, { withWorkspace: true, emptyQueue: true });
  container!.style.width = "1180px";
  click("打开空白会话");
  typeMessage("保留草稿");
  const notice = container!.querySelector<HTMLElement>(".agent-connection-notice")!;
  expect(notice.textContent).toContain(t.agentConnectionFailed("Codex"));
  expect(notice.textContent).toContain("Protocol handshake failed");
  expect(button(t.retry).disabled).toBe(false);
  expect(button(t.copyConnectionDiagnostic)).toBeTruthy();
  const composer = container!.querySelector(".assistant-composer")!;
  const extension = notice.closest<HTMLElement>(".assistant-input-stack__extension")!;
  await Promise.all(extension.getAnimations().map(animation => animation.finished));
  const inputArea = container!.querySelector<HTMLElement>(".assistant-thread__input-area")!;
  for (const [width, theme] of [[1180, "light"], [1180, "dark"], [360, "light"]] as const) {
    container!.dataset.theme = theme;
    container!.style.width = `${width}px`;
    await painted();
    await Promise.all(extension.getAnimations({ subtree: true }).filter(animation => animation instanceof CSSTransition).map(animation => animation.finished));
    const style = getComputedStyle(composer);
    for (const property of ["backgroundColor", "boxShadow", "borderTopLeftRadius", "borderTopRightRadius"] as const) {
      expect(getComputedStyle(extension)[property]).toBe(style[property]);
    }
    if (theme === "dark") {
      expect(style.backgroundColor).toBe("rgb(54, 54, 54)");
    } else {
      expect(style.boxShadow).not.toBe("none");
      expect(style.boxShadow).toContain("0px 0px 0px 1px");
    }
    const bounds = composer.getBoundingClientRect();
    const send = composer.querySelector(".assistant-composer__send")!.getBoundingClientRect();
    const permission = composer.querySelector(".agent-permission-selection")!.getBoundingClientRect();
    expect(permission.top).toBeCloseTo(send.top, 1);
    expect(send.width).toBe(28);
    expect(bounds.width).toBeGreaterThan(0);
    expect(extension.getBoundingClientRect().right).toBeCloseTo(bounds.right - 10, 1);
    expect(extension.getBoundingClientRect().left).toBeCloseTo(bounds.left + 10, 1);
    expect(extension.getBoundingClientRect().bottom).toBeCloseTo(bounds.top + 12, 1);
    expect(button(t.retry).getBoundingClientRect().bottom).toBeLessThanOrEqual(bounds.top);
    expect(notice.scrollWidth).toBeLessThanOrEqual(notice.clientWidth);
    if (import.meta.env.VITE_CAPTURE_COMPOSER) await browserPage.screenshot({
      element: inputArea,
      path: "../../../../../.test-results/composer-extension-" + (theme === "dark" ? theme : width) + ".png",
    });
  }
  delete container!.dataset.theme;
  click(t.retry);
  await expect.poll(() => h.calls.filter(call => call.command === "prepare_agent_target").map(call => call.args.adapter)).toEqual(["codex"]);
  flushSync(() => applicationStore.setState({ agentCatalog: catalog(true) }));
  expect(container!.querySelector(".agent-connection-notice")).toBeNull();
  expect(extension.getBoundingClientRect().height).toBe(0);
  expect(container!.querySelector("textarea")!.value).toBe("保留草稿");
  expect(h.calls.some(call => call.command === "start_and_send_agent_message")).toBe(false);
});

test("已安装且认证成功但不具备会话能力的 Provider 不提供可工作输入或选择，表单提交也不派发", async () => {
  const metadata = catalog();
  for (const entry of Object.values(metadata.entries)) {
    entry.probe = { ...entry.probe, state: "ready", chatCapable: false, authenticated: true,
      accountSignedIn: true, accountAuthenticationChecked: true };
  }
  metadata.initializationStates = { codex: "unconfigured", claude: "unconfigured" };
  metadata.conversationAvailable = { codex: false, claude: false };
  metadata.connectionLayers = metadata.connectionLayers!.map(layer => ({ ...layer, nextAction: "none",
    install: { state: "ready", detail: null, version: "1" },
    authentication: { ...layer.authentication, state: "ready" },
    capability: { state: "incomplete", detail: "does not yet prove the full conversational contract", version: null } }));
  const h = await surface(null, metadata);
  await refreshAgentCatalog();
  expect(h.calls.some(call => call.command === "get_agent_catalog")).toBe(true);
  expect(applicationStore.getState().agentCatalog.entries.codex?.probe).toMatchObject({ state: "ready", authenticated: true, chatCapable: false });
  click("打开空白会话");
  await expect.poll(() => container?.querySelector("textarea")).toBeTruthy();
  expect(container!.textContent).toContain(locales["zh-CN"].composerAgentUnavailable);
  expect(container!.querySelector(".agent-selection")).toBeNull();
  expect(button(locales["zh-CN"].agentSend).disabled).toBe(true);
  expect(button(locales["zh-CN"].composerConfigureAgent)).toBeTruthy();
  typeMessage("安装与登录成功不能授权这条消息");
  expect(button(locales["zh-CN"].agentSend).disabled).toBe(true);
  click(locales["zh-CN"].agentSend);
  const form = container!.querySelector<HTMLFormElement>("form.assistant-composer")!;
  flushSync(() => form.requestSubmit());
  flushSync(() => form.querySelector("textarea")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })));
  await painted();
  expect(h.writes()).toEqual([]);
  expect(h.reads()).toEqual([]);
  expect(h.scope.store.getState().facts.sessions).toEqual([]);
  expect(h.scope.store.getState().sessions.activeTurns).toEqual({});
  expect(h.scope.store.getState().sessions.draftSubmissions).toEqual({});
  expect(h.unexpected).toEqual([]);
});

function longPage(start: number, count: number, generation: number, beforeCursor: string | null, hasMore: boolean): AgentEventPage {
  return { ...historyPage(), messages: Array.from({ length: count }, (_, index) => {
    const sequence = start + index;
    return sessionEventFixture({ eventId: `history-${sequence}`, sequence, kind: "assistantMessage", content: `历史消息 ${sequence}`,
      parts: [messagePartFixture({ id: `text:${sequence}`, kind: "text", status: "complete", text: `历史消息 ${sequence}` })] });
  }), historySnapshotGeneration: generation, beforeCursor, hasMore };
}
function storedHistory(scope: Awaited<ReturnType<typeof surface>>["scope"], session: AgentSession) {
  return scope.store.getState().sessions.histories[historyIdentity(session)];
}

test("接近顶部自动补读更早页：单飞行、无常规加载按钮且窗口保持有界", async () => {
  const original = bound();
  const latest = longPage(100, 50, 1, "1:100", true);
  const earlier = longPage(90, 10, 1, null, false);
  const cursorReads: string[] = [];
  let resolveEarlier: ((page: AgentEventPage) => void) | undefined;
  const h = await surface(original, catalog(true), args => {
    const cursor = typeof args.beforeCursor === "string" ? args.beforeCursor : null;
    if (cursor === null) return latest;
    cursorReads.push(cursor);
    return new Promise<AgentEventPage>(resolve => { resolveEarlier = resolve; });
  });
  await expect.poll(() => container!.querySelector(".assistant-message-window")).toBeTruthy();
  await expect.poll(() => container!.textContent).toContain("历史消息 149");
  expect(cursorReads).toEqual([]);
  expect(container!.querySelector(".assistant-thread__history-control")).toBeNull();

  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  flushSync(() => {
    viewport.scrollTop = 0;
    viewport.dispatchEvent(new Event("scroll"));
    viewport.dispatchEvent(new Event("scroll"));
  });
  await expect.poll(() => cursorReads.length).toBe(1);
  await expect.poll(() => container!.textContent).toContain("历史消息 100");
  resolveEarlier!(earlier);
  await expect.poll(() => storedHistory(h.scope, original)?.events.length).toBe(60);
  expect(storedHistory(h.scope, original)?.events[0]?.eventId).toBe("history-90");
  expect(storedHistory(h.scope, original)?.hasMore).toBe(false);
  await expect.poll(() => container!.querySelector(".assistant-message-window")).toBeTruthy();
  expect(container!.querySelectorAll(".assistant-message").length).toBeLessThan(60);
  expect(container!.querySelector(".assistant-thread__history-control")).toBeNull();
  expect(h.unexpected).toEqual([]);
});

test("更早页失败保留已显示内容与分页，后续自然滚动自动重试同一 cursor", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  onTestFinished(() => { vi.useRealTimers(); });
  const original = bound();
  const latest = longPage(100, 50, 1, "1:100", true);
  const earlier = longPage(95, 5, 1, null, false);
  const cursorReads: string[] = [];
  let rejectEarlier: ((error: unknown) => void) | undefined;
  const h = await surface(original, catalog(true), args => {
    const cursor = typeof args.beforeCursor === "string" ? args.beforeCursor : null;
    if (cursor === null) return latest;
    cursorReads.push(cursor);
    return cursorReads.length === 1
      ? new Promise<never>((_resolve, reject) => { rejectEarlier = reject; })
      : earlier;
  });
  await expect.poll(() => container!.textContent).toContain("历史消息 149");
  expect(cursorReads).toEqual([]);
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  flushSync(() => { viewport.scrollTop = 0; viewport.dispatchEvent(new Event("scroll")); });
  await expect.poll(() => cursorReads.length).toBe(1);
  await expect.poll(() => container!.textContent).toContain("历史消息 100");
  const observed = container!.querySelector('[data-reading-message="history-100"]');
  expect(observed).not.toBeNull();
  rejectEarlier!({ code: 50000, message: "更早记录暂不可用", data: {} });
  await expect.poll(() => container!.querySelector(".assistant-thread__history-error")?.textContent).toContain("更早记录暂不可用");
  const failedWindow = storedHistory(h.scope, original);
  expect(failedWindow?.events.length).toBe(50);
  expect(failedWindow?.events.at(-1)?.eventId).toBe("history-149");
  expect(failedWindow?.hasMore).toBe(true);
  expect(container!.textContent).toContain("历史消息 100");
  expect(container!.querySelector('[data-reading-message="history-100"]')).toBe(observed);
  vi.setSystemTime(Date.now() + 350);
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  flushSync(() => { viewport.scrollTop = 0; viewport.dispatchEvent(new Event("scroll")); });
  await expect.poll(() => storedHistory(h.scope, original)?.events.length).toBe(55);
  expect(cursorReads).toEqual(["1:100", "1:100"]);
  expect(container!.querySelector(".assistant-thread__history-control")).toBeNull();
  expect(h.unexpected).toEqual([]);
});

test("首屏窗口不足以填满视口时自动补读，直到 hasMore=false 停止", async () => {
  const original = bound();
  const latest = longPage(10, 3, 1, "1:10", true);
  const earlier = longPage(7, 3, 1, null, false);
  const cursorReads: string[] = [];
  const h = await surface(original, catalog(true), args => {
    const cursor = typeof args.beforeCursor === "string" ? args.beforeCursor : null;
    if (cursor === null) return latest;
    cursorReads.push(cursor);
    return earlier;
  });
  await expect.poll(() => container!.textContent).toContain("历史消息 12");
  await expect.poll(() => cursorReads.length).toBe(1);
  await expect.poll(() => storedHistory(h.scope, original)?.events.length).toBe(6);
  expect(cursorReads).toEqual(["1:10"]);
  expect(storedHistory(h.scope, original)?.hasMore).toBe(false);
  expect(storedHistory(h.scope, original)?.events[0]?.eventId).toBe("history-7");
  expect(container!.querySelector(".assistant-thread__history-control")).toBeNull();
});

test("窗口外已加载消息在滚动回窗口后仍能通过既有复制路径取得", async () => {
  const original = bound();
  const page = longPage(0, 120, 1, null, false);
  const h = await surface(original, catalog(true), () => page, { settledTurns: true });
  h.setPage(page);
  await expect.poll(() => container!.querySelector('[data-reading-message="history-119"]')).toBeTruthy();
  expect(container!.querySelector('[data-reading-message="history-0"]')).toBeNull();
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  viewport.dispatchEvent(new WheelEvent("wheel", { deltaY: -100 }));
  flushSync(() => { viewport.scrollTop = 0; viewport.dispatchEvent(new Event("scroll")); });
  await expect.poll(() => Boolean(container!.querySelector('[data-reading-message="history-0"]'))).toBe(true);
  await expect.poll(() => container!.querySelector('[data-reading-message="history-0"] .assistant-message__copy')).toBeTruthy();
  const message = container!.querySelector<HTMLElement>('[data-reading-message="history-0"]')!;
  const copy = message.querySelector<HTMLButtonElement>(".assistant-message__copy");
  expect(copy).toBeTruthy();
  flushSync(() => copy!.click());
  await expect.poll(() => h.fullReads).toContain("历史消息 0");
});

test("窗口化长会话的流式尾部更新只替换活动消息，已结算消息 DOM 身份保持", async () => {
  const original = bound();
  const page = longPage(100, 50, 1, null, false);
  const h = await surface(original, catalog(true), () => page);
  await expect.poll(() => container!.querySelector('[data-reading-message="history-149"]')).toBeTruthy();
  await expect.poll(() => container!.textContent).toContain("历史消息 149");
  await expect.poll(() => container!.querySelector("[data-markdown-waiting]")).toBeNull();
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  const settled = [...container!.querySelectorAll<HTMLElement>("[data-reading-message]")]
    .find(node => node.getAttribute("data-reading-message") !== "history-149"
      && node.getBoundingClientRect().bottom > viewport.getBoundingClientRect().top
      && node.getBoundingClientRect().top < viewport.getBoundingClientRect().bottom)!;
  const settledId = settled.getAttribute("data-reading-message");
  const running = messagePartFixture({ id: "text:149", kind: "text", status: "running", text: "历史消息 149 更新" });
  await emit("sdable-agent-message-updated", { sessionId: original.id, streamSessionId: original.id,
    eventId: "history-149", sequence: 149, historySnapshotGeneration: 1, revision: 1,
    partCount: 1, parts: [{ index: 0, part: running, appendText: false }] });
  await expect.poll(() => container!.textContent).toContain("历史消息 149 更新");
  expect(container!.querySelector(`[data-reading-message="${settledId}"]`)).toBe(settled);
  expect(container!.querySelectorAll(".assistant-message").length).toBeLessThan(50);
  expect(h.unexpected).toEqual([]);
});

test("更早 Part 自动前插并按原顺序与身份合并，已显示后缀和状态保留", async () => {
  const original = bound();
  const partPage: AgentPartPage = { sessionId: original.id, eventId: "history-part", historySnapshotGeneration: 1,
    revision: 0, start: 0, total: 4, hasMoreBefore: false, parts: [
      messagePartFixture({ id: "earlier-1", kind: "text", status: "complete", text: "较早活动一" }),
      messagePartFixture({ id: "earlier-2", kind: "text", status: "incomplete", text: "较早活动二" }),
    ], contentRanges: [] };
  const latest: AgentEventPage = { ...historyPage(), messages: [
    sessionEventFixture({ eventId: "history-part", sequence: 1, kind: "assistantMessage", content: "",
      parts: [messagePartFixture({ id: "tail", kind: "text", status: "complete", text: "尾部活动" })] }),
  ], messageRevisions: { "history-part": 0 }, partWindows: [{ eventId: "history-part", start: 2, total: 4 }] };
  await surface(original, catalog(true), () => latest, { partPage });
  await expect.poll(() => container!.textContent).toContain("尾部活动");
  const message = container!.querySelector<HTMLElement>('[data-reading-message="history-part"]')!;
  await expect.poll(() => container!.textContent).toContain("较早活动一");
  await expect.poll(() => container!.textContent).toContain("较早活动二");
  expect(container!.textContent).not.toContain("较早的 2 个活动尚未加载");
  expect(container!.querySelector(".assistant-earlier-parts button")).toBeNull();
  const order = [...message.querySelectorAll("[data-reading-part]")].map(node => node.getAttribute("data-reading-part"));
  expect(order).toEqual([JSON.stringify(["history-part", "earlier-1"]), JSON.stringify(["history-part", "earlier-2"]), JSON.stringify(["history-part", "tail"])]);
  expect(container!.querySelector('[data-reading-message="history-part"]')).toBe(message);
  expect(container!.textContent).toContain("尾部活动");
});

test("流式追加期间在途的更早 Part 页仍并入，不显示失败诊断", async () => {
  const original = bound();
  let releasePage!: (page: AgentPartPage) => void;
  const pending = new Promise<AgentPartPage>(resolve => { releasePage = resolve; });
  let partReads = 0;
  const readPartPage = (args: Record<string, unknown>) => {
    partReads += 1;
    return pending.then(page => ({ ...page, sessionId: stringArgument(args, "sessionId"), eventId: stringArgument(args, "eventId") }));
  };
  const latest: AgentEventPage = { ...historyPage(), messages: [
    sessionEventFixture({ eventId: "history-part", sequence: 1, kind: "assistantMessage", content: "",
      parts: [
        messagePartFixture({ id: "tail-a", kind: "text", status: "running", text: "尾部活动一" }),
        messagePartFixture({ id: "tail-b", kind: "text", status: "running", text: "尾部活动二" }),
      ] }),
  ], messageRevisions: { "history-part": 0 }, partWindows: [{ eventId: "history-part", start: 2, total: 4 }] };
  await surface(original, catalog(true), () => latest, { readPartPage });
  await expect.poll(() => container!.textContent).toContain("尾部活动一");
  await expect.poll(() => partReads).toBe(1);
  const message = container!.querySelector<HTMLElement>('[data-reading-message="history-part"]')!;
  const streaming = messagePartFixture({ id: "tail-c", kind: "text", status: "running", text: "流式尾部活动" });
  await emit("sdable-agent-message-updated", { sessionId: original.id, streamSessionId: original.id,
    eventId: "history-part", sequence: 1, historySnapshotGeneration: 1, revision: 1,
    partCount: 5, parts: [{ index: 4, part: streaming, appendText: false }] });
  await expect.poll(() => container!.textContent).toContain("流式尾部活动");
  releasePage({ sessionId: original.id, eventId: "history-part", historySnapshotGeneration: 1, revision: 0,
    start: 0, total: 4, hasMoreBefore: false, parts: [
      messagePartFixture({ id: "earlier-1", kind: "text", status: "complete", text: "较早活动一" }),
      messagePartFixture({ id: "earlier-2", kind: "text", status: "complete", text: "较早活动二" }),
    ], contentRanges: [] });
  await expect.poll(() => container!.textContent).toContain("较早活动一");
  expect(container!.textContent).toContain("较早活动二");
  expect(container!.textContent).toContain("尾部活动一");
  expect(container!.textContent).toContain("尾部活动二");
  expect(container!.textContent).toContain("流式尾部活动");
  expect(container!.querySelector(".assistant-earlier-parts__error")).toBeNull();
  expect(container!.textContent).not.toContain("Agent message changed");
  expect(container!.querySelector('[data-reading-message="history-part"]')).toBe(message);
});

test("更早 Part 读取真实失败时保留后缀、显示诊断并在自然触达点重试", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  onTestFinished(() => { vi.useRealTimers(); });
  const original = bound();
  let attempts = 0;
  const readPartPage = (args: Record<string, unknown>): AgentPartPage => {
    attempts += 1;
    if (attempts === 1) throw { code: ERROR_CODES.internalCommandFailed, message: "更早活动读取失败", data: { technicalDetail: "更早活动读取失败" } };
    return { sessionId: stringArgument(args, "sessionId"), eventId: stringArgument(args, "eventId"),
      historySnapshotGeneration: 1, revision: 0, start: 0, total: 4, hasMoreBefore: false, parts: [
        messagePartFixture({ id: "earlier-1", kind: "text", status: "complete", text: "较早活动一" }),
        messagePartFixture({ id: "earlier-2", kind: "text", status: "complete", text: "较早活动二" }),
      ], contentRanges: [] };
  };
  const latest: AgentEventPage = { ...historyPage(), messages: [
    sessionEventFixture({ eventId: "history-part", sequence: 1, kind: "assistantMessage", content: "",
      parts: [
        messagePartFixture({ id: "tail-a", kind: "text", status: "complete", text: "尾部活动一" }),
        messagePartFixture({ id: "tail-b", kind: "text", status: "complete", text: "尾部活动二" }),
      ] }),
  ], messageRevisions: { "history-part": 0 }, partWindows: [{ eventId: "history-part", start: 2, total: 4 }] };
  await surface(original, catalog(true), () => latest, { readPartPage });
  await expect.poll(() => container!.textContent).toContain("尾部活动一");
  await expect.poll(() => container!.querySelector(".assistant-earlier-parts__error")?.textContent).toContain("更早活动读取失败");
  await expect.poll(() => container!.textContent).toContain("尾部活动二");
  expect(container!.textContent).toContain("尾部活动一");
  expect(container!.textContent).toContain("较早的 2 个活动尚未加载");
  vi.setSystemTime(Date.now() + 350);
  const viewport = container!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  flushSync(() => {
    viewport.scrollTop = Math.max(0, viewport.scrollTop - 1);
    viewport.dispatchEvent(new Event("scroll"));
  });
  await expect.poll(() => container!.textContent).toContain("较早活动一");
  await expect.poll(() => container!.textContent).toContain("较早活动二");
  expect(container!.textContent).toContain("尾部活动二");
  expect(container!.querySelector(".assistant-earlier-parts__error")).toBeNull();
});

test("长历史已显示时连续输入不重新投影或转换历史", async () => {
  const original = bound();
  const h = await surface(original, catalog(true), async () => ({ ...historyPage(), messages: Array.from({ length: 120 }, (_, index) =>
    sessionEventFixture({ eventId: `long-${index}`, sequence: index + 1, kind: "assistantMessage", content: `第 ${index} 条历史`,
      parts: [messagePartFixture({ id: `tool:${index}`, kind: "toolCall", status: "complete", text: "", toolName: "Read" })] })) }));
  await expect.poll(() => container!.querySelector(".assistant-message-window")).toBeTruthy();
  await expect.poll(() => Boolean(container!.querySelector('[data-reading-message="long-119"]'))).toBe(true);
  const mountedMessages = container!.querySelectorAll(".assistant-message").length;
  expect(mountedMessages).toBeGreaterThan(0);
  expect(mountedMessages).toBeLessThan(120);
  await expect.poll(() => Boolean(container!.querySelector('[data-reading-message="long-119"]'))).toBe(true);
  expect(container!.querySelector(".assistant-thread__history-control")).toBeNull();
  const textarea = container!.querySelector<HTMLTextAreaElement>("textarea")!;
  expect(textarea).toBeTruthy();
  const expectNoProjection = () => {
    expect({ ...projectionMetrics }).toEqual({ full: 0, incremental: 0, visits: 0 });
  };
  resetProjectionMetrics();
  for (let index = 1; index <= 45; index++) typeMessage("草稿" + "x".repeat(index));
  expect(textarea.value).toBe("草稿" + "x".repeat(45));
  expectNoProjection();

  resetProjectionMetrics();
  flushSync(() => {
    textarea.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true }));
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(textarea, "组合草稿");
    textarea.dispatchEvent(new CompositionEvent("compositionupdate", { bubbles: true, data: "组合草稿" }));
    textarea.dispatchEvent(new CompositionEvent("compositionend", { bubbles: true, data: "组合草稿" }));
    textarea.dispatchEvent(new Event("input", { bubbles: true }));
  });
  expect(textarea.value).toBe("组合草稿");
  textarea.setSelectionRange(1, 3);
  expect([textarea.selectionStart, textarea.selectionEnd]).toEqual([1, 3]);
  expect(h.workspace.read(project.id).composerDrafts["original-session"]).toBe("组合草稿");
  expect(projectionMetrics.full).toBe(0);
  expect(projectionMetrics.incremental).toBe(0);
  expect(projectionMetrics.visits).toBe(0);
  expect(button(locales["zh-CN"].agentSend).disabled).toBe(false);
});

for (const preset of [false, true]) test(`首条接纳时历史未返回仍保留同一正文、Composer 和视口：预设=${preset}`, async () => {
  let accept!: (value: unknown) => void;
  const accepted = new Promise(resolve => { accept = resolve; });
  let read!: (page: AgentEventPage) => void;
  const history = new Promise<AgentEventPage>(resolve => { read = resolve; });
  let finishRange = () => {};
  const gate = new Promise<void>(resolve => { finishRange = resolve; });
  const h = await surface(null, catalog(true), () => history, { emptyQueue: true, send: () => accepted,
    readContent: async args => {
      await gate;
      return { ...args, value: "首条连续输入", nextOffset: null, totalBytes: 18, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 };
    } });
  click("打开空白会话");
  if (!preset) typeMessage("首条连续输入");
  const composer = container!.querySelector("textarea");
  const viewport = container!.querySelector(".assistant-thread__viewport");
  click(preset ? "发送预设首条" : locales["zh-CN"].agentSend);
  await expect.poll(() => container!.querySelectorAll(".assistant-message--user").length).toBe(1);
  const input = container!.querySelector(".assistant-message--user")!;
  const bubble = input.querySelector(".assistant-message__user-bubble")!;
  expect(bubble.hasAttribute("data-awaiting-transcript")).toBe(true);
  if (preset) click("预设首条");
  const session = bound();
  accept({ code: 0, message: "", data: { session, eventCount: 1 } });
  await expect.poll(() => h.workspace.read(project.id).chatSurface.kind).toBe("established");
  expect(container!.querySelector("textarea")).toBe(composer);
  expect(container!.querySelector(".assistant-thread__viewport")).toBe(viewport);
  expect(container!.querySelector(".assistant-message--user")).toBe(input);
  expect(input.textContent).toContain("首条连续输入");
  expect(bubble.hasAttribute("data-awaiting-transcript")).toBe(true);
  expect(container!.querySelector(".agent-history__loading")).toBeNull();
  expect(container!.querySelector(".session-message-queue__body")).toBeNull();
  const sends = h.calls.filter(call => call.command === "start_and_send_agent_message");
  expect(sends).toHaveLength(1);
  const turnId = stringArgument(sends[0]!.args, "turnId");
  const eventId = `user:${turnId}`;
  const reply = sessionEventFixture({ eventId: `assistant:${turnId}`, sequence: 1, kind: "assistantMessage", content: "首条回复" });
  if (!preset) {
    const held = h.scope.store.getState().sessions.queueFeedback[session.id]!.submissions[turnId]!;
    flushSync(() => publishHistory(h.scope, historyIdentity(session), current => ({ ...current, events: [reply] })));
    await expect.poll(() => container!.querySelector(`[data-reading-message="${reply.eventId}"]`)?.textContent).toContain("首条回复");
    flushSync(() => publishSessionQueue(h.scope, session.id, { paused: false, error: null, messages: [
      { turnId, state: "dispatched", revision: 2, transcriptSequence: 7, input: { ...held.input, content: "", images: [] } },
    ] }));
    expect(bubble.hasAttribute("data-awaiting-transcript")).toBe(false);
    expect(Array.from(container!.querySelectorAll("[data-reading-message]"), node => node.getAttribute("data-reading-message"))).toEqual([eventId, reply.eventId]);
  }
  if (!preset) {
    flushSync(() => publishHistory(h.scope, historyIdentity(session), current => ({ ...current, events: [
      sessionEventFixture({ eventId, sequence: 0, kind: "userMessage", source: "composer", content: "", parts: [],
        contentRange: { eventId, field: "content", inlineBytes: 0, totalBytes: 18, upstreamTruncated: false, historySnapshotGeneration: 1, revision: 0 } }),
      reply] })));
    expect(container!.querySelector(".assistant-message__user-bubble")).toBe(bubble);
    expect(bubble.textContent).toContain("首条连续输入");
    expect(bubble.querySelector("[data-auto-read]")).not.toBeNull();
    await expect.poll(() => h.calls.some(call => call.command === "read_agent_content")).toBe(true);
    finishRange();
    await expect.poll(() => h.scope.store.getState().sessions.histories[historyIdentity(session)]?.events[0]?.content).toBe("首条连续输入");
  }
  read({ ...historyPage(), messages: [sessionEventFixture({ eventId, sequence: 0, kind: "userMessage",
    ...(preset ? { source: "sdable", ...predefinedMessageFields({ title: "预设首条", content: "首条连续输入" }, eventId) }
      : { source: "composer", content: "首条连续输入" }) }), reply] });
  await expect.poll(() => h.scope.store.getState().sessions.queueFeedback[session.id]?.submissions[turnId]).toBeUndefined();
  await expect.poll(() => bubble.hasAttribute("data-awaiting-transcript")).toBe(false);
  expect(container!.querySelectorAll(".assistant-message__user-bubble")).toHaveLength(1);
  expect(container!.querySelector(".assistant-message__user-bubble")).toBe(bubble);
  if (preset) expect(bubble.querySelector("button")?.getAttribute("aria-expanded")).toBe("true");
});

test("首条入队尚未生成回合时，暂停保留消息并结束准备提示，恢复派发后再显示", async () => {
  const session = bound();
  const h = await surface(null, catalog(true), () => ({ ...historyPage(), messages: [] }), { emptyQueue: true,
    send: () => ({ code: 0, message: "", data: { session, eventCount: 1 } }) });
  click("打开空白会话");
  typeMessage("暂停后可恢复的首条");
  click(locales["zh-CN"].agentSend);
  const preparing = locales["zh-CN"].agentPreparingTurn;
  await expect.poll(() => container!.textContent).toContain(preparing);
  const turnId = stringArgument(h.calls.find(call => call.command === "start_and_send_agent_message")!.args, "turnId");
  const input = h.scope.store.getState().sessions.queueFeedback[session.id]!.submissions[turnId]!.input;
  const update = (state: "suspended" | "dispatching" | "uncertain", revision: number) => flushSync(() => publishSessionQueue(h.scope, session.id, {
    paused: state !== "dispatching", error: null, messages: [{ turnId, input, state, revision, transcriptSequence: 1 }],
  }));
  update("suspended", 2);
  await expect.poll(() => container!.textContent).toContain("已暂停");
  expect(container!.textContent).toContain("暂停后可恢复的首条");
  expect(button("恢复旧消息").disabled).toBe(false);
  expect(container!.textContent).not.toContain(preparing);
  update("dispatching", 3);
  await expect.poll(() => container!.textContent).toContain(preparing);
  update("uncertain", 4);
  await expect.poll(() => container!.textContent).toContain("投递结果待确认");
  expect(container!.textContent).not.toContain(preparing);
});

test.each(["registered", "early", "late"])("首条回执前立即停止只取消点击时的回合，Host 登记时序 %s", async timing => {
  let accept!: (value: unknown) => void, answer!: (value: boolean) => void;
  const receipt = new Promise(resolve => { accept = resolve; });
  const firstStop = new Promise<boolean>(resolve => { answer = resolve; });
  const h = await surface(null, catalog(true), undefined, { emptyQueue: true, send: (command, args) => {
    if (command === "start_and_send_agent_message") return receipt;
    if (command === "cancel_agent_turn") return args.sessionId === args.targetTurnId ? firstStop : true;
    throw new Error(`Unexpected ${command}`);
  } });
  click("打开空白会话");
  typeMessage("发送后立即停止");
  click(locales["zh-CN"].agentSend);
  await expect.poll(() => container!.querySelector(".assistant-composer__stop")).toBeTruthy();
  const targetTurnId = stringArgument(h.calls.find(call => call.command === "start_and_send_agent_message")!.args, "turnId");
  const target = { projectId: project.id, targetTurnId };
  const stops = () => h.calls.filter(call => call.command === "cancel_agent_turn").map(call => call.args);
  click(locales["zh-CN"].agentStop);
  click(locales["zh-CN"].agentStop);
  await expect.poll(stops).toEqual([{ ...target, sessionId: targetTurnId }]);
  if (timing !== "late") { answer(timing === "registered"); await painted(); }
  const session = bound();
  accept({ code: 0, message: "", data: { session, eventCount: 1 } });
  await expect.poll(() => h.workspace.read(project.id).chatSurface.kind).toBe("established");
  if (timing === "late") { click("打开空白会话"); answer(false); }
  await painted();
  expect(stops()).toEqual([{ ...target, sessionId: targetTurnId }, ...(timing === "registered" ? [] : [{ ...target, sessionId: session.id }])]);
  expect(h.unexpected).toEqual([]);
});

for (const newerDraft of [false, true]) test(`首条真实未接纳仅在Composer可恢复时清理气泡：较新草稿=${newerDraft}`, async () => {
  let reject!: (value: unknown) => void;
  const receipt = new Promise(resolve => { reject = resolve; });
  const h = await surface(null, catalog(true), undefined, { emptyQueue: true, send: () => receipt });
  click("打开空白会话");
  typeMessage("原始失败消息");
  click(locales["zh-CN"].agentSend);
  await expect.poll(() => container!.querySelector(".assistant-message--user")?.textContent).toContain("原始失败消息");
  if (newerDraft) typeMessage("新的草稿不能覆盖");
  reject({ kind: "notAdmitted", reason: "applicationClosing" });
  const textarea = () => container!.querySelector<HTMLTextAreaElement>("textarea")!;
  if (newerDraft) {
    await expect.poll(() => container!.querySelector('[aria-label="消息失败，查看详情"]')).toBeTruthy();
    expect(textarea().value).toBe("新的草稿不能覆盖");
    expect(container!.querySelector(".assistant-message--user")?.textContent).toContain("原始失败消息");
  } else {
    await expect.poll(() => textarea().value).toBe("原始失败消息");
    expect(container!.querySelector(".assistant-message--user")).toBeNull();
  }
  expect(h.calls.filter(call => call.command === "start_and_send_agent_message")).toHaveLength(1);
});

test("历史读取未返回时空闲发送原位显示且不等待历史派发", async () => {
  let receive!: () => void;
  const receipt = new Promise<void>(resolve => { receive = resolve; });
  const session = bound();
  const h = await surface(session, catalog(true), () => new Promise(() => {}), { emptyQueue: true, send: () => receipt });
  await expect.poll(() => h.reads().length).toBeGreaterThan(0);
  typeMessage("历史延迟仍然发送");
  const composer = container!.querySelector("textarea");
  click(locales["zh-CN"].agentSend);
  await expect.poll(() => h.calls.filter(call => call.command === "enqueue_session_message").length).toBe(1);
  await expect.poll(() => container!.querySelector(".assistant-message--user")?.textContent).toContain("历史延迟仍然发送");
  expect(container!.querySelector(".session-message-queue__body")).toBeNull();
  expect(container!.querySelector("textarea")).toBe(composer);
  receive();
  await expect.poll(() => Object.values(h.scope.store.getState().sessions.queueFeedback[session.id]?.submissions ?? {})
    .some(submission => submission.phase === "accepted")).toBe(true);
  expect(container!.querySelector(".assistant-message--user")?.textContent).toContain("历史延迟仍然发送");
  expect(container!.querySelector(".assistant-message--user")?.textContent).not.toContain("已接收");
});

test("Turn 结束后正文持续可读且复制按钮旁没有轮次刷新入口", async () => {
  const session = bound();
  const answer = "已完成的回答正文";
  const page: AgentEventPage = { ...historyPage(), messages: [
    sessionEventFixture({ eventId: "answer", sequence: 1, kind: "assistantMessage", content: answer,
      parts: [messagePartFixture({ id: "answer-text", kind: "text", status: "complete", text: answer })] }),
  ] };
  const h = await surface(session, catalog(true), () => page, { settledTurns: true });
  await expect.poll(() => container!.textContent).toContain(answer);
  const copy = container!.querySelector(".assistant-message__copy");
  expect(copy).toBeTruthy();
  expect(container!.textContent).not.toContain("刷新当前轮次");
  expect(container!.textContent).not.toContain("部分对话更新未能显示");
  expect(h.unexpected).toEqual([]);
});

test("收到持久运行 Turn 后空输入可停止，Enter 默认 Steering 当前轮", async () => {
  const session = bound();
  const turn = agentTurnFixture({ id: "active-core-turn", sessionId: session.id, eventId: "active-core-output",
    phase: "streaming", status: "running", outcome: null, startedAtMs: Date.now() - 1_000 });
  const page = { ...historyPage(), messages: [sessionEventFixture({ eventId: turn.eventId,
    sequence: 1, kind: "assistantMessage", content: "正在输出", parts: [messagePartFixture({ id: "stream", kind: "text", status: "running", text: "正在输出" })] })] };
  const h = await surface(session, catalog(true), () => page, { emptyQueue: true, runningTurn: turn, steering: true,
    send: () => ({ outcome: "steered" }) });
  const { agentStop, agentSend } = locales["zh-CN"];
  await expect.poll(() => container!.querySelector(`button[aria-label="${agentStop}"]`)).toBeTruthy();
  expect(h.scope.store.getState().sessions.activeTurns).toEqual({});
  expect(container!.querySelector(`button[aria-label="${agentSend}"]`)).toBeNull();
  click(agentStop);
  await expect.poll(() => h.calls.filter(call => call.command === "cancel_agent_turn")).toEqual([
    { command: "cancel_agent_turn", args: { sessionId: session.id } },
  ]);
  typeMessage("转向当前回答");
  await expect.poll(() => button(agentSend).disabled).toBe(false);
  const input = container!.querySelector("textarea")!;
  input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await expect.poll(() => h.calls.find(call => call.command === "enqueue_session_message")?.args.turnId).toMatch(/^turn:/);
  expect(h.calls.find(call => call.command === "enqueue_session_message")?.args).not.toHaveProperty("steering");
  await expect.poll(() => container!.querySelector(".assistant-message--user")?.textContent).toContain("转向当前回答");
  expect(container!.querySelector(".session-message-queue__body")).toBeNull();
  expect(container!.querySelector(`button[aria-label="${agentStop}"]`)).toBeTruthy();
});

test("当前 Session 已结算时，侧栏滞后的活动标记不保留停止动作", async () => {
  const session = bound();
  const turn = agentTurnFixture({ id: "settled-core-turn", sessionId: session.id, eventId: "settled-core-output",
    phase: "terminal", status: "completed", outcome: "completed" });
  const h = await surface(session, catalog(true), undefined, { emptyQueue: true, runningTurn: turn, sidebarActive: true });
  await expect.poll(() => h.scope.store.getState().sessions.turns[session.id]?.latest?.id).toBe(turn.id);
  const { agentStop, agentSend } = locales["zh-CN"];
  expect(container!.querySelector(`button[aria-label="${agentStop}"]`)).toBeNull();
  expect(button(agentSend).disabled).toBe(true);
});
