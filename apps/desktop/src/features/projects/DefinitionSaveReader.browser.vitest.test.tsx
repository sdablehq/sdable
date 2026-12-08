import { afterEach, expect, test, vi } from "vitest";
import { useRef } from "react";
import { userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { actionExecutionFixture, agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { sessionRealtimeScopeIsRetained } from "../../state/project/sessionRealtime";
import { historyIdentity } from "../../state/project/sessionState";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import { DefinitionReviewActions } from "../chat/DefinitionReviewActions";
import { useDefinitionRecovery } from "../chat/useDefinitionRecovery";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { useAgentHistory } from "./useAgentHistory";
import { historyReaders } from "./history/historyReader";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { useActionPresentation } from "../actions/actionPresentation";
import type { DefinitionConfirmationResponse, DefinitionPlanRecord, DefinitionSaveResult, ProjectPlanEntrySnapshot } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); clearMocks(); });
const plan = (name: string) => planRecord(name, name + ":v1", { fingerprint: name + ":fp",
  review: { version: 1, locale: "zh-CN", title: name, description: name + "正文", documents: { proposal: "提案", design: "设计", specs: [], tasks: "任务" } } });
const dialog = () => document.querySelector<HTMLDialogElement>("dialog")!;
const progress = () => [...document.querySelectorAll<HTMLDialogElement>("dialog")].find(node => node.querySelector(".progress-dialog__header"))!;
const button = (label: string) => [...dialog().querySelectorAll("button")].find(node => node.textContent === label)!;
const progressButton = (label: string) => [...progress().querySelectorAll("button")].find(node => node.textContent === label);

test("A/B 资格与诊断按提案隔离，创建进度可收起重开并原位恢复原命令", async () => {
  const projectId = "reader-project", session = agentSessionFixture({ id: "reader-session", projectId, adapter: "codex", status: "connected" });
  const a = plan("A"), b = plan("B");
  const diagnostic = { code: 12345, message: "A 写入失败", data: { errorId: "A-write-failure" } };
  const recheck = vi.fn(async () => null);
  const calls: Record<string, unknown>[] = [];
  let admit!: () => void;
  let observed: DefinitionSaveResult;
  mockIPC(async (name, payload) => {
    const args = ipcArguments(payload);
    if (name === "confirm_definition_review") {
      calls.push({ name, ...args });
      if (calls.length === 1) {
        await new Promise<void>(resolve => { admit = resolve; });
        observed = { planId: a.planId, ownerActive: false, error: diagnostic, result: null,
          command: { commandId: String(args.commandId), eventId: "A-save", lastError: diagnostic,
            proposal: { eventId: "A:v1", fingerprint: "A:fp", review: a.review! },
            actionExecutionId: "A-action", changeId: "A-change", basis: { changeRevision: 1, workspaceHead: "head" } },
          createdChange: { id: "A-change", projectId, title: "A Draft", description: "创建回执", stage: "Draft" },
          action: actionExecutionFixture({ id: "A-action", projectId, sourceCommandId: String(args.commandId), kind: "defineChange", status: "failed", steps: [
            { key: "prepareWorkspace", status: "completed", dependsOn: [], startedAtMs: 1000, finishedAtMs: 2000 },
            { key: "writeDocuments", status: "failed", dependsOn: [], startedAtMs: 2000, finishedAtMs: 5000 },
            { key: "writeProposal", parentKey: "writeDocuments", status: "failed", dependsOn: [], detail: "原文档写入结果", diagnostic },
          ] }) };
      } else {
        observed = { ...observed, ownerActive: false, result: { status: "completed", actionExecutionId: "A-action", valid: true,
          changeRevision: 2, definitionFingerprint: "A:fp", requirements: [] }, error: null,
          command: { ...observed.command, lastError: null }, action: { ...observed.action!, revision: 2, status: "completed", steps: [] } };
      }
      return { kind: "accepted", save: observed };
    }
    if (name === "get_definition_save_command") { calls.push({ name, ...args }); return observed; }
    if (name === "send_agent_message") throw new Error("Confirmation created an Agent Turn");
    return null;
  }, { shouldMockEvents: true });
  function Surface({ records }: { records: DefinitionPlanRecord[] }) {
    const scope = useProjectScope(projectId);
    const model = projectEntryModelFixture({ projectScope: scope, selectedProject: null, selectedChatSession: session,
      selectedProjectIdRef: { current: projectId }, selectedChatSessionIdRef: { current: session.id }, refreshDefinitionMaterials: recheck });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => null });
    const recovery = useDefinitionRecovery("zh-CN", recheck, scope);
    const presentation = useActionPresentation();
    return <ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }} sessionViews={["definition-plan"]} scope="global" changeContext={null} title="保存会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={records} identity={session.id} locale="zh-CN" refreshMaterials={recheck}
        renderActions={(id, value, placement, decision) => <DefinitionReviewActions proposalEventId={id} review={value} placement={placement ?? "positioned"} decision={decision}
          projectPlan={records.find(record => record.latestProposalEventId === id)} projectId={projectId} sessionId={session.id} creatingChange
          commands={[]} actions={[]} results={[]} locale="zh-CN" revisionDisabled onOpenChange={() => {}} recoveryFeedback={recovery.feedback} onResume={recovery.resume}
          onSubmit={(plan, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(plan, proposal, fingerprint, content,
            { model: "", reasoningEffort: null, serviceTier: null }, approved, target)} />}>
        <output data-testid="presentation">{presentation?.commandId ?? ""}</output><textarea aria-label="普通草稿" defaultValue="会话草稿" />
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  const blockedB = { ...b, reviewReason: "target-conflict", diagnostics: [{ code: 500, message: "B 目标冲突", data: { errorId: "B-target" } }] };
  const view = await render(<Surface records={[{ ...a, reviewReason: "qualification-checking" }, blockedB]} />);
  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  await userEvent.click(entry());
  expect(dialog().textContent).toContain("A正文");
  expect(dialog().textContent).toContain("正在核对当前目标资格");
  expect(button("确认并创建").disabled).toBe(true);
  expect(button("重新校验资格")).toBeUndefined();
  await userEvent.click(dialog().querySelector<HTMLButtonElement>('[aria-label="刷新方案材料与资格"]')!);
  expect(recheck).toHaveBeenCalledTimes(1);
  await view.rerender(<Surface records={[a, blockedB]} />);
  await userEvent.click(button("方案2"));
  expect(dialog().textContent).toContain("B-target");
  expect(button("确认并创建").disabled).toBe(true);
  await userEvent.click(button("方案1"));
  expect(dialog().textContent).not.toContain("B-target");
  await userEvent.click(button("确认并创建"));
  expect(progress()).toBeTruthy();
  expect(progress().textContent).toContain("确认并创建");
  expect(dialog().querySelector(".plan-confirmation-card")).toBeNull();
  await vi.waitFor(() => expect(button("创建中")).toBeTruthy());
  expect(progress().querySelector(".action-execution-dialog__progress button")).toBeNull();
  expect(calls).toHaveLength(1);
  expect(calls[0]).toMatchObject({ projectId, planId: "A", proposalEventId: "A:v1", fingerprint: "A:fp" });
  expect(document.querySelector('[data-testid="presentation"]')?.textContent).toBe("");
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
  expect(progress()).toBeUndefined();
  await userEvent.click(button("方案2"));
  admit();
  await expect.poll(() => recheck.mock.calls.length).toBe(2);
  expect(dialog().textContent).toContain("B正文");
  expect(dialog().textContent).not.toContain("A-write-failure");
  await userEvent.click(button("方案1"));
  expect(dialog().querySelector(".definition-save")).toBeNull();
  await userEvent.click(button("创建中"));
  expect(progress().textContent).toContain("Draft 已创建；完整方案尚未保存。");
  expect(progress().textContent).toContain("A Draft");
  expect(progress().textContent).toContain("A-write-failure");
  const roots = progress().querySelectorAll("[data-orientation=horizontal] > li");
  expect(Array.from(roots, node => node.getAttribute("data-step-id"))).toEqual(["prepareWorkspace", "writeDocuments"]);
  expect(roots[1]!.querySelector("time")?.dateTime).toMatch(/^PT3(?:\.0+)?S$/);
  await userEvent.click(roots[1]!.querySelector("button")!);
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[aria-label="进度详情"]')!);
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[data-step-id="writeProposal"] button')!);
  expect(progress().textContent).toContain("原文档写入结果");
  await userEvent.click(progressButton("继续保存已确认方案")!);
  await expect.poll(() => progress().querySelector(".progress-dialog__operations")?.textContent).toBe("已完成");
  expect(calls.map(call => call.name)).toEqual(["confirm_definition_review", "get_definition_save_command", "confirm_definition_review"]);
  expect(calls[2]).toEqual(calls[0]); expect(calls[1]?.commandId).toEqual(calls[0]?.commandId);
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
  expect(progress()).toBeUndefined();
  expect(button("打开 Change")).toBeTruthy();
  expect(dialog().querySelector(".definition-recovery, .plan-confirmation-card, .definition-save")).toBeNull();
  console.info("definition-save-observation", JSON.stringify({
    calls, roots: Array.from(roots, node => ({ step: node.getAttribute("data-step-id"), duration: node.querySelector("time")?.dateTime })),
    created: "A Draft", finalStatus: button("打开 Change")?.textContent,
  }));
  expect(document.querySelector<HTMLTextAreaElement>('[aria-label="普通草稿"]')?.value).toBe("会话草稿");
});

test("离开会话释放阅读与订阅，返回后保留创建回执并显式重试未绑定的原命令", async () => {
  const projectId = "partial-save-project";
  const a = plan("来源方案"), b = plan("其他方案");
  const source = agentSessionFixture({ id: "source-session", title: "来源会话", projectId, adapter: "codex", status: "connected" });
  const other = agentSessionFixture({ id: "other-session", title: "其他会话", projectId, adapter: "codex", status: "connected" });
  const plans = new Map([[source.id, a], [other.id, b]]);
  const diagnostic = { code: 12345, message: "创建后绑定失败", data: { errorId: "draft-binding-failed" } };
  const savedDraft = { id: "exact-created-draft", projectId, title: "精确创建的 Draft", description: "原创建回执", stage: "Draft" as const };
  const calls: Record<string, unknown>[] = [];
  const entries: string[] = [], materials: string[] = [], subscriptions: string[] = [];
  const onOpenChange = vi.fn();
  let rejectLateRead: ((error: Error) => void) | undefined;
  let finishOriginalSave: ((response: DefinitionConfirmationResponse) => void) | undefined;
  let holdSourceRead = false;
  let sequence = 0;
  let sourceRevision = 0;
  let otherRevision = 0;
  let grouped = false;
  let observed: DefinitionSaveResult | undefined;
  const actionExecutionId = "original-save-action";
  mockIPC((name, payload) => {
    const args = ipcArguments(payload);
    const sessionId = String(args.sessionId);
    switch (name) {
      case "get_session_navigation_projection": return {
        session: sessionId === source.id ? source : other,
        sessionViews: ["definition-plan"], eventCount: 0, unreadCount: 0, activeTurn: false,
      };
      case "read_project_plan_entry":
        entries.push(sessionId);
        return { epoch: "save-epoch", sessionRevision: sessionId === source.id ? sourceRevision : otherRevision, available: true,
          latestVersions: { [plans.get(sessionId)!.planId]: 1 }, anchors: [], complete: false } satisfies ProjectPlanEntrySnapshot;
      case "read_session_realtime_snapshot":
        subscriptions.push(sessionId);
        return { ...sessionRealtimeSnapshot({ sessionId, epoch: "save-epoch", sequence }),
          definition: { sessionRevision: sessionId === source.id ? sourceRevision : otherRevision, changeRevision: 0 } };
      case "list_agent_events": return { messages: [], messageRevisions: {}, historySnapshotGeneration: 1, history: { kind: "loaded" },
        governanceEvents: [], governanceReadThroughSequence: null, beforeCursor: null, hasMore: false };
      case "read_definition_materials": {
        materials.push(sessionId);
        if (sessionId === source.id && holdSourceRead) {
          return new Promise((_resolve, reject) => { rejectLateRead = reject; });
        }
        const record = plans.get(sessionId)!;
        const save = sessionId === source.id ? observed : undefined;
        return { governanceEvents: [], governanceReadThroughSequence: null,
          definitionPlans: [{ ...record, versionSequence: 1, qualificationBasis: "basis",
            ...(save && { currentProposalEventId: null, versionConfirmed: true, createdChange: save.createdChange }) }],
          definitionSaveCommands: save ? [save.command] : [], definitionSaveResults: save ? [save] : [] };
      }
      case "read_definition_qualification": return { proposalEventId: args.proposalEventId, basis: "basis",
        fingerprint: args.proposalEventId === a.latestProposalEventId ? a.fingerprint : b.fingerprint, reason: null, diagnostics: [],
        ...(grouped && args.proposalEventId === b.latestProposalEventId ? { state: "initiative", initiative: {
          kind: "draft", initiativeId: "new-group", title: "待审专项", initiativePlanId: "new-group", initiativePlanVersionId: "group:v1",
        } } : { state: "eligible" }) };
      case "get_definition_save_command":
        calls.push({ name, ...args });
        return observed;
      case "confirm_definition_review": {
        calls.push({ name, ...args });
        if (!observed) return new Promise<DefinitionConfirmationResponse>(resolve => { finishOriginalSave = resolve; });
        const command = { ...observed.command, changeId: savedDraft.id, lastError: null };
        const action = actionExecutionFixture({ id: command.actionExecutionId, projectId, sourceCommandId: command.commandId,
          kind: "defineChange", status: "completed", outputs: ["proposal", "spec", "design", "tasks"].map(kind => ({ kind, label: kind })) });
        observed = { ...observed, command, action, error: null,
          result: { status: "completed", actionExecutionId: action.id, valid: true, changeRevision: 2, definitionFingerprint: command.proposal.fingerprint, requirements: [] } };
        return { kind: "accepted", save: observed };
      }
      case "send_agent_message": throw new Error("Confirmation created an Agent Turn");
      default: return null;
    }
  }, { shouldMockEvents: true });

  let scope: ReturnType<typeof useProjectScope>;
  function Surface({ session }: { session: typeof source }) {
    scope = useProjectScope(projectId);
    const visible = useRef(session.id);
    visible.current = session.id;
    const history = useAgentHistory({ projectScope: scope, session, enabled: true, refreshKey: "", visibleSessionId: () => visible.current, onGovernanceRead: async () => {} });
    const model = projectEntryModelFixture({ projectScope: scope, selectedChatSession: session, selectedChatSessionIdRef: visible,
      selectedProjectIdRef: { current: projectId }, refreshDefinitionMaterials: history.refreshMaterials });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => null });
    const recovery = useDefinitionRecovery("zh-CN", history.refreshMaterials, scope);
    return <ProjectChatWorkspace projectId={projectId} chatSurface={{ kind: "established", sessionId: session.id }} selectedSession={session}
      changes={[]} t={model.t} locale="zh-CN" sending={false} archivingSessionId={null} onBack={() => {}} onOpenDiscussion={() => {}} onOpenDetail={() => {}} onArchive={() => {}}
      content={<DefinitionPlanWorkspace records={history.definitionPlans} identity={session.id} locale="zh-CN" materialRead={history.materialRead}
        retainMaterials={history.retainMaterials} retryMaterials={history.retryMaterials} refreshMaterials={history.refreshMaterials}
        renderActions={(id, review, placement, decision) => <DefinitionReviewActions proposalEventId={id} review={review} placement={placement ?? "positioned"} decision={decision}
          projectPlan={history.definitionPlans.find(record => record.latestProposalEventId === id)} projectId={projectId} sessionId={session.id} creatingChange
          commands={history.definitionSaveCommands} actions={[]} results={history.definitionSaveResults} locale="zh-CN" revisionDisabled
          onOpenChange={onOpenChange} recoveryFeedback={recovery.feedback} onResume={recovery.resume}
          onSubmit={(plan, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(plan, proposal, fingerprint, content,
            { model: "", reasoningEffort: null, serviceTier: null }, approved, target)} />}>
        <textarea aria-label="会话草稿" />
      </DefinitionPlanWorkspace>} />;
  }

  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  const retained = (sessionId: string) => sessionRealtimeScopeIsRetained(scope, { sessionId });
  const sourceReader = () => historyReaders.get(scope)?.get(historyIdentity(source));
  const publishSource = () => emit("sdable-session-realtime", { kind: "definition", projectId, sessionId: source.id,
    epoch: "save-epoch", sequence: ++sequence, payload: { cause: "projectPlanChanged", sessionRevision: ++sourceRevision, changeRevision: 0, materialRef: a.planId } });

  const view = await render(<Surface session={source} />);
  await expect.poll(() => entry()?.disabled).toBe(false);
  await userEvent.click(entry());
  await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
  await userEvent.click(button("确认并创建"));
  await expect.poll(() => finishOriginalSave).toBeTypeOf("function");
  const commandId = String(calls[0]?.commandId);
  holdSourceRead = true;
  await publishSource();
  await expect.poll(() => rejectLateRead).toBeTypeOf("function");
  expect(sourceReader()?.materialConsumers).toBe(1);
  expect(retained(source.id)).toBe(true);
  const sourceMaterialCount = materials.filter(id => id === source.id).length;

  await view.rerender(<Surface session={other} />);
  expect(dialog()).toBeNull();
  expect(sourceReader()?.materialConsumers).toBe(0);
  expect(retained(source.id)).toBe(false);
  expect(retained(other.id)).toBe(true);
  await expect.poll(() => entry()?.disabled).toBe(false);
  await userEvent.fill(document.querySelector<HTMLTextAreaElement>('[aria-label="会话草稿"]')!, "其他会话草稿");
  await userEvent.click(entry());
  await expect.poll(() => dialog()?.textContent).toContain("其他方案正文");
  const publishGroup = (pending: boolean) => {
    grouped = pending;
    return emit("sdable-session-realtime", { kind: "definition", projectId, sessionId: other.id,
      epoch: "save-epoch", sequence: ++sequence,
      payload: { cause: "projectPlanChanged", sessionRevision: ++otherRevision, changeRevision: 0, materialRef: "new-group" } });
  };
  await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
  await publishGroup(true);
  await expect.poll(() => button("打开专项")?.disabled).toBe(false);
  expect(button("确认并创建")).toBeUndefined();
  await publishGroup(false);
  await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
  expect(button("打开专项")).toBeUndefined();
  const otherDialog = dialog();
  const otherMaterialCount = materials.filter(id => id === other.id).length;
  observed = { planId: a.planId, command: { commandId, actionExecutionId, changeId: null, eventId: a.latestProposalEventId!,
    proposal: { eventId: a.latestProposalEventId!, fingerprint: a.fingerprint!, review: a.review! }, lastError: diagnostic,
    basis: { changeRevision: 1, workspaceHead: "head" } }, action: null, result: null, error: diagnostic, ownerActive: false, createdChange: savedDraft };
  rejectLateRead!(new Error("来源会话迟到读取失败"));
  finishOriginalSave!({ kind: "accepted", save: observed });
  await publishSource();
  await expect.poll(() => scope.store.getState().sessions.definitionSaves[a.latestProposalEventId!]?.acceptedSave?.createdChange?.id).toBe(savedDraft.id);
  expect(dialog()).toBe(otherDialog);
  expect(dialog().textContent).toContain("其他方案正文");
  expect(dialog().textContent).not.toMatch(/draft-binding-failed|来源会话迟到读取失败|精确创建的 Draft/);
  expect(document.querySelector<HTMLTextAreaElement>('[aria-label="会话草稿"]')?.value).toBe("其他会话草稿");
  expect(materials.filter(id => id === source.id)).toHaveLength(sourceMaterialCount);
  expect(materials.filter(id => id === other.id)).toHaveLength(otherMaterialCount);
  expect(calls).toHaveLength(1);

  holdSourceRead = false;
  await view.rerender(<Surface session={source} />);
  expect(dialog()).toBeNull();
  expect(retained(other.id)).toBe(false);
  expect(retained(source.id)).toBe(true);
  await expect.poll(() => entries.filter(id => id === source.id).length).toBeGreaterThan(1);
  await expect.poll(() => subscriptions.filter(id => id === source.id).length).toBeGreaterThan(1);
  expect(materials.filter(id => id === source.id)).toHaveLength(sourceMaterialCount);
  await userEvent.click(entry());
  await expect.poll(() => materials.filter(id => id === source.id).length).toBeGreaterThan(sourceMaterialCount);
  expect(dialog().querySelector(".definition-save")).toBeNull();
  expect(button("确认并创建")).toBeUndefined();
  await expect.poll(() => button("创建中")).toBeTruthy();
  expect(progress()).toBeUndefined();
  await userEvent.click(button("创建中"));
  await expect.poll(() => progress()?.textContent).toContain("Draft 已创建；完整方案尚未保存。");
  expect(progress().textContent).toContain("draft-binding-failed");
  expect(progress().textContent).toContain(savedDraft.title);
  expect(button("打开 Change")).toBeUndefined();
  expect(calls).toHaveLength(1);
  await userEvent.click(progressButton("继续保存已确认方案")!);
  await expect.poll(() => progress()?.querySelector(".progress-dialog__operations")?.textContent).toBe("已完成");
  for (const redundant of ["生成内容", "proposal.md", "增量 specs", "design.md", "tasks.md", savedDraft.title, "Change 已创建；完整方案已保存。"]) {
    expect(progress().textContent).not.toContain(redundant);
  }
  expect(calls.map(call => call.name)).toEqual(["confirm_definition_review", "get_definition_save_command", "confirm_definition_review"]);
  expect(calls[1]?.commandId).toBe(commandId);
  expect(calls[2]).toEqual(calls[0]);
  const displayedAction = progress().querySelector("[data-execution-id]")?.getAttribute("data-execution-id");
  expect(displayedAction).toBe(actionExecutionId);
  expect(progressButton("继续保存已确认方案")).toBeUndefined();
  const finalStatus = progress().querySelector(".progress-dialog__operations")?.textContent;
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
  expect(progress()).toBeUndefined();
  await userEvent.click(button("打开 Change"));
  expect(onOpenChange).toHaveBeenCalledExactlyOnceWith(savedDraft.id);
  console.info("partial-definition-save-session-observation", JSON.stringify({ entries, materials, subscriptions, calls,
    createdChange: savedDraft.id, actionExecutionId: displayedAction, finalStatus }));
});

test.each(["关闭重开", "绑定 Change 后移出专项"])("缓存的待审成员资格支持%s", async scenario => {
  const projectId = `grouped-reader-${scenario}`;
  const bound = scenario === "绑定 Change 后移出专项";
  const session = agentSessionFixture({ id: "grouped-session", projectId, adapter: "codex", status: "connected",
    subject: bound ? { kind: "change", changeId: "related-change" } : null });
  const record = plan("待审成员");
  let grouped = !bound;
  let materials = 0;
  let qualifications = 0;
  let sequence = 0;
  const reopenCheck = Promise.withResolvers<void>();
  mockIPC(async command => {
    if (command === "read_definition_materials") {
      materials += 1;
      return { governanceEvents: [], governanceReadThroughSequence: null,
        definitionPlans: [{ ...record, versionSequence: 1, qualificationBasis: "same-material" }] };
    }
    if (command === "read_definition_qualification") {
      qualifications += 1;
      if (!bound && qualifications === 2) await reopenCheck.promise;
      return { proposalEventId: record.latestProposalEventId, fingerprint: record.fingerprint, basis: "same-material", reason: null, diagnostics: [],
        ...(grouped ? { state: "initiative", initiative: { kind: "draft", initiativeId: "group", title: "待审专项",
          initiativePlanId: "group", initiativePlanVersionId: "group:v1" } } : { state: "eligible" }) };
    }
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: session.id, epoch: "group-epoch" });
    if (command === "list_agent_events") return { messages: [], messageRevisions: {}, historySnapshotGeneration: 1, history: { kind: "loaded" },
      governanceEvents: [], governanceReadThroughSequence: null, beforeCursor: null, hasMore: false };
    return null;
  }, { shouldMockEvents: true });

  function Surface() {
    const projectScope = useProjectScope(projectId);
    const history = useAgentHistory({ projectScope, session, enabled: true, refreshKey: "", visibleSessionId: () => session.id,
      onGovernanceRead: async () => {} });
    return <ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }} sessionViews={["definition-plan"]}
      scope="global" changeContext={null} title="审核会话" chatLabel="会话" backNavigation={null} viewTabs={null}
      lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace identity={session.id} records={history.definitionPlans} locale="zh-CN" materialRead={history.materialRead}
        retainMaterials={history.retainMaterials}
        renderActions={(id, review) => <DefinitionReviewActions proposalEventId={id} review={review} projectPlan={history.definitionPlans[0]}
          projectId={projectId} sessionId={session.id} creatingChange commands={[]} actions={[]} results={[]} locale="zh-CN" recoveryFeedback={null}
          onOpenChange={() => {}} onResume={async () => {}} onSubmit={async () => {}} />}>
        <textarea aria-label="会话草稿" />
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }

  await render(<Surface />);
  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  await userEvent.click(entry());
  const publishGroup = (pending: boolean) => {
    grouped = pending;
    return emit("sdable-session-realtime", { kind: "definition", projectId, sessionId: session.id,
      epoch: "group-epoch", sequence: ++sequence,
      payload: { cause: "projectPlanChanged", sessionRevision: sequence, changeRevision: 0, materialRef: "group" } });
  };
  if (bound) {
    await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
    await publishGroup(true);
  }
  await expect.poll(() => button("打开专项")?.disabled).toBe(false);
  const previousMaterials = materials;
  const previousQualifications = qualifications;
  if (bound) {
    await publishGroup(false);
    await expect.poll(() => materials).toBeGreaterThan(previousMaterials);
    await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
    expect(button("打开专项")).toBeUndefined();
    expect(qualifications).toBeGreaterThan(previousQualifications);
  } else {
    await userEvent.click(dialog().querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
    await userEvent.click(entry());
    await expect.poll(() => materials).toBeGreaterThan(previousMaterials);
    await expect.poll(() => qualifications).toBeGreaterThan(previousQualifications);
    expect(button("打开专项").disabled).toBe(true);
    reopenCheck.resolve();
    await expect.poll(() => button("打开专项")?.disabled).toBe(false);
  }
});

test("创建提交失败只属于原提案，切换方案不显示不适用的创建入口", async () => {
  const projectId = "creation-isolation-project";
  const session = agentSessionFixture({ id: "creation-isolation-session", projectId, adapter: "codex", status: "connected" });
  const a = plan("A"), b = plan("B");
  const records = [
    { ...a, fingerprint: a.fingerprint },
    { ...b, fingerprint: b.fingerprint, versionConfirmed: true, currentProposalEventId: null },
  ];
  const calls: Record<string, unknown>[] = [];
  mockIPC(async (name, payload) => {
    const args = ipcArguments(payload);
    if (name === "confirm_definition_review") { calls.push({ name, ...args }); throw new Error("A 提交被拒"); }
    if (name === "get_definition_save_command") {
      calls.push({ name, ...args });
      if (calls.filter(call => call.name === "confirm_definition_review").length === 2) throw new Error("查询结果失败");
      return null;
    }
    if (name === "send_agent_message") throw new Error("Confirmation created an Agent Turn");
    return null;
  }, { shouldMockEvents: true });
  function Surface() {
    const scope = useProjectScope(projectId);
    const model = projectEntryModelFixture({ projectScope: scope, selectedProject: null, selectedChatSession: session,
      selectedProjectIdRef: { current: projectId }, selectedChatSessionIdRef: { current: session.id }, refreshDefinitionMaterials: async () => null });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => null });
    return <ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }} sessionViews={["definition-plan"]} scope="global" changeContext={null}
      title="隔离会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={records} identity={session.id} locale="zh-CN" materialRead={{ loaded: true, loading: false, error: null }}
        renderActions={(id, review, placement, decision) => <DefinitionReviewActions proposalEventId={id} review={review} placement={placement ?? "positioned"} decision={decision}
          projectPlan={records.find(record => record.latestProposalEventId === id)} projectId={projectId} sessionId={session.id} creatingChange
          commands={[]} actions={[]} results={[]} locale="zh-CN" revisionDisabled onOpenChange={() => {}} recoveryFeedback={null} onResume={async () => {}}
          onSubmit={(planId, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(planId, proposal, fingerprint, content,
            { model: "", reasoningEffort: null, serviceTier: null }, approved, target)} />}>
        {null}
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  await render(<Surface />);
  const entry = document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  flushSync(() => entry.click());
  await expect.poll(() => button("确认并创建")?.disabled).toBe(false);
  await userEvent.click(button("确认并创建"));
  await expect.poll(() => progress()?.textContent).toContain("A 提交被拒");
  expect(progressButton("重新查看创建结果")).toBeUndefined();
  await userEvent.click(progress().querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
  await userEvent.click(button("方案2"));
  expect(button("确认并创建")).toBeUndefined();
  expect(button("创建中")).toBeUndefined();
  await userEvent.click(button("方案1"));
  await expect.poll(() => button("确认并创建")).toBeTruthy();
  await userEvent.click(button("确认并创建"));
  await expect.poll(() => calls.filter(call => call.name === "confirm_definition_review")).toHaveLength(2);
  const confirmed = calls.filter(call => call.name === "confirm_definition_review");
  expect(confirmed[1]?.commandId).toBe(confirmed[0]?.commandId);
  await expect.poll(() => progressButton("重新查看创建结果")).toBeTruthy();
});
