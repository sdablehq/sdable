import { beforeEach, afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { flushSync } from "react-dom";
import { render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import type { AgentSession } from "../../../apps/desktop/src/types/session";
import { changeQueries } from "../../../apps/desktop/src/state/project/changeQueries";
import { createWorkspaceStore } from "../../../apps/desktop/src/state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../../apps/desktop/src/state/workspace/useWorkspaceStore";
import { EvidenceReviewScope } from "../../../apps/desktop/src/features/evidence/EvidenceReviewScope";
import { ProjectSessionRail } from "../../../apps/desktop/src/features/projects/ProjectSessionRail";
import { ProjectChatWorkspace } from "../../../apps/desktop/src/features/projects/ProjectChatWorkspace";
import { ChangeWorkspaceSurface } from "../../../apps/desktop/src/features/projects/ChangeWorkspaceSurface";
import { ChangeDetailWorkspace, type ChangeDetailViewState } from "../../../apps/desktop/src/features/projects/ChangeDetailWorkspace";
import { ChangeDefinitionSection } from "../../../apps/desktop/src/features/projects/ChangeDefinitionSection";
import { ChangeCodeReviewSummary } from "../../../apps/desktop/src/features/evidence/ChangeCodeReviewSummary";
import { ChangeDefinitionSpecsContent } from "../../../apps/desktop/src/features/definition/ChangeDefinitionSpecsContent";
import { ChangeRuntimePanel } from "../../../apps/desktop/src/features/projects/ChangeRuntimePanel";
import { ExecutionDecisions } from "../../../apps/desktop/src/features/projects/ExecutionDecisions";
import { getChangeProjection } from "../../../apps/desktop/src/lib/desktop";
import type { ChangeProjection, WorkRoundListSummary } from "../../../apps/desktop/src/types/projection";
import type { HistoryNodePage, HistoryPage, HistoryEvent } from "../../../apps/desktop/src/types/history";
import "../../../apps/desktop/src/styles/app.scss";
import { observeRoundProgressReads } from "./round-progress-read-observation";

const endpoint = import.meta.env.VITE_ROUND_PROGRESS_HOST as string | undefined;
const t = locales["zh-CN"];
const noop = () => {};

let container: HTMLDivElement | undefined;
let projectId: string;
let observation: ReturnType<typeof observeRoundProgressReads> | undefined;
afterEach(async () => {
  if (observation) {
    observation.stop();
    const value = { step: "readBoundaryDiagnostics", records: observation.records };
    console.log(JSON.stringify(value));
    await host("observe", { value });
    observation = undefined;
  }
});
beforeEach(() => async () => {
  if (projectId) changeQueries.releaseProject(projectId);
  await page.viewport(800, 600);
});

async function host<T = unknown>(operation: string, args: object = {}): Promise<T> {
  const response = await fetch(endpoint!, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ operation, ...args }) });
  expect(response.ok).toBe(true);
  return response.json() as Promise<T>;
}

test.skipIf(!endpoint)("同次正式Reviewer绑定结算驱动共享聊天、Rail、两轮节点与持久历史回读", async () => {
  await page.viewport(1280, 720);
  const context = await host<{ projectId: string; changeId: string; sessions: AgentSession[]; boundaries: object }>("context");
  projectId = context.projectId;
  const { changeId, sessions } = context;
  const first = sessions[0]!, next = sessions[1]!, ordinary = sessions[2]!;
  const reads: Array<{ command: string; args: unknown; response?: unknown; browserRequestId: number }> = [];
  const selected: string[] = [];
  mockIPC(async (command, args) => {
    const record: typeof reads[number] = { command, args, browserRequestId: reads.length + 1 };
    reads.push(record);
    observation?.record("browserReadStarted", { command, args, browserRequestId: record.browserRequestId });
    const response = await host("read", { command, args, browserRequestId: record.browserRequestId });
    record.response = response;
    observation?.record("browserResponseParsed", record);
    return response;
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore(); workspace.selectProject(projectId);
  let choose: (session: AgentSession) => void = noop;
  let show: (active: boolean) => void = noop;
  let addReviewer: (session: AgentSession) => void = noop;
  let openDetail: (projection: ChangeProjection) => void = noop;
  function Harness() {
    const [session, select] = useState(first);
    const [knownSessions, setKnownSessions] = useState(sessions);
    const [revision, setRevision] = useState(0);
    addReviewer = reviewer => { sessions.push(reviewer); setKnownSessions([...sessions]); setRevision(value => value + 1); };
    const [active, setActive] = useState(true);
    const [view, setView] = useState<"chat" | "detail">("chat");
    const [detail, setDetail] = useState<ChangeProjection | null>(null);
    const [detailState, setDetailState] = useState<ChangeDetailViewState>({ activeTab: "definition", scrollTop: 0 });
    openDetail = projection => { setDetail(projection); setRevision(value => value + 1); setView("detail"); };
    const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
    choose = select; show = setActive;
    return <WorkspaceStoreContext.Provider value={workspace}>
      <ProjectSessionRail projectId={projectId} activeSpace="changes" behaviorSpace={null}
        sessions={knownSessions} initializedSessions={knownSessions} behaviorSessions={[]}
        selectedChangeId={changeId} connectedSessionId={session.id} changeOrder={[]} sessionOrder={{}} collapsedChanges={collapsed} expandedChanges={{}} t={t}
        intentReady={() => true} agentConfigurationRequired={false} onConfigureAgent={noop}
        openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop} selectOverallSession={noop}
        selectProjectSession={noop} selectRailChange={noop}
        selectRailSession={(_change, id) => { selected.push(id); select(sessions.find(row => row.id === id)!); }}
        toggleCollapsed={(id, value) => setCollapsed(current => ({ ...current, [id]: !value }))} toggleExpanded={noop}
        startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop}
        startNewSessionPointer={noop} moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      <section className="live-main"><EvidenceReviewScope projectId={projectId} changeId={changeId} revision={revision} locale="zh-CN"><ChangeWorkspaceSurface view={view} stages={null} preview={null}
        detail={detail && <ChangeDetailWorkspace changeId={changeId} stage={detail.change.stage}
          viewState={detailState} onViewStateChange={setDetailState} tabLabels={{ definition: "定义", requirements: "需求与验收", runtime: "运行", history: "记录" }} labels={{ stageBook: t.detailStageBook, sections: t.detailSections }}
          sections={[
            { id: "definition", label: "定义", content: <ChangeDefinitionSection change={detail.change} locale="zh-CN" t={t} editable={false} runtimeSelectionEditable={false} readOnly previewEnabled={false}
              description={{ editing: false, value: detail.change.description, onChange: noop, actions: null }} target={{ editing: false, value: detail.change.destinationRef ?? "", defaultRef: "main", options: ["main"], onChange: noop, actions: null }}
              principles={{ items: [], saving: false, onChange: noop }} context={{ actions: null, content: null }} refine={{ disabled: true, onRequest: noop }} servicesRevision={0} onServicesChanged={noop} /> },
            { id: "requirements", label: "需求与验收", content: <><ChangeCodeReviewSummary change={detail.change} /><ChangeDefinitionSpecsContent change={detail.change} locale="zh-CN" t={t} /></> },
            { id: "runtime", label: "运行", content: <ChangeRuntimePanel change={detail.change} runtime={detail} active={view === "detail" && detailState.activeTab === "runtime"} services={[]} workspacePath={detail.workspacePath} revealingWorkspace={false} onOpenWorkspace={noop} t={t} locale="zh-CN" /> },
            { id: "history", label: "记录", content: <ExecutionDecisions change={detail.change} locale="zh-CN" active={view === "detail" && detailState.activeTab === "history"} onOpenSession={id => { selected.push(id); select(sessions.find(row => row.id === id)!); setView("chat"); }} /> },
          ]} />}
        header={<header className="detail-workspace__header workspace-page-header"><h2 className="workspace-entity-title">Live Host evidence</h2></header>}
        discussion={<ProjectChatWorkspace embedded projectId={projectId} active={active && view === "chat"} chatSurface={{ kind: "established", sessionId: session.id }} selectedSession={session}
        changes={[{ id: changeId, title: "Live Host evidence" }]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
        content={<textarea aria-label="Message" />} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop} />} /></EvidenceReviewScope></section>
      <section className="live-ordinary"><ProjectChatWorkspace projectId={projectId} chatSurface={{ kind: "established", sessionId: ordinary.id }} selectedSession={ordinary}
        changes={[{ id: changeId, title: "Live Host evidence" }]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
        content={<p>Ordinary Session</p>} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop} /></section>
      <section className="live-hidden" hidden><ProjectChatWorkspace projectId={projectId} active={false} chatSurface={{ kind: "established", sessionId: first.id }} selectedSession={first}
        changes={[{ id: changeId, title: "Live Host evidence" }]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
        content={<p>Hidden bound Session</p>} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop} /></section>
    </WorkspaceStoreContext.Provider>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.className = "board-shell";
  container.style.cssText = "display:grid;grid-template-columns:260px 1fr 200px;width:1000px;height:650px";
  observation = observeRoundProgressReads(projectId, container);

  await renderReact(<Harness />, { container: container! });
  const historyReads = () => reads.filter(read => read.command === "get_work_round_projection");
  const navigation = () => reads.filter(read => read.command === "get_session_navigation_projection");
  const track = () => container!.querySelector(".live-main .work-round-progress");
  const current = () => track()?.querySelector("[aria-current='step']");
  const summary = () => container!.querySelector<HTMLButtonElement>(".chat-change-group__work-round");
  const observe = (step: string) => host("observe", { value: { step, boundaries: context.boundaries,
    historyReads: historyReads(), navigation: navigation(), selected,
    railText: summary()?.textContent, railAccessibleName: summary()?.getAttribute("aria-label"),
    sharedHeader: container!.querySelector(".live-main .workspace-page-header")?.outerHTML,
    reviewerThread: container!.querySelector(".live-main .subagent-detail__thread")?.textContent,
    railRows: [...container!.querySelectorAll(".global-work-item__title")].map(element => element.textContent),
    currentNode: current()?.getAttribute("aria-label"), nodes: track()?.querySelectorAll(".work-round-node").length ?? 0,
    ordinaryNodes: container!.querySelectorAll(".live-ordinary .work-round-node").length,
    hiddenNodes: container!.querySelectorAll(".live-hidden .work-round-node").length } });
  type Event = { revision: number; workRoundHistory?: { roundIds: string[]; boundSessionId?: string };
    workRoundSummary?: { status?: { working: boolean }; summary?: WorkRoundListSummary | null } };
  const railReads = () => reads.filter(read => read.command === "get_session_rail_changes").length;
  const publish = async (handoff?: { binding: string; previous: string; right: string }) => {
    const events = await host<Event[]>("events");
    const before = railReads();
    let observed = false;
    for (const event of events) {
      await emit("sdable-projection-invalidated", event);
      const facts = event.workRoundSummary?.summary;
      if (!handoff || facts?.latestSessionId !== handoff.binding || facts.working) continue;
      expect(facts.lastActiveSessionId).toBe(handoff.previous);
      await expect.poll(() => summary()?.textContent).toBe(`交接中 ${handoff.right}`);
      const button = summary()!;
      expect(button.closest(".chat-session-scroll")).not.toBeNull();
      expect(button.querySelector(".chat-change-group__work-round-spinner")).toBeNull();
      const clicks = selected.length;
      await userEvent.click(button);
      expect(selected.slice(clicks)).toEqual([handoff.previous]);
      expect(railReads()).toBe(before);
      await host("observe", { value: { step: "betweenBindingAndTurn", revision: event.revision, facts,
        railText: button.textContent, railHtml: button.outerHTML, selected: selected.at(-1), pageReads: railReads() - before } });
      observed = true;
    }
    if (handoff) expect(observed).toBe(true);
    return events;
  };
  await expect.poll(() => navigation().filter(read => read.response).length).toBeGreaterThan(0);
  await expect.poll(() => reads.some(read => read.command === "get_session_rail_changes" && read.response)).toBe(true);
  expect(historyReads()).toHaveLength(0); expect(track()).toBeNull();
  await observe("beforeFirstBinding");

  await host("play");
  const firstEvents = await publish();
  expect(firstEvents.some(event => event.workRoundHistory?.boundSessionId === first.id)).toBe(true);
  await expect.poll(() => current()?.getAttribute("aria-label")).toContain("实现中");
  expect(track()!.querySelectorAll(".work-round-node")).toHaveLength(1);
  expect(current()!.getAttribute("aria-label")).not.toContain("次送审");
  await expect.poll(() => summary()?.textContent).toBe("实现中 尚未送审");
  expect(historyReads()).toHaveLength(1);
  expect(container.querySelector(".live-ordinary .work-round-progress")).toBeNull();
  expect(container.querySelector(".live-hidden .work-round-progress")).toBeNull();
  await observe("firstBindingRendered");
  const boards = await host<object[]>("boards");
  expect(boards.length).toBeGreaterThan(0);
  for (const payload of boards) await emit("sdable-change-summaries-changed", payload);
  const activity = firstEvents.filter(event => event.workRoundSummary?.status);
  expect(activity.length).toBeGreaterThan(0);
  for (const payload of activity) await emit("sdable-projection-invalidated", payload);
  await new Promise(resolve => setTimeout(resolve, 50));
  expect(historyReads()).toHaveLength(1);
  await host("observe", { value: { step: "originalBoardAndTurnActivityTransportReplay", boardEvents: boards, turnActivityEvents: activity, historyReads: historyReads(), retransmission: true } });
  await userEvent.click(summary()!);
  expect(selected.at(-1)).toBe(first.id);

  const binding = await host<{ reviewer: AgentSession; receipt: { requestId: string; requesterSessionId: string; requesterTurnId: string } }>("review");
  flushSync(() => addReviewer(binding.reviewer));
  const reviewEvents = await publish({ binding: binding.reviewer.id, previous: first.id, right: "第 1 次受审" });
  expect(reviewEvents.some(event => event.workRoundHistory?.boundSessionId === binding.reviewer.id)).toBe(true);
  await expect.poll(() => summary()?.textContent).toBe("审核中 第 1 次受审");
  expect(summary()!.closest(".chat-change-running")).not.toBeNull();
  await userEvent.click(summary()!);
  expect(selected.at(-1)).toBe(binding.reviewer.id);
  await expect.poll(() => navigation().some(read => (read.args as { sessionId: string }).sessionId === binding.reviewer.id && read.response)).toBe(true);
  await expect.poll(() => current()?.getAttribute("aria-label")).toContain("reviewer");
  expect(current()!.getAttribute("aria-label")).toContain("第 1 次送审");
  await expect.poll(() => container!.querySelector(".live-main .reviewer-continuation")).not.toBeNull();
  expect(container.querySelector(".live-main textarea[aria-label='Message']")).toBeNull();
  expect(container.querySelector(".live-main .subagent-detail__task")).toBeNull();
  expect(container.querySelectorAll(".live-main .workspace-page-header")).toHaveLength(1);
  expect(container.querySelector(".live-main .chat-workspace__header")).toBeNull();
  expect(container.querySelectorAll(".live-main .workspace-entity-title")).toHaveLength(1);
  expect(container.querySelector(".live-main .workspace-page-context--session")).toBeNull();
  await userEvent.click(container.querySelector<HTMLButtonElement>(".live-main .reviewer-review-trigger")!);
  await expect.poll(() => document.querySelector(".reviewer-review-popover")).not.toBeNull();
  await userEvent.click(document.querySelector<HTMLButtonElement>(".reviewer-review-popover > header button")!);
  await observe("productionReviewerBoundAndClickedSharedChat");

  const expectSecondInterval = async () => {
    await expect.poll(() => current()?.getAttribute("aria-label")).toContain("修改中");
    const nodes = track()!.querySelectorAll(".work-round-node");
    expect(nodes).toHaveLength(2);
    expect(nodes[0]?.getAttribute("aria-label")).toContain("第 1 次送审");
    expect(nodes[1]).toBe(current());
  };
  const beforeAdvance = historyReads().length;
  const settled = await host<{ review: { sessionId: string; readyRequestId: string; result: { codebase: { approved: boolean; summary: string } } }; source: { requestId: string; requesterSessionId: string; requesterTurnId: string }; rounds: Array<{ roundId: string }> }>("advance");
  expect(settled.review.sessionId).toBe(binding.reviewer.id);
  expect(settled.review.readyRequestId).toBe(binding.receipt.requestId);
  expect(settled.source.requesterSessionId).toBe(first.id);
  expect(settled.source.requesterTurnId).toBe(binding.receipt.requesterTurnId);
  expect(settled.review.result.codebase.approved).toBe(false);
  const rotation = await publish({ binding: next.id, previous: binding.reviewer.id, right: "第 1 次受审不通过" });
  expect(rotation.some(event => event.workRoundHistory?.boundSessionId === next.id)).toBe(true);
  await expectSecondInterval();
  await expect.poll(() => summary()?.textContent).toBe("修改中 第 1 次受审不通过");
  expect(summary()!.closest(".chat-change-running")).not.toBeNull();
  expect(container.querySelector(".live-ordinary .work-round-progress")).toBeNull();
  expect(container.querySelector(".live-hidden .work-round-progress")).toBeNull();
  await expect.poll(() => historyReads().slice(beforeAdvance).every(read => read.response !== undefined)).toBe(true);
  expect(historyReads().slice(beforeAdvance).length).toBeGreaterThan(0);
  expect(historyReads().slice(beforeAdvance).every(read => Array.isArray((read.args as { roundIds?: string[] }).roundIds))).toBe(true);
  await userEvent.click(summary()!);
  expect(selected.at(-1)).toBe(next.id);
  await expect.poll(() => navigation().some(read => (read.args as { sessionId: string }).sessionId === next.id && read.response)).toBe(true);
  await expectSecondInterval();
  await observe("rotationRenderedAndClickedNewWorker");
  await userEvent.click(track()!.querySelector<HTMLButtonElement>(".work-round-node")!);
  await expect.poll(() => document.querySelector(".work-round-details")?.textContent).toContain(settled.review.result.codebase.summary);
  expect(document.querySelector(".work-round-details")?.textContent).toContain("reviewRejected");
  expect(document.querySelectorAll(".work-round-details a")).toHaveLength(0);
  const railRows = [...container.querySelectorAll(".global-work-item__title")].map(element => element.textContent);
  expect(railRows).not.toContain(binding.reviewer.title);
  const requesterNavigation = await host<{ sessionViews: string[] }>("read", { command: "get_session_navigation_projection", args: { projectId, sessionId: first.id } });
  expect(requesterNavigation.sessionViews).not.toContain("subsessions");
  expect(container.querySelector(".live-main .subagent-detail__task")).toBeNull();
  await userEvent.keyboard("{Escape}");
  const savedReview = await host<{ reviewSessionId: string; codebase: { approved: boolean } }>("read", { command: "get_evidence_review", args: { projectId, changeId, reviewSessionId: binding.reviewer.id } });
  expect(savedReview.reviewSessionId).toBe(binding.reviewer.id);
  expect(savedReview.codebase.approved).toBe(false);
  await host("verifyReadOnly");
  await host("observe", { value: { step: "formalReviewSourceAndHistoryReadBack", savedReview, requesterNavigation, source: settled.source,
    sourceRequestId: binding.receipt.requestId, reviewerSessionId: binding.reviewer.id, selected } });

  flushSync(() => choose(ordinary));
  await expect.poll(track).toBeNull();
  await expect.poll(() => navigation().some(read => (read.args as { sessionId: string }).sessionId === ordinary.id && read.response)).toBe(true);
  const ordinaryReads = historyReads().length;
  await publish();
  expect(historyReads()).toHaveLength(ordinaryReads);
  expect(container.querySelector(".work-round-history-diagnostic")).toBeNull();
  await observe("ordinarySessionHasNoNodes");

  flushSync(() => { choose(next); show(false); });
  const hiddenReads = historyReads().length;
  await publish();
  expect(historyReads()).toHaveLength(hiddenReads); expect(track()).toBeNull();
  await observe("hiddenSessionHasNoHistoryReads");
  flushSync(() => show(true));
  await expectSecondInterval();
  await observe("visibleSessionRecovered");

  const beforeDetail = historyReads().length;
  const detailReadStart = reads.length;
  const selectedBeforeDetail = [...selected];
  const projection = await getChangeProjection(projectId, changeId);
  flushSync(() => openDetail(projection));
  const visiblePanel = () => container!.querySelector<HTMLElement>(".live-main .stage-book__page-scroll:not([hidden])")!;
  const detailReads = () => reads.slice(detailReadStart);
  const observeDetail = (step: string) => host("observe", { value: { step, panelHtml: visiblePanel().outerHTML,
    commands: detailReads(), selected, workRoundReadsBefore: beforeDetail, workRoundReadsAfter: historyReads().length } });
  const cleanDetail = () => {
    expect(visiblePanel().querySelector(".error-projection")).toBeNull();
    expect(visiblePanel().querySelector(".work-round-progress")).toBeNull();
    expect(visiblePanel().querySelector(".work-round-header")).toBeNull();
    expect(historyReads()).toHaveLength(beforeDetail);
    expect(selected).toEqual(selectedBeforeDetail);
  };
  await expect.poll(() => visiblePanel()?.textContent).toContain(projection.change.description);
  cleanDetail(); await observeDetail("detailDefinitionSuccess");
  await page.getByRole("tab", { name: "需求与验收", exact: true }).click();
  await expect.poll(() => visiblePanel().querySelector(".change-code-review__conclusion")?.textContent).toBe("代码未通过");
  await userEvent.click(visiblePanel().querySelector<HTMLButtonElement>(".change-code-review__action")!);
  await expect.poll(() => document.querySelector(".reviewer-review-popover")?.textContent).toContain("Controlled formal rejection");
  await host("observe", { value: { step: "detailFormalReviewPopoverSuccess", html: document.querySelector(".reviewer-review-popover")!.outerHTML, commands: detailReads() } });
  await userEvent.click(document.querySelector<HTMLButtonElement>(".reviewer-review-popover > header button")!);
  cleanDetail(); await observeDetail("detailRequirementsSuccess");
  await page.getByRole("tab", { name: "运行", exact: true }).click();
  await page.getByRole("button", { name: "查看工作区占用", exact: true }).click();
  await expect.poll(() => ["get_change_human_decisions", "get_attempt_preparation", "get_attempt_resource_metrics", "inspect_attempt_workspace_usage"].every(command => detailReads().some(read => read.command === command && read.response !== undefined))).toBe(true);
  await expect.poll(() => detailReads().some(read => read.command === "read_session_realtime_snapshot" && (read.args as { changeId?: string }).changeId === changeId && read.response !== undefined)).toBe(true);
  cleanDetail(); await observeDetail("detailRuntimeSuccess");
  await page.getByRole("tab", { name: "记录", exact: true }).click();
  await expect.poll(() => visiblePanel().querySelectorAll("[data-node-id]").length).toBeGreaterThan(0);
  const nodeRead = detailReads().find(read => read.command === "get_change_history_nodes" && read.response)!;
  const nodes = (nodeRead.response as HistoryNodePage).items;
  const sourceNode = nodes.find(node => node.content.kind === "action" && node.content.key === "implementChange")!;
  expect(sourceNode).toBeDefined();
  await userEvent.click(visiblePanel().querySelector<HTMLButtonElement>(`[data-node-id='${sourceNode.id}'] .execution-decisions__toggle`)!);
  await expect.poll(() => detailReads().some(read => read.command === "get_change_history_members" && read.response)).toBe(true);
  await expect.poll(() => visiblePanel().querySelector(".execution-decisions__record-body")?.textContent).toContain(first.id);
  cleanDetail(); await observeDetail("detailHistoryTimelineAndSourceSuccess");
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await expect.poll(() => detailReads().some(read => read.command === "get_change_history" && read.response)).toBe(true);
  const raw = (detailReads().find(read => read.command === "get_change_history" && read.response)!.response as HistoryPage).items;
  const reviewEventsInHistory = raw.filter(event => event.kind === "evidenceReviewRecorded");
  expect(reviewEventsInHistory.length).toBeGreaterThan(0);
  const savedReviewEvent = reviewEventsInHistory.at(-1)!;
  await userEvent.click(visiblePanel().querySelector<HTMLButtonElement>(`[data-reading-id='${savedReviewEvent.eventId}'] .execution-decisions__toggle`)!);
  await expect.poll(() => visiblePanel().querySelector(".execution-decisions__raw-body")?.textContent).toContain(binding.receipt.requestId);
  await expect.poll(() => visiblePanel().querySelector(".execution-decisions__raw-body")?.textContent).toContain("Controlled formal rejection");
  expect(visiblePanel().querySelector(".execution-decisions__raw-body")?.textContent).toContain(binding.reviewer.id);
  expect([...visiblePanel().querySelectorAll(".execution-decisions__raw-body button")].some(button => button.textContent === "查看会话")).toBe(false);
  const rawReview = detailReads().filter(read => read.command === "get_change_history_detail" && (read.args as { eventId: string }).eventId === savedReviewEvent.eventId).at(-1)!.response as HistoryEvent;
  expect(rawReview.kind).toBe("evidenceReviewRecorded");
  cleanDetail(); await observeDetail("detailHistoryOriginalReviewAndRequestSuccess");
  const detailCommands = detailReads();
  await expect.poll(() => detailCommands.every(read => read.response !== undefined)).toBe(true);
  expect(detailCommands.every(read => /^(get_|list_|read_|inspect_)/.test(read.command))).toBe(true);
  expect(detailCommands.some(read => read.command === "get_work_round_projection")).toBe(false);
  await host("verifyReadOnly");
}, 60_000);
