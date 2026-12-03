import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { getProjectionSignal } from "../../actions/subscriptions";
import { WorkRoundControlContext } from "./WorkRoundControlContext";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { agentSessionFixture, changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { projectScopes } from "../../lib/desktop";
import { useSessionNavigation } from "./useSessionNavigation";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { ChangeWorkspaceSurface } from "./ChangeWorkspaceSurface";
import { SessionViews } from "./SessionViews";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import "../../styles/app.scss";

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   container = undefined; clearMocks(); });

test.each([false, true])("历史 worker 在 Header 下显示非阻断警告（嵌入：%s）", async (embedded) => {
  const projectId = crypto.randomUUID();
  const change = changeFixture({ id: "change", projectId, stage: "Running" });
  const worker = (id: string) => agentSessionFixture({ id, projectId, adapter: "codex", status: "disconnected",
    subject: { kind: "change", changeId: change.id } });
  const old = worker("old-worker"), current = worker("current-worker");
  mockIPC((command, args) => {
    if (command === "get_work_round_projection") return { round: null, history: [] };
    if (command !== "get_session_navigation_projection") throw new Error(`Unexpected ${command}`);
    const historical = (args as { sessionId: string }).sessionId === old.id;
    return { session: historical ? old : current, sessionViews: [], eventCount: 1, unreadCount: 0,
      activeTurn: false, workRound: { historical, commandsIntercepted: historical } };
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  container.style.cssText = "width:420px;height:480px";

  const noop = () => {};
  const render = async (session: typeof old) => {
    const discussion = <ProjectChatWorkspace projectId={projectId} embedded={embedded}
      chatSurface={{ kind: "established", sessionId: session.id }} selectedSession={session} changes={[change]}
      t={locales["zh-CN"]} locale="zh-CN" sending={false} archivingSessionId={null}
      content={<textarea aria-label="普通对话" />} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop} />;
    (await renderReact(embedded ? <ChangeWorkspaceSurface view="chat"
      header={<header className="workspace-page-header">Change</header>} stages={null}
      detail={null} discussion={discussion} preview={null} /> : discussion, { container: container! }));
  };
  const warning = () => container!.querySelector<HTMLElement>(".chat-workspace__warning");
  await render(old);
  await expect.poll(() => warning()?.textContent).toContain("ready/blocker 命令会被拦截，不会推进当前轮次");
  const banner = warning()!;
  expect(banner.getAttribute("role")).toBe("status");
  expect(banner.querySelector("svg")).not.toBeNull();
  const header = container.querySelector(".workspace-page-header")!.getBoundingClientRect();
  const conversation = container.querySelector(".chat-workspace__conversation")!;
  const bounds = banner.getBoundingClientRect();
  expect(bounds.top).toBeGreaterThanOrEqual(header.bottom - 1);
  expect(bounds.bottom).toBeLessThanOrEqual(conversation.getBoundingClientRect().top + 1);
  expect(bounds.width).toBeCloseTo(conversation.getBoundingClientRect().width);
  expect(getComputedStyle(banner).backgroundColor).not.toBe(getComputedStyle(conversation).backgroundColor);
  const composer = container.querySelector("textarea")!;
  await userEvent.type(composer, "继续对话");
  expect(composer.value).toBe("继续对话");
  await render(current);
  await expect.poll(() => projectScopes.scope(projectId).store.getState().sessions.navigation[current.id]?.value?.workRound?.historical).toBe(false);
  expect(warning()).toBeNull();
});

test("only a visible bound worker or reviewer reads Coordinator history", async () => {
  const projectId = crypto.randomUUID();
  const change = changeFixture({ id: "change", projectId, stage: "Running" });
  const session = (id: string, related = true) => agentSessionFixture({
    id, projectId, adapter: "codex", status: "disconnected",
    subject: related ? { kind: "change", changeId: change.id } : null,
  });
  const worker = session("worker"), reviewer = session("reviewer");
  const global = session("global", false);
  const rows = new Map([worker, reviewer, global].map(row => [row.id, row]));
  const bound = new Set([reviewer.id]);
  const navigationReads: string[] = [];
  let historyReads = 0;
  const readRoundIds: Array<string[] | undefined> = [];
  const round = {
    roundId: "round", ordinal: 0, role: "reviewer", expectedOutcome: "formalReview",
    workerSessionId: worker.id, reviewSessionId: reviewer.id, submissionId: null, submissionStatus: null,
    outcome: null, createdAtMs: 1, closedAtMs: null,
  };
  mockIPC((command, args) => {
    if (command === "get_session_navigation_projection") {
      const { sessionId } = args as { sessionId: string };
      navigationReads.push(sessionId);
      return { session: rows.get(sessionId), sessionViews: [], eventCount: 1, unreadCount: 0, activeTurn: false,
        workRound: bound.has(sessionId) ? { historical: false, commandsIntercepted: false } : null };
    }
    if (command === "get_work_round_projection") {
      const request = args as { projectId: string; changeId: string; roundIds?: string[] };
      expect(request.projectId).toBe(projectId);
      expect(request.changeId).toBe(change.id);
      readRoundIds.push(request.roundIds);
      historyReads++;
      return { round, history: [round] };
    }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const noop = () => {};
  const render = async (selectedSession: typeof worker, active = true) => {
    const conversation = <ProjectChatWorkspace projectId={projectId} active={active} chatSurface={{ kind: "established", sessionId: selectedSession.id }}
      selectedSession={selectedSession} changes={[change]} t={locales["zh-CN"]} locale="zh-CN" sending={false} archivingSessionId={null}
      content={<div className="assistant-thread__viewport" />}
      onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onOpenPreview={noop} onArchive={noop} />;
    (await renderReact(selectedSession === worker ? conversation :
      <WorkRoundControlContext.Provider value={{ scope: { projectId, changeId: change.id, revision: 1 },
        value: null, error: null, busy: false, stopping: false, stopError: null, toggle: async () => {}, stopExecution: async () => {} }}>
        {conversation}
      </WorkRoundControlContext.Provider>, { container: container! }));
  };
  const publish = (boundSessionId?: string, revision = getProjectionSignal().revision + 1) => emit("sdable-projection-invalidated", {
    projectId, resourceId: change.id, domain: "change", coordinatorOnly: true,
    revision, workRoundHistory: { boundSessionId, roundIds: ["round"] },
  });
  const track = () => container!.querySelector(".work-round-progress");
  await render(worker);
  await expect.poll(() => navigationReads).toEqual(["worker"]);
  await publish(reviewer.id);
  expect(navigationReads).toEqual(["worker"]);
  expect(historyReads).toBe(0);
  expect(track()).toBeNull();

  bound.add(worker.id);
  await publish(worker.id);
  await expect.poll(track).not.toBeNull();
  expect(container!.querySelector(".work-round-blocker")).toBeNull();
  expect(navigationReads).toEqual(["worker", "worker"]);
  expect(historyReads).toBe(1);

  await render(worker, false);
  await publish();
  expect(historyReads).toBe(1);
  expect(track()).toBeNull();

  await render(reviewer);
  await expect.poll(track).not.toBeNull();
  expect(historyReads).toBe(2);
  await publish();
  await expect.poll(() => historyReads).toBe(3);
  expect(readRoundIds).toEqual([undefined, undefined, ["round"]]);
  await publish(undefined, getProjectionSignal().revision);
  expect(historyReads).toBe(3);

  await render(global);
  await expect.poll(() => navigationReads.at(-1)).toBe("global");
  await publish();
  expect(historyReads).toBe(3);
  expect(track()).toBeNull();
});


test("a registered revision opens from its source Session immediately and after reopening at a later stage", async () => {
  const projectId = "session-owned-definition";
  const scope = projectScopes.scope(projectId);
  const changeId = "shared-change";
  const source = agentSessionFixture({ id: "source", projectId, adapter: "codex", status: "disconnected", subject: { kind: "change", changeId } });
  const sibling = agentSessionFixture({ id: "sibling", projectId, adapter: "codex", status: "disconnected", subject: { kind: "change", changeId } });
  const revision: AgentInteractionRequest = {
    projectId, sessionId: source.id, requestId: "exact-revision", turnId: "running-turn",
    revision: 0, processed: false, presentation: "blocker",
    payload: { kind: "definitionRevision", arguments: {
      proposalRevision: 5, proposalFingerprint: "exact-fingerprint", submissionFingerprint: "submitted",
    } },
    definitionProposal: { description: "精确持久修订正文",
      actionable: true, unavailableReason: null },
  };
  const siblingRevision: AgentInteractionRequest = { ...revision, sessionId: sibling.id, requestId: "sibling-revision",
    payload: { kind: "definitionRevision", arguments: {
      proposalRevision: 6, proposalFingerprint: "sibling-fingerprint", submissionFingerprint: "sibling-submission",
    } },
    definitionProposal: { ...revision.definitionProposal!, description: "另一会话的修订正文" } };
  let registered = false;
  let siblingHasRevision = false;
  let closed = false;
  let sequence = 0;
  let loaded = 0;
  mockIPC((command, input) => {
    const args = input as { sessionId?: string; changeId?: string };
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "get_session_navigation_projection") {
      const session = args.sessionId === source.id ? source : sibling;
      const hasRevision = session === source ? registered : siblingHasRevision;
      return { session, sessionViews: hasRevision ? ["definition-plan"] : [],
        activeTurn: !closed, eventCount: 1, unreadCount: 0 };
    }
    if (command === "read_session_realtime_snapshot") {
      expect(args.changeId == null).toBe(true);
      loaded++;
      const item = closed ? { ...revision, processed: true, definitionProposal: { ...revision.definitionProposal!, actionable: false, unavailableReason: "已处理" } } : revision;
      const interactions = [...(registered ? [item] : []), ...(siblingHasRevision ? [siblingRevision] : [])];
      return { ...sessionRealtimeSnapshot({ sessionId: args.sessionId ?? null, interactions, sequence }),
        definition: { sessionRevision: registered && args.sessionId === source.id ? 1 : 0, changeRevision: 0 } };
    }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });

  function Surface({ id }: { id: string }) {
    const navigation = useSessionNavigation(scope, id);
    return <ChatWorkspace sessionViews={navigation.value?.sessionViews ?? []} scope="change" changeContext={null}
      title={id} chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established"
      archiveDisabled={false} archiveLabel="归档">
      <SessionViews definition={{ identity: id, locale: "zh-CN", renderActions: () => null,
        revisionSource: { projectId, sessionId: id }, currentRevisionNumber: closed ? undefined : 5 }}>
        <span>{navigation.value?.session.id}</span>
      </SessionViews>
    </ChatWorkspace>;
  }
  container = document.body.appendChild(document.createElement("div"));

  const show = async (id: string, key = id) => (await renderReact(<Surface key={key} id={id} />, { container: container! }));
  const entry = () => container!.querySelector<HTMLButtonElement>(".definition-plan-entry button");
  const readRevision = async (description = "精确持久修订正文") => {
    await userEvent.click(entry()!);
    const descriptionTab = [...document.querySelectorAll<HTMLButtonElement>('dialog [role="tab"]')].find(tab => tab.textContent === "描述");
    if (descriptionTab) await userEvent.click(descriptionTab);
    await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain(description));
  };
  await show(source.id);
  await vi.waitFor(() => expect(container!.textContent).toContain(source.id));
  await vi.waitFor(() => expect(loaded).toBeGreaterThan(0));
  expect(entry()).toBeNull();

  registered = true;
  await emit("sdable-session-realtime", { epoch: "fixture-epoch", sequence: ++sequence, kind: "interaction",
    projectId, sessionId: source.id, changeId, entityId: revision.requestId, payload: revision });
  await emit("sdable-session-realtime", { epoch: "fixture-epoch", sequence: ++sequence, kind: "definition",
    projectId, sessionId: source.id, changeId, entityId: revision.requestId,
    payload: { sessionRevision: 1, changeRevision: 1, cause: "revisionRegistration", materialRef: revision.requestId } });
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  expect(document.querySelector("dialog")).toBeNull();
  await readRevision();

  await show(sibling.id);
  await vi.waitFor(() => expect(container!.textContent).toContain(sibling.id));
  expect(entry()).toBeNull();
  expect(document.querySelector("dialog")).toBeNull();

  siblingHasRevision = true;
  await show(sibling.id, "reopen-sibling");
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await readRevision("另一会话的修订正文");
  expect(document.querySelector("dialog")?.textContent).not.toContain("精确持久修订正文");

  closed = true;
  await cleanupReact();
  document.body.append(container!);
  await show(source.id);
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await readRevision();
  expect(document.querySelector("dialog")?.textContent).not.toContain("确认采纳");
});
