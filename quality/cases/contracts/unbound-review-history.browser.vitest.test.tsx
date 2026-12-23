import { beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { flushSync } from "react-dom";
import { render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import { getChangeProjection, getEvidenceReview, getSessionNavigationProjection, type WorkRoundProjection } from "../../../apps/desktop/src/lib/desktop";
import type { AgentSession } from "../../../apps/desktop/src/types/session";
import type { SessionProjection } from "../../../apps/desktop/src/types/projection";
import { changeQueries } from "../../../apps/desktop/src/state/project/changeQueries";
import { createWorkspaceStore } from "../../../apps/desktop/src/state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../../apps/desktop/src/state/workspace/useWorkspaceStore";
import { EvidenceReviewScope } from "../../../apps/desktop/src/features/evidence/EvidenceReviewScope";
import { ChangeCodeReviewSummary } from "../../../apps/desktop/src/features/evidence/ChangeCodeReviewSummary";
import { ProjectSessionRail } from "../../../apps/desktop/src/features/projects/ProjectSessionRail";
import { ProjectChatWorkspace } from "../../../apps/desktop/src/features/projects/ProjectChatWorkspace";
import { SessionViews } from "../../../apps/desktop/src/features/projects/SessionViews";
import "../../../apps/desktop/src/styles/app.scss";

const endpoint = import.meta.env.VITE_UNBOUND_REVIEW_HISTORY_HOST as string | undefined;
const t = locales["zh-CN"];
const noop = () => {};

let container: HTMLDivElement | undefined;
let projectId: string;
beforeEach(() => async () => {
  if (projectId) changeQueries.releaseProject(projectId);
  await page.viewport(800, 600);
});

async function host<T = unknown>(operation: string, args: object = {}): Promise<T> {
  const response = await fetch(endpoint!, {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ operation, ...args }),
  });
  expect(response.ok).toBe(true);
  return response.json() as Promise<T>;
}

type Source = {
  requestId: string; executionId: string; roundId?: string;
  requesterSessionId: string; requesterTurnId: string; status: string;
};
type Read = { command: string; args: unknown; response?: unknown; completed: boolean };
const readSessionId = (read: Read) => typeof read.args === "object" && read.args !== null && "sessionId" in read.args
  ? read.args.sessionId : undefined;

test.skipIf(!endpoint)("无可选轮次绑定的历史Review保留正式结果和来源但不补充Reviewer入口", async () => {
  await page.viewport(1280, 800);
  const context = await host<{
    projectId: string; changeId: string; requester: AgentSession;
    nextWorker: AgentSession; reviewer: AgentSession; child: AgentSession;
    requestId: string; boundaries: object; originalResultPath: string;
  }>("context");
  projectId = context.projectId;
  const { changeId, requester, nextWorker, reviewer, child } = context;
  const sessions = [requester, nextWorker, reviewer, child];
  const reads: Read[] = [];
  const selections: string[] = [];
  mockIPC(async (command, args) => {
    const read: Read = { command, args: args ?? {}, completed: false };
    reads.push(read);
    const response = await host("read", { command, args });
    read.response = response;
    read.completed = true;
    return response;
  }, { shouldMockEvents: true });
  const sourceBefore = await host<Source>("source");
  expect(sourceBefore.requestId).toBe(context.requestId);
  expect(sourceBefore.requesterSessionId).toBe(requester.id);
  expect(sourceBefore.requesterTurnId).toBeTruthy();
  expect(sourceBefore).not.toHaveProperty("roundId");
  expect(sourceBefore.status).toBe("completed");
  expect(reviewer.parentSessionId).toBeNull();
  expect(child.parentSessionId).toBe(requester.id);
  const formalBefore = await getEvidenceReview(projectId, changeId, reviewer.id);
  expect(formalBefore.reviewSessionId).toBe(reviewer.id);
  expect(formalBefore.executionId).toBe(sourceBefore.executionId);
  expect(formalBefore.codebase?.approved).toBe(false);
  const reviewerNavigation = await getSessionNavigationProjection(projectId, reviewer.id);
  expect(reviewerNavigation.workRound).toBeNull();
  expect(reviewerNavigation.evidenceReview?.readyRequestId).toBe(context.requestId);
  expect(reviewerNavigation.evidenceReview?.requesterSessionId).toBe(requester.id);
  const projection = await getChangeProjection(projectId, changeId);
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  let choose: (session: AgentSession) => void = noop;
  function Harness() {
    const [session, select] = useState(requester);
    const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
    choose = select;
    return <WorkspaceStoreContext.Provider value={workspace}>
      <ProjectSessionRail projectId={projectId} activeSpace="changes" behaviorSpace={null}
        sessions={sessions} initializedSessions={sessions} behaviorSessions={[]}
        selectedChangeId={changeId} connectedSessionId={session.id} changeOrder={[]} sessionOrder={{}}
        collapsedChanges={collapsed} expandedChanges={{}} t={t} intentReady={() => true}
        agentConfigurationRequired={false} onConfigureAgent={noop}
        openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop}
        selectBehaviorSession={noop} selectOverallSession={noop} selectProjectSession={noop} selectRailChange={noop}
        selectRailSession={(_change, id) => { selections.push(id); select(sessions.find(item => item.id === id)!); }}
        selectSubagent={item => selections.push(item.id)}
        toggleCollapsed={(id, value) => setCollapsed(current => ({ ...current, [id]: !value }))} toggleExpanded={noop}
        startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop}
        dropChange={noop} dropSession={noop} endDrag={noop} startNewSessionPointer={noop}
        moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      <section className="unbound-requester">
        <header className="workspace-page-header"><h2 className="workspace-entity-title">Unbound Review history</h2></header>
        <ProjectChatWorkspace embedded projectId={projectId} chatSurface={{ kind: "established", sessionId: session.id }}
          selectedSession={session} changes={[{ id: changeId, title: projection.change.title }]} t={t} locale="zh-CN"
          sending={false} archivingSessionId={null} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop}
          content={<SessionViews definition={{ identity: session.id, locale: "zh-CN", renderActions: () => null }}
            subsessions={{ session, sessions, events: [], governanceEvents: [], locale: "zh-CN", active: true,
              onOpenSubagent: item => selections.push(item.id) }}><textarea aria-label="Requester message" /></SessionViews>} />
      </section>
      <section className="unbound-formal-record"><EvidenceReviewScope projectId={projectId} changeId={changeId} revision={0} locale="zh-CN">
        <ChangeCodeReviewSummary change={projection.change} />
      </EvidenceReviewScope></section>
    </WorkspaceStoreContext.Provider>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.className = "board-shell";
  container.style.cssText = "display:grid;grid-template-columns:260px 1fr 240px;width:1200px;height:720px";

  await renderReact(<Harness />, { container: container! });
  const rail = () => container!.querySelector(".changes-rail-content")!;
  const summary = () => container!.querySelector<HTMLButtonElement>(".chat-change-group__work-round");
  const nodes = () => [...container!.querySelectorAll<HTMLButtonElement>(".unbound-requester .work-round-node")];
  const navigation = () => reads.filter(read => read.command === "get_session_navigation_projection" && readSessionId(read) === requester.id && read.completed).at(-1)?.response as SessionProjection | undefined;
  const histories = () => reads.filter(read => read.command === "get_work_round_projection" && read.completed).map(read => read.response as WorkRoundProjection);
  const settledReads = () => expect.poll(() => reads.every(read => read.completed), { timeout: 20_000 }).toBe(true);
  const observe = (step: string) => host("observe", { value: {
    step, boundaries: context.boundaries, originalResultPath: context.originalResultPath,
    html: container!.outerHTML, openDetails: document.querySelector(".work-round-details")?.outerHTML ?? null,
    childPanel: document.querySelector(".subagent-sessions-popover:not([data-closed])")?.outerHTML ?? null,
    formalReview: document.querySelector(".reviewer-review-popover")?.outerHTML ?? null,
    reads, selections,
  } });

  await expect.poll(() => navigation()?.sessionViews).toContain("subsessions");
  await expect.poll(() => summary()).not.toBeNull();
  // The two persisted rounds have no accepted review binding. They form
  // one visible interval that retains both worker identities.
  await expect.poll(() => nodes().length).toBe(1);
  await expect.poll(() => container!.querySelector(".subagent-sessions-trigger")).not.toBeNull();
  await settledReads();
  expect(histories().length).toBeGreaterThan(0);
  expect(histories().every(history => history.history.every(round => round.reviewSessionId !== reviewer.id))).toBe(true);
  expect(histories().at(-1)!.history.map(round => round.ordinal)).toEqual([0, 1]);
  expect(nodes()[0]!.getAttribute("aria-label")).toContain("实现中 · worker 1 → worker 2");
  expect(nodes()[0]!.getAttribute("aria-label")).not.toContain("reviewer");
  expect(histories().at(-1)!.history[0]!.submissionId).toBeNull();
  expect(histories().at(-1)!.history[0]!.reviewSessionId).toBeNull();
  expect(histories().at(-1)!.history[0]!.outcome).toBe("rejected");
  const railRows = [...rail().querySelectorAll(".global-work-item__title")].map(item => item.textContent);
  expect(railRows).not.toContain(reviewer.title);
  expect(container.querySelector(".subagent-rail-group__children")).toBeNull();
  expect(nodes().some(node => node.getAttribute("aria-label")?.includes(reviewer.id))).toBe(false);
  await observe("unboundHistoryRailAndTwoRounds");

  await userEvent.click(container.querySelector<HTMLButtonElement>(".subagent-sessions-trigger")!);
  const panel = () => document.querySelector<HTMLElement>(".subagent-sessions-popover:not([data-closed])");
  await expect.poll(() => panel()?.querySelector(`[data-session-id='${child.id}']`)).not.toBeNull();
  expect(panel()!.querySelector(`[data-session-id='${reviewer.id}']`)).toBeNull();
  expect(panel()!.textContent).toContain(child.title);
  expect(panel()!.textContent).not.toContain(reviewer.title);
  expect(panel()!.querySelectorAll(".compact-subagents")).toHaveLength(1);
  await settledReads();
  await observe("requesterPanelHasOrdinaryChildAndNoHistoricalReviewer");
  await userEvent.click([...panel()!.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "关闭")!);

  const selectedBeforeNodes = [...selections];
  for (const node of nodes()) {
    await userEvent.click(node);
    await expect.poll(() => document.querySelector(".work-round-details")).not.toBeNull();
    const details = document.querySelector(".work-round-details")!;
    expect(details.querySelectorAll("a")).toHaveLength(0);
    expect([...details.querySelectorAll("button")].map(button => button.textContent)).toEqual(["关闭", "worker 1", "worker 2"]);
    expect(details.textContent).not.toContain(reviewer.id);
    await observe(`unboundNodeRead:${node.getAttribute("aria-label")}`);
    await userEvent.keyboard("{Escape}");
  }
  expect(selections).toEqual(selectedBeforeNodes);

  await userEvent.click(summary()!);
  expect(selections).toEqual([nextWorker.id]);
  expect(selections).not.toContain(reviewer.id);
  await expect.poll(() => reads.some(read => read.command === "get_session_navigation_projection" && readSessionId(read) === nextWorker.id && read.completed)).toBe(true);
  flushSync(() => choose(requester));
  await expect.poll(() => container!.querySelector(".subagent-sessions-trigger")).not.toBeNull();

  await expect.poll(() => container!.querySelector(".change-code-review__action")).not.toBeNull();
  await userEvent.click(container.querySelector<HTMLButtonElement>(".change-code-review__action")!);
  await expect.poll(() => document.querySelector(".reviewer-review-popover")?.textContent).toContain(formalBefore.codebase!.reason);
  await settledReads();
  expect(document.querySelector(".reviewer-review-popover .error-projection")).toBeNull();
  await observe("unboundFormalReviewStillReadableThroughSavedRecord");
  await userEvent.click(document.querySelector<HTMLButtonElement>(".reviewer-review-popover > header button")!);
  const formalAfter = await getEvidenceReview(projectId, changeId, reviewer.id);
  const sourceAfter = await host<Source>("source");
  expect(formalAfter.reviewSessionId).toBe(formalBefore.reviewSessionId);
  expect(formalAfter.codebase).toEqual(formalBefore.codebase);
  expect(sourceAfter).toEqual(sourceBefore);
  expect(sourceAfter).not.toHaveProperty("roundId");
  await settledReads();
  expect(reads.every(read => /^(get_|list_|read_|inspect_)/.test(read.command))).toBe(true);
  expect(container.querySelector(".error-projection")).toBeNull();
  expect(document.querySelector(".reviewer-review-popover .error-projection")).toBeNull();
  expect(selections).toEqual([nextWorker.id]);
  await host("observe", { value: { step: "unboundFormalReviewAndOriginalRequestReadBack", reviewerNavigation, formalBefore, formalAfter, sourceBefore, sourceAfter, reads, selections } });
  expect(await host("verifyReadOnly")).toEqual({ unchanged: true });
}, 60_000);
