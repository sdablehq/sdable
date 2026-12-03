import { planRecord } from "../../../apps/desktop/src/features/chat/definitionPlanTestFixtures.ts";
import { useActionPresentation } from "../../../apps/desktop/src/features/actions/actionPresentation.ts";
import { beforeEach, expect, test, vi } from "vitest";
import { render as renderReact } from "vitest-browser-react/pure";
import { useState } from "react";
import { flushSync } from "react-dom";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../fixtures/tauri/browser-ipc.ts";
import { useProjectEntrySessionActions } from "../../../apps/desktop/src/features/projects/useProjectEntrySessionActions.tsx";
import { projectEntryModelFixture } from "../application/fixtures/project-entry-model.ts";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../application/fixtures/project-entry-actions.ts";
import { DefinitionReview } from "../../../apps/desktop/src/features/chat/DefinitionReview.tsx";
import { PlanConfirmationCard, definitionAdjustmentDraft } from "../../../apps/desktop/src/features/chat/PlanConfirmationCard.tsx";
import type { DefinitionReview as Review } from "../../../apps/desktop/src/lib/definitionReview.ts";
import type { AgentEventPage, DefinitionSaveCommand, DefinitionSaveResult } from "../../../apps/desktop/src/types/session.ts";
import { DefinitionSaveContent } from "../../../apps/desktop/src/features/chat/DefinitionSaveContent.tsx";
import { definitionSaveObservation } from "../../../apps/desktop/src/features/chat/definitionSavePresentation.ts";
import { DefinitionReviewActions } from "../../../apps/desktop/src/features/chat/DefinitionReviewActions.tsx";
import { AgentHistoryStatus } from "../../../apps/desktop/src/features/chat/AgentHistoryStatus.tsx";
import { ChatWorkspace } from "../../../apps/desktop/src/features/chat/ChatWorkspace.tsx";
import { DefinitionPlanWorkspace } from "../../../apps/desktop/src/features/chat/DefinitionPlanWorkspace.tsx";
import { ActionExecutionCard } from "../../../apps/desktop/src/features/chat/ActionExecutionCard.tsx";
import { CreatedChangeCard } from "../../../apps/desktop/src/features/chat/CreatedChangeCard.tsx";
import { actionExecutionFixture, agentSessionFixture, agentTurnFixture } from "../../fixtures/data/domain-data.ts";
import { AppResponseError } from "../../../apps/desktop/src/lib/errors.ts";
import { ErrorProjection } from "../../../apps/desktop/src/components/ui/ErrorProjection.tsx";
import { useDefinitionRecovery } from "../../../apps/desktop/src/features/chat/useDefinitionRecovery.ts";
import { useProjectScope } from "../../../apps/desktop/src/state/project/useProjectStore.ts";
import "../../../apps/desktop/src/styles/app.scss";

vi.mock("../../../apps/desktop/src/lib/errorReporting.ts", async (importOriginal) => ({ ...await importOriginal<typeof import("../../../apps/desktop/src/lib/errorReporting.ts")>(), reportedOperation: (operation: () => Promise<void>) => operation() }));
const review: Review = { version: 1, locale: "zh-CN", description: "精确目标", documents: { proposal: "方案", specs: [], design: "设计", tasks: "任务" } };
function ActionPresentationProbe() {
  const value = useActionPresentation();
  return <output data-testid="action-presentation">{JSON.stringify(value)}</output>;
}

let container: HTMLDivElement | undefined;
beforeEach(() => () => {
  container = undefined;
});
async function surface(identity: string, submit: (content: string, approved: boolean) => Promise<void>) {
  container ??= document.body.appendChild(document.createElement("div"));

  (await renderReact(<>
    <textarea aria-label="普通输入" defaultValue="普通草稿" />
    <DefinitionReview proposalEventId={identity} review={review} locale="zh-CN" actions={<PlanConfirmationCard key={identity} identity={identity} locale="zh-CN" onSubmit={submit} />} />
  </>, { container: container! }));
}
function button(text: string) { const result = [...document.querySelectorAll("button")].find(node => node.textContent === text); if (!result && text === "同意") return button("确认并保存方案"); if (!result) throw new Error(`Missing button ${text}`); return result; }
function click(text: string) { flushSync(() => button(text).click()); }
function editor() { const result = document.querySelector<HTMLTextAreaElement>(".plan-confirmation-card textarea"); if (!result) throw new Error("Missing adjustment editor"); return result; }
function input(value: string) {
  const node = editor();
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(node, value);
  flushSync(() => node.dispatchEvent(new Event("input", { bubbles: true })));
}

test("original card retains its own adjustment across unmount, failure and another proposal", async () => {
  const identity = `project:session:proposal:${crypto.randomUUID()}`;
  const submit = vi.fn(async () => { throw new Error("admission rejected"); });
  await surface(identity, submit);
  click("自定义");
  input("只调整原方案");
  expect(definitionAdjustmentDraft(identity)).toBe("只调整原方案");
  (await renderReact(<div>permission interaction</div>, { container: container! }));
  await surface(identity, submit);
  expect(editor().value).toBe("只调整原方案");
  click("发送调整");
  await expect.poll(() => submit.mock.calls.length).toBe(1);
  await expect.poll(() => container?.querySelector(".error-projection")?.textContent).toContain("admission rejected");
  expect(editor().value).toBe("只调整原方案");
  expect(container?.querySelector<HTMLTextAreaElement>("textarea[aria-label='普通输入']")?.value).toBe("普通草稿");
  await surface(`${identity}:new`, submit);
  click("自定义");
  expect(editor().value).toBe("");
  expect(definitionAdjustmentDraft(identity)).toBe("只调整原方案");
});

test("approval submits the card binding and accepted adjustment alone clears its draft", async () => {
  const identity = `project:session:exact:${crypto.randomUUID()}`;
  const calls: { proposal: string; approved: boolean; content: string }[] = [];
  await surface(identity, async (content, approved) => { calls.push({ proposal: identity, approved, content }); });
  click("同意");
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]?.proposal).toBe(identity);
  expect(calls[0]?.approved).toBe(true);
  await expect.poll(() => button("同意").disabled).toBe(false);
  click("自定义"); input("精确修改"); click("发送调整");
  await expect.poll(() => calls.length).toBe(2);
  await expect.poll(() => definitionAdjustmentDraft(identity)).toBeUndefined();
  expect(calls[1]).toEqual({ proposal: identity, approved: false, content: "精确修改" });
});

function versionRecord(id: string, versionId = id + ":proposal:1", content: Review = review) {
  return planRecord("plan:fixture", versionId, { fingerprint: "fixture", review: content });
}
type Submit = (planId: string, proposal: string, fingerprint: string, content: string, approved: boolean, modificationTargetEventId?: string) => Promise<void>;
function actionsFor(events: ReturnType<typeof versionRecord>[], submit: Submit, commands: DefinitionSaveCommand[] = [], onResume = async (_session: string, _command: string) => {}) {
  return (proposalEventId: string, value: Review, placement: "positioned" | "readOnly" = "positioned") => <DefinitionReviewActions
    proposalEventId={proposalEventId} review={value} placement={placement} projectPlan={events.find(record => record.latestProposalEventId === proposalEventId)}
    projectId="test-project" sessionId="test-session" commands={commands} actions={[]} results={[]} onOpenChange={() => {}} locale="zh-CN" recoveryFeedback={null} onResume={onResume} onSubmit={submit} />;
}
async function historySurface(events: ReturnType<typeof versionRecord>[], submit: Submit, commands: DefinitionSaveCommand[] = [], onResume = async (_session: string, _command: string) => {}) {
  container ??= document.body.appendChild(document.createElement("div"));

  (await renderReact(<ChatWorkspace sessionViews={["definition-plan", "subsessions"]} scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null}
    lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={events} identity={`test-project:test-session:${events[0]?.planId ?? "empty"}`} locale="zh-CN"
      renderActions={actionsFor(events, submit, commands, onResume)}>
      <AgentHistoryStatus history={{ kind: "unavailable", reason: "Provider 历史缺失", retryable: true }} governanceEvents={[]} locale="zh-CN" onRetry={() => {}} />
    </DefinitionPlanWorkspace>
  </ChatWorkspace>, { container: container! }));
  if (!document.querySelector(".definition-plan-dialog") && !container?.querySelector<HTMLButtonElement>('[aria-haspopup="dialog"]')?.disabled) openEntry();
}
function openEntry() { const entry = container?.querySelector<HTMLButtonElement>('[aria-haspopup="dialog"]'); if (!entry) throw new Error("Missing proposal entry"); flushSync(() => entry.click()); }

function card() { const value = document.querySelector<HTMLElement>(".definition-review"); if (!value) throw new Error("Missing plan reader"); return value; }
function proposalButton(text: string) { const value = [...card().querySelectorAll<HTMLButtonElement>("button")].find(item => item.textContent === text || text === "同意" && item.textContent === "确认并保存方案"); if (!value) throw new Error(`Missing ${text}`); return value; }
function select(text: string) { flushSync(() => proposalButton(text).click()); }

test("background material reading keeps the original confirmation editor mounted", async () => {
  const events = [versionRecord("loading-slot")];
  const submit = vi.fn<Submit>(async () => {});
  container = document.body.appendChild(document.createElement("div"));
  const render = async (loading: boolean) => (await renderReact(<ChatWorkspace sessionViews={["definition-plan"]} scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={events} identity="loading-session" locale="zh-CN"
      materialRead={{ loaded: true, loading, error: null }} renderActions={actionsFor(events, submit)}>{null}</DefinitionPlanWorkspace>
  </ChatWorkspace>, { container: container! }));
  await render(false); openEntry(); select("自定义"); input("保留意见");
  const original = editor(); original.focus();
  await render(true);
  expect(editor()).toBe(original);
  expect(editor().value).toBe("保留意见");
  expect(document.activeElement).toBe(original);
  expect(proposalButton("同意").disabled).toBe(false);
});

test("opening and reopening the exact proposal requests material refresh", async () => {
  const events = [versionRecord("open-refresh")], current = "open-refresh:proposal:1";
  const refresh = vi.fn(async () => null);
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<ChatWorkspace sessionViews={["definition-plan"]} scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={events} identity="refresh-session" locale="zh-CN"
      refreshMaterials={refresh} renderActions={actionsFor(events, async () => {})}>{null}</DefinitionPlanWorkspace>
  </ChatWorkspace>, { container: container! }));
  openEntry(); expect(refresh).toHaveBeenCalledTimes(1);
  flushSync(() => document.querySelector<HTMLButtonElement>('.definition-plan-dialog button[aria-label="关闭"]')!.click());
  openEntry(); expect(refresh).toHaveBeenCalledTimes(2);
  expect(card().dataset.proposalEventId).toBe(current);
});

test("the fixed entry stays empty for ordinary prose and a hidden workspace owns no modal focus", async () => {
  const submit = vi.fn<Submit>(async () => {});
  container = document.body.appendChild(document.createElement("div"));
  const render = async (active: boolean) => (await renderReact(<ChatWorkspace sessionViews={["subsessions"]} active={active} scope="global" changeContext={null} title="空会话" chatLabel="会话"
    backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace identity="empty-session" locale="zh-CN" renderActions={actionsFor([], submit)}>
      <textarea aria-label="独立草稿" defaultValue="保留普通输入" />
    </DefinitionPlanWorkspace>
  </ChatWorkspace>, { container: container! }));
  await render(true);
  const composer = container.querySelector<HTMLTextAreaElement>("textarea")!;
  composer.focus();
  expect(document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(composer);
  expect(container.querySelector('[aria-haspopup="dialog"]')).toBeNull();
  expect(document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(composer);
  expect(document.querySelector(".plan-confirmation-card, .execution-content")).toBeNull();
  await render(false);
  expect(document.querySelector("dialog")).toBeNull();
  expect(container.querySelector('[aria-haspopup="dialog"]')).toBeNull();
  expect(composer.value).toBe("保留普通输入");
  expect(submit).not.toHaveBeenCalled();
});

test("the original command keeps the exact progress entry and partial creation through close/reopen", async () => {
  const command: DefinitionSaveCommand = { commandId: "save-progress", eventId: "human:progress", lastError: null,
    proposal: { eventId: "proposal-progress", fingerprint: "original", review },
    basis: { changeRevision: 1, workspaceHead: "head" }, actionExecutionId: "save-action", changeId: "created" };
  const execution = actionExecutionFixture({ id: "save-action", projectId: "progress-project", sessionId: "progress-session", kind: "defineChange", status: "failed", steps: [
    { key: "prepareWorkspace", status: "completed", dependsOn: [], startedAtMs: 1000, finishedAtMs: 2000 },
    { key: "writeDocuments", status: "failed", dependsOn: ["prepareWorkspace"], startedAtMs: 2000, finishedAtMs: 3000 },
    { key: "writeProposal", parentKey: "writeDocuments", status: "failed", dependsOn: [], detail: "proposal.md 无法写入", diagnostic: { code: 12345, message: "精确文档写入失败", data: { technicalDetail: "proposal.md 无法写入" } } },
  ] });
  const partial: DefinitionSaveResult = { command, action: execution, result: null, error: null, ownerActive: false,
    createdChange: { id: "created", projectId: "progress-project", title: "真实创建标题", description: "真实创建说明", stage: "Draft" } };
  const resume = vi.fn(async () => {}), onOpen = vi.fn();
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<ChatWorkspace sessionViews={["definition-plan", "subsessions"]} scope="global" changeContext={null} title="保存" chatLabel="会话" backNavigation={null} viewTabs={null}
    lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={[planRecord("plan:fixture", command.proposal.eventId, { review: command.proposal.review, versionConfirmed: true, currentProposalEventId: null })]} identity="progress-project:progress-session" locale="zh-CN"
      status={plan => plan.proposalEventId === command.proposal.eventId ? definitionSaveObservation("progress-project", "progress-session", command, [execution], [partial], "zh-CN")!.status : null}
      renderActions={id => id === command.proposal.eventId && <DefinitionSaveContent projectId="progress-project" sessionId={"progress-session"} command={command}
        actions={[execution]} results={[partial]} creatingChange locale="zh-CN" feedback={null} onResume={resume} onOpenChange={onOpen} />}>
      <ActionPresentationProbe /><p>普通会话正文</p>
    </DefinitionPlanWorkspace>
  </ChatWorkspace>, { container: container! }));
  openEntry();
  expect(card().textContent).toContain("确认并创建");
  expect(card().textContent).toContain("Draft 已创建；完整方案尚未保存");
  const roots = card().querySelector('[data-orientation="horizontal"]');
  expect(Array.from(roots?.children ?? [], node => node.getAttribute("data-step-id"))).toEqual(["prepareWorkspace", "writeDocuments"]);
  expect(card().querySelector(".definition-save")?.textContent).toContain("失败");
  flushSync(() => card().querySelector<HTMLButtonElement>('[aria-label="进度详情"]')!.click());
  expect(card().querySelector('[data-step-id="writeProposal"]')).not.toBeNull();
  expect(roots?.querySelector("time")?.dateTime).toMatch(/^PT1(?:\.0+)?S$/);

  expect(card().querySelector(".sdable-capability-card")).toBeNull();
  select("打开 Change"); expect(onOpen).toHaveBeenCalledWith("created");
  flushSync(() => document.querySelector<HTMLButtonElement>(".dialog-close-button")!.click());
  expect(container.querySelector('.definition-plan-entry button')?.textContent).toBe("方案");
  openEntry();
  expect(card().querySelector(".definition-save")?.getAttribute("data-command-id")).toBe(command.commandId);
  expect(card().querySelector('.definition-save [role="status"]')?.textContent).toContain("失败");
  expect(resume).not.toHaveBeenCalled();
  select("继续保存已确认方案");
  await expect.poll(() => resume.mock.calls.length).toBe(1);
});

test("replacement and close/reopen preserve unsent adjustments on their exact historical proposal", async () => {
  const id = `slot:${crypto.randomUUID()}`, first = `${id}:proposal:1`, next = `${id}:proposal:2`;
  const submit = vi.fn<Submit>(async () => {});
  await historySurface([versionRecord(id)], submit);
  select("自定义"); input("尚未发送的原方案意见");
  const revised = versionRecord(id, next,
    { ...review, documents: { ...review.documents, tasks: "新版任务" } });
  await historySurface([revised], submit);
  expect(card().dataset.proposalEventId).toBe(next);
  expect(definitionAdjustmentDraft(`test-project:test-session:${first}`)).toBe("尚未发送的原方案意见");
  expect(submit).not.toHaveBeenCalled();
  select("自定义");
  expect(editor().value).toBe(""); input("只属于新版的意见");
  flushSync(() => document.querySelector<HTMLButtonElement>(".dialog-close-button")!.click());
  expect(document.querySelector(".definition-review")).toBeNull();
  openEntry();
  expect(editor().value).toBe("只属于新版的意见");
  expect(card().dataset.proposalEventId).toBe(next);
  expect(document.body.textContent).not.toContain("尚未发送的原方案意见");
  select("发送调整");
  await expect.poll(() => submit.mock.calls.length).toBe(1);
  expect(submit.mock.calls[0]).toEqual(["plan:fixture", next, "fixture", "只属于新版的意见", false, next]);
  expect(definitionAdjustmentDraft(`test-project:test-session:${first}`)).toBe("尚未发送的原方案意见");
});

test("historical draft readers keep Project, Session and proposal isolation and expose no submission controls", async () => {
  const proposal = `proposal:${crypto.randomUUID()}`;
  const submit = vi.fn<Submit>(async () => {});
  await surface(`project-a:session-a:${proposal}`, async () => {});
  click("自定义"); input("仅属于原项目和会话的意见");
  const renderReader = async (projectId: string, sessionId: string, proposalEventId = proposal) => (await renderReact(<DefinitionReviewActions proposalEventId={proposalEventId} review={review} placement="readOnly" projectId={projectId} sessionId={sessionId} commands={[]} actions={[]} results={[]} onOpenChange={() => {}} locale="zh-CN"
      recoveryFeedback={null} onResume={async () => {}} onSubmit={submit} />, { container: container! }));
  for (const [project, session, version] of [["project-b", "session-a", proposal], ["project-a", "session-b", proposal], ["project-a", "session-a", `${proposal}:new`]]) {
    await renderReader(project!, session!, version!);
    expect(container?.textContent).not.toContain("仅属于原项目和会话的意见");
  }
  await renderReader("project-a", "session-a");
  expect(container?.querySelector("pre")?.textContent).toBe("仅属于原项目和会话的意见");
  expect(container?.querySelector("button, textarea")).toBeNull();
  expect(submit).not.toHaveBeenCalled();
});

async function submissionHarness(event: ReturnType<typeof versionRecord>, current: string | null) {
  const session = agentSessionFixture({ id: "test-session", projectId: "test-project", status: "connected", adapter: "codex" });
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  const wire = { failSend: false, refuseSend: false, failConfirm: false, failCommandRead: false, stateChanged: false, completed: false, saveError: null as { code: number; message: string; data: { errorId: string } } | null, refreshError: null as AppResponseError | null, refreshes: 0 };
  let projectScope: ReturnType<typeof useProjectScope>;
  const page: AgentEventPage = { messages: [], messageRevisions: {}, beforeCursor: null, hasMore: false,
    historySnapshotGeneration: 1, history: { kind: "loaded" }, governanceEvents: [],
    governanceReadThroughSequence: null, definitionSaveResults: [], definitionSaveCommands: [] };
  mockIPC(async (command, payload) => {
    const args = ipcArguments(payload);
    calls.push({ command, args });
    if (command === "send_agent_message") {
      if (wire.refuseSend) return { kind: "notAdmitted", reason: "applicationClosing" };
      if (wire.failSend) throw new Error("Submission transport unavailable");
      return { session, transcript: page, turn: agentTurnFixture({ id: String(args.turnId), sessionId: session.id,
        eventId: `user:${args.turnId}`, status: "starting", phase: "accepted" }) };
    }
    if (command === "confirm_definition_review") {
      const proposal = String(args.proposalEventId);
      if (wire.failConfirm) throw new Error("confirmation failed");
      if (wire.stateChanged) return { kind: "stateChanged", planId: args.planId, proposalEventId: proposal, reason: "superseded" };
      return { kind: "accepted", save: { command: { commandId: args.commandId, eventId: "human:save", lastError: null,
        basis: { changeRevision: 1, workspaceHead: "head" },
        proposal: { eventId: proposal, fingerprint: "fixture", review },
        actionExecutionId: "save-action", changeId: null }, action: null, result: wire.completed ? { status: "completed", actionExecutionId: "save-action", changeRevision: 4, definitionFingerprint: "completed-fingerprint", requirements: [], valid: true } : null, createdChange: null, error: wire.saveError } };
    }
    if (command === "get_definition_save_command") {
      if (wire.failCommandRead) throw new Error("command read failed");
      return null;
    }
    throw new Error(`Unexpected command ${command}`);
  }, { shouldMockEvents: true });
  const selection = { model: "original-model", reasoningEffort: "high", serviceTier: null };
  function Surface({ event, current }: { event: ReturnType<typeof versionRecord>; current: string | null }) {
    projectScope = useProjectScope(session.projectId);
    const [readError, setReadError] = useState<AppResponseError | null>(null);
    const model = projectEntryModelFixture({ projectScope, selectedProjectIdRef: { current: session.projectId }, selectedProject: null, selectedChatSession: session,
      selectedChatSessionIdRef: { current: session.id }, chatEvents: [],
      agentMetadata: { configurationRevision: "fixture", definitions: [], entries: {}, conversationAvailable: { codex: true } },
      sessionHasActiveTurn: () => false, beginAgentTurn: () => {}, finishAgentTurn: () => {}, setChatStartError: () => {},
      refreshDefinitionMaterials: async () => { wire.refreshes++; setReadError(wire.refreshError); return wire.refreshError; } });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(),
      ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => "requestApproval" });
    return <>{readError && <ErrorProjection error={readError} locale="zh-CN" />}<DefinitionReviewActions proposalEventId={event.latestProposalEventId!}
      review={review} projectPlan={{ ...event, currentProposalEventId: current }} projectId={session.projectId} sessionId={session.id}
      commands={[]} actions={[]} results={[]} onOpenChange={() => {}} locale="zh-CN" recoveryFeedback={null} onResume={async () => {}}
      onSubmit={(planId, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(planId, proposal, fingerprint, content, selection, approved, target)} /></>;
  }
  container ??= document.body.appendChild(document.createElement("div"));

  const render = async (value: ReturnType<typeof versionRecord>, selected: string | null) => (await renderReact(<Surface event={value} current={selected} />, { container: container! }));
  await render(event, current);
  return { calls, wire, selection, render, scope: () => projectScope, sends: () => calls.filter(call => call.command === "send_agent_message") };
}

test("normal state change keeps the exact draft and refreshes without reporting confirmation", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), displayed);
  harness.wire.stateChanged = true;
  harness.wire.refreshError = new AppResponseError({ code: 500, message: "read failed", data: { errorId: "state-read-id" } });
  click("自定义"); input("保留旧稿意见"); click("同意");
  await expect.poll(() => container?.textContent).toContain("方案状态已更新，本次未保存");
  expect(definitionAdjustmentDraft(`test-project:test-session:${displayed}`)).toBe("保留旧稿意见");
  expect(container?.textContent).toContain("保留旧稿意见");
  await expect.poll(() => container?.textContent).toContain("state-read-id");
  expect(harness.wire.refreshes).toBe(1);
  expect(container?.querySelector(".plan-confirmation-card")).toBeNull();
});

test("accepted save remains visible when its material refresh fails", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), displayed);
  harness.wire.completed = true;
  harness.wire.refreshError = new AppResponseError({ code: 500, message: "read failed", data: null });
  click("同意");
  await expect.poll(() => harness.wire.refreshes).toBe(1);
  expect(container?.querySelector(".plan-confirmation-card")).toBeNull();
  expect(container?.textContent).toContain("完整方案已保存");
  expect(container?.querySelector(".definition-recovery")).toBeNull();
  expect(harness.calls.filter(call => call.command === "confirm_definition_review")).toHaveLength(1);
});

test("an active save without a live owner is interrupted and offers explicit resume", async () => {
  const id = `slot:${crypto.randomUUID()}`, proposal = `${id}:proposal:1`;
  const command: DefinitionSaveCommand = { commandId: "interrupted-command", eventId: "human:save", lastError: null,
    basis: { changeRevision: 1, workspaceHead: "head" }, proposal: { eventId: proposal, fingerprint: "fixture", review }, actionExecutionId: "save-action", changeId: null };
  const action = actionExecutionFixture({ id: "save-action", projectId: "test-project", sessionId: "test-session", kind: "defineChange", status: "active" });
  const resume = vi.fn(async () => {});
  container = document.body.appendChild(document.createElement("div"));
  const content = (ownerActive: boolean) => {
    const result: DefinitionSaveResult = { planId: "plan:fixture", command, action, result: null, createdChange: null, error: null, ownerActive };
    return <DefinitionSaveContent projectId="test-project" sessionId="test-session" command={command} actions={[action]}
      results={[result]} locale="zh-CN" feedback={null} onResume={resume} onOpenChange={() => {}} />;
  };
  const view = await renderReact(content(false), { container });
  expect(container?.textContent).toContain("保存已中断");
  expect(container?.querySelector(".definition-recovery")).not.toBeNull();
  click("继续保存已确认方案");
  expect(resume).toHaveBeenCalledWith("test-session", "interrupted-command");
  await view.rerender(content(true));
  expect(container?.textContent).not.toContain("保存已中断");
  expect(container?.querySelector(".definition-recovery")).toBeNull();
});

test("recovery rechecks current ownership and terminal state before replaying the original command", async () => {
  const command: DefinitionSaveCommand = { commandId: "receipt-owner", eventId: "human:owner", lastError: null,
    basis: { changeRevision: 1, workspaceHead: "head" }, proposal: { eventId: "owner:v1", fingerprint: "owner:fp", review },
    actionExecutionId: "action:owner", changeId: "existing-draft" };
  const original = { planId: "owner-plan", command, ownerActive: false, action: null, createdChange: null, result: null, error: null };
  let current: DefinitionSaveResult = { ...original, ownerActive: true };
  const calls: string[] = [];
  mockIPC(name => {
    calls.push(name);
    if (name === "get_definition_save_command") return current;
    throw new Error(name);
  }, { shouldMockEvents: true });
  function Surface() {
    const scope = useProjectScope("recovery-basis");
    const recovery = useDefinitionRecovery("zh-CN", async () => {}, scope);
    return <DefinitionSaveContent projectId="recovery-basis" sessionId="recovery-session" command={command}
      actions={[]} results={[original]} locale="zh-CN" feedback={recovery.feedback} onOpenChange={() => {}} onResume={recovery.resume} />;
  }
  const view = await renderReact(<Surface />);
  expect(view.container.textContent).not.toContain("创建");
  click("继续保存已确认方案");
  await expect.poll(() => button("继续保存已确认方案").disabled).toBe(false);
  expect(calls).toEqual(["get_definition_save_command"]);
  current = { ...original, result: { status: "completed", actionExecutionId: command.actionExecutionId,
    changeRevision: 2, definitionFingerprint: "owner:fp", valid: true, requirements: [] } };
  click("继续保存已确认方案");
  await expect.poll(() => button("继续保存已确认方案").disabled).toBe(false);
  expect(calls).toEqual(["get_definition_save_command", "get_definition_save_command"]);
});

test("accepted save failure and material read failure retain both error identities", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), displayed);
  harness.wire.saveError = { code: 500, message: "save failed", data: { errorId: "save-error-id" } };
  harness.wire.refreshError = new AppResponseError({ code: 501, message: "read failed", data: { errorId: "read-error-id" } });
  click("同意");
  await expect.poll(() => container?.textContent).toContain("保存未完成");
  const primary = harness.scope().store.getState().sessions.definitionOperations[`test-session:${displayed}`]?.error;
  expect(primary).toBeInstanceOf(AppResponseError);
  expect((primary as AppResponseError).diagnostic.errorId).toBe("save-error-id");
  expect((primary as AppResponseError).diagnostic.handlingErrors[0]?.errorId).toBe("read-error-id");
  expect(container?.textContent).toContain("read-error-id");
});

test("recovery preserves a completed receipt over an older failed result when refresh fails", async () => {
  const id = `slot:${crypto.randomUUID()}`, proposal = `${id}:proposal:1`, event = versionRecord(id);
  const command: DefinitionSaveCommand = { commandId: "recovery-command", eventId: "human:save", lastError: { code: 500, message: "old failure", data: { errorId: "old-id" } },
    basis: { changeRevision: 1, workspaceHead: "head" }, proposal: { eventId: proposal, fingerprint: "fixture", review }, actionExecutionId: "save-action", changeId: null };
  const failed: DefinitionSaveResult = { planId: "plan:fixture", ownerActive: false, command, action: null, result: null, createdChange: null, error: command.lastError };
  const completed: DefinitionSaveResult = { ...failed, command: { ...command, lastError: null }, error: null,
    result: { status: "completed", actionExecutionId: "save-action", changeRevision: 4, definitionFingerprint: "exact-receipt", requirements: [], valid: true } };
  const calls: string[] = [];
  mockIPC((name) => { calls.push(name); if (name === "get_definition_save_command") return failed; if (name === "confirm_definition_review") return { kind: "accepted", save: completed }; throw new Error(name); }, { shouldMockEvents: true });
  const refreshError = new AppResponseError({ code: 501, message: "refresh failed", data: { errorId: "recovery-read-id" } });
  function Surface() {
    const project = useProjectScope("test-project");
    const recovery = useDefinitionRecovery("zh-CN", async () => refreshError, project);
    return <><ErrorProjection error={refreshError} locale="zh-CN" /><DefinitionReviewActions proposalEventId={proposal} review={review} projectPlan={event}
      projectId="test-project" sessionId="test-session" commands={[command]} actions={[]} results={[failed]} onOpenChange={() => {}} locale="zh-CN" recoveryFeedback={recovery.feedback}
      onResume={recovery.resume} onSubmit={async () => {}} /></>;
  }
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<Surface />, { container: container! }));
  expect(container.textContent).toContain("保存未完成");
  click("继续保存已确认方案");
  await expect.poll(() => container?.textContent).toContain("完整方案已保存");
  expect(container.querySelector(".definition-recovery")).toBeNull();
  expect(container.textContent).toContain("recovery-read-id");
  expect(calls).toEqual(["get_definition_save_command", "confirm_definition_review"]);
});

test("unknown confirmation retains its command and refreshes after a failed reconciliation", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), displayed);
  harness.wire.failConfirm = true; harness.wire.failCommandRead = true;
  click("自定义"); input("保留意见"); click("同意");
  await expect.poll(() => container?.textContent).toContain("confirmation failed");
  expect(harness.wire.refreshes).toBe(1);
  const first = harness.calls.find(call => call.command === "confirm_definition_review")!.args.commandId;
  expect(harness.calls.find(call => call.command === "get_definition_save_command")!.args.commandId).toBe(first);
  expect(definitionAdjustmentDraft(`test-project:test-session:${displayed}`)).toBe("保留意见");
  click("同意");
  await expect.poll(() => harness.calls.filter(call => call.command === "get_definition_save_command").length).toBe(2);
  expect(harness.calls.filter(call => call.command === "confirm_definition_review")).toHaveLength(1);
  expect(harness.calls.filter(call => call.command === "get_definition_save_command")[1]!.args.commandId).toBe(first);
});

test("production actions send customization and approval to the displayed version through distinct IPC commands", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), displayed);
  click("自定义"); input("只修改显示版本"); click("发送调整");
  await expect.poll(() => harness.sends().length).toBe(1);
  expect(harness.sends()[0]!.args).toMatchObject({ definitionTarget: { planId: "plan:fixture", proposalEventId: displayed, fingerprint: "fixture" }, content: "只修改显示版本", messageSource: "sdable" });
  await expect.poll(() => button("同意").disabled).toBe(false);
  click("同意");
  await expect.poll(() => harness.calls.filter(call => call.command === "confirm_definition_review").length).toBe(1);
  expect(harness.calls.find(call => call.command === "confirm_definition_review")!.args.proposalEventId).toBe(displayed);
  expect(harness.calls.find(call => call.command === "confirm_definition_review")!.args.fingerprint).toBe("fixture");
  expect(harness.calls.find(call => call.command === "confirm_definition_review")!.args.planId).toBe("plan:fixture");
  expect(harness.sends()).toHaveLength(1);
});

test("a definite revision admission failure keeps its draft and permits a new explicit attempt", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`, target = displayed;
  const harness = await submissionHarness(versionRecord(id), null);
  harness.wire.refuseSend = true;
  click("修订或重试"); input("保留失败意见"); click("发送调整");
  await expect.poll(() => container?.textContent).toContain("本次操作未执行");
  expect(editor().value).toBe("保留失败意见");
  const first = harness.sends()[0]!.args;
  harness.wire.refuseSend = false;
  click("发送调整");
  await expect.poll(() => harness.sends().length).toBe(2);
  expect(harness.sends()[1]!.args.turnId).not.toBe(first.turnId);
  expect(harness.sends()[1]!.args.definitionTarget).toEqual({ planId: "plan:fixture", proposalEventId: target, fingerprint: "fixture" });
  await expect.poll(() => definitionAdjustmentDraft(`test-project:test-session:${displayed}`)).toBeUndefined();
});

test("an explicit retry after a successful empty lookup sends only the original request and retains later edits", async () => {
  const id = `slot:${crypto.randomUUID()}`, displayed = `${id}:proposal:1`;
  const harness = await submissionHarness(versionRecord(id), null);
  harness.wire.failSend = true;
  click("修订或重试"); input("原调整内容"); click("发送调整");
  await expect.poll(() => container?.textContent).toContain("接纳结果尚未确认");
  expect(container?.textContent).toContain("Submission transport unavailable");
  const original = harness.sends()[0]!.args;
  input("后来编辑的内容"); harness.wire.failSend = false;
  click("发送调整");
  await expect.poll(() => container?.textContent).toContain("原调整已接纳");
  expect(harness.sends()).toHaveLength(2);
  expect(harness.sends()[1]!.args).toEqual(original);
  expect(definitionAdjustmentDraft(`test-project:test-session:${displayed}`)).toBe("后来编辑的内容");
  expect(editor().value).toBe("后来编辑的内容");
});

test("the same Definition execution keeps its title and status position through completion and failure", async () => {
  container ??= document.body.appendChild(document.createElement("div"));

  const action = actionExecutionFixture({ id: "definition:original", projectId: "test-project", kind: "defineChange", status: "active" });
  const render = async (status: "active" | "completed" | "failed") => (await renderReact(<ActionExecutionCard execution={{ ...action, status }} locale="zh-CN" collapseCompleted />, { container: container! }));
  await render("active");
  const header = container.querySelector(".sdable-capability-card__header")!;
  const status = header.querySelector('[role="status"]')!;
  for (const [state, label] of [["active", "进行中"], ["completed", "已完成"], ["failed", "失败"]] as const) {
    await render(state);
    expect(container.querySelector(".sdable-capability-card__header")).toBe(header);
    expect(header.querySelector("strong")?.textContent).toBe("定义 Change");
    expect(header.querySelector('[role="status"]')).toBe(status);
    expect(status.textContent).toBe(label);
    expect(container.textContent).not.toMatch(/已确认|Ready|Accept/);
  }
  const open = vi.fn();
  (await renderReact(<CreatedChangeCard locale="zh-CN" result={{ id: "created:original", projectId: "test-project", title: "真实回执中的名称", introduction: "真实回执中的介绍" }} onOpen={open} />, { container: container! }));
  const created = container.querySelector(".sdable-capability-card__header")!;
  expect(created.querySelector("strong")?.textContent).toBe("创建 Change");
  expect(created.querySelector('[role="status"]')?.textContent).toBe("已创建");
  expect(container.querySelector("h3")?.textContent).toBe("真实回执中的名称");
  expect(open).not.toHaveBeenCalled();
  click("打开 Change");
  expect(open).toHaveBeenCalledExactlyOnceWith("created:original");
});
