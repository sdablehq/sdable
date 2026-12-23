import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { useState } from "react";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { ChatWorkspace } from "./ChatWorkspace";
import { DefinitionPlanWorkspace } from "./DefinitionPlanWorkspace";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { actionExecutionFixture, agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { projectScopes } from "../../lib/desktop";
import { useProjectScope } from "../../state/project/useProjectStore";
import { planRecord } from "./definitionPlanTestFixtures";
import { DefinitionReviewActions } from "./DefinitionReviewActions";
import { applyDefinitionQualification } from "../projects/history/definitionMaterials";
import { useProjectEntrySessionActions } from "../projects/useProjectEntrySessionActions";
import type { DefinitionConfirmationResponse, DefinitionPlanRecord, InitiativeConfirmationProgress, InitiativePlanProposalMaterial, InitiativePlanReading, InitiativeRecord, InitiativeReviewEntry, InitiativePlanAnchorSummary, SessionEvent } from "../../types/session";
import type { InitiativeProgressRead } from "./InitiativeCreationProgress";
import "../../styles/app.scss";

async function scopeIPC(command: string) {
  if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: "s", changeId: null });
  if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
  if (command === "list_session_messages") return { messages: [], paused: false, error: null };
  if (command === "get_projection_invalidation_revision") return 1;
  throw new Error(command);
}
beforeEach(() => mockIPC(scopeIPC, { shouldMockEvents: true }));

afterEach(async () => {
  delete document.documentElement.dataset.theme;
  await cleanup();
  clearMocks();
});

const baseline = {
  capability: "reader",
  content: "## Requirements\n\n### Requirement: Reading\n\nThe old content.\n\n#### Scenario: Same\n\n- **WHEN** Reading\n- **THEN** Show the text.",
};
const review: InitiativePlanReading["review"] = {
  version: 1,
  locale: "zh-CN",
  title: "方案甲标题",
  description: "甲的完整正文",
  documents: { proposal: "甲的提案", design: "甲的设计", tasks: "甲的任务", specs: [{
    capability: "reader",
    content: "## MODIFIED Requirements\n\n### Requirement: Reading\n\nThe new content.\n\n#### Scenario: Same\n\n- **WHEN** Reading\n- **THEN** Show the text.",
  }] },
};
const members = [
  { member: { kind: "plan" as const, planId: "a", versionId: "va" }, dependsOn: [], title: review.title ?? null, description: review.description, changeStage: null },
  { member: { kind: "plan" as const, planId: "b", versionId: "vb" }, dependsOn: ["a"], title: "方案乙标题", description: "乙的正文", changeStage: null },
];
function proposal(initiativeId: string, versionId: string, title: string, target: InitiativePlanProposalMaterial["target"] = { kind: "create" }): InitiativePlanProposalMaterial {
  return {
    initiativeId, target, destinationRef: "main", baseCommit: "b".repeat(40), confirmed: false,
    versions: [{ versionId, sequence: 3, title, description: `${title}说明`, fingerprint: versionId,
      members, check: null, confirmed: false, canConfirm: true }],
  };
}
const alpha = proposal("alpha", "alpha:latest", "最新目标甲");
const beta = proposal("beta", "beta:latest", "目标乙");
const messageSource = (event: string) => ({ assistantEventId: event, afterPartId: `${event}:tool` });
const messages: SessionEvent[] = [
  ["registration", "sdable_create_initiative_plan", "complete"],
  ["failed", "sdable_submit_initiative_plan", "error"],
  ["submission-z", "sdable_submit_initiative_plan", "complete"],
  ["submission-a", "sdable_submit_initiative_plan", "complete"],
  ["member", "sdable_create_definition_plan", "complete"],
].map(([eventId, toolName, status], index) => ({
  eventId: eventId!, sequence: index + 1, kind: "assistantMessage", content: "",
  parts: [{
    id: messageSource(eventId!).afterPartId, kind: "toolCall", text: "",
    toolName: toolName!, arguments: "{}", argumentsTruncated: false, result: "{}",
    resultTruncated: false, actionExecutionId: null, status: status === "error" ? "failed" : "complete",
  }],
}));
const eventAnchors: InitiativePlanAnchorSummary[] = [
  ["registration", "登记目标"], ["submission-z", "送审目标"], ["submission-a", "再次送审目标"],
].map(([requestId, title], index) => ({
  requestId: requestId!, initiativeId: "alpha", versionId: index ? "alpha:old" : "alpha:initial",
  title: title!, fingerprint: "old", sourceAnchor: messageSource(requestId!),
  reviewIdentity: "alpha", registered: index === 0,
}));
const grouped = {
  kind: "draft" as const, initiativeId: "alpha", title: "旧标题", versionId: "alpha:old",
  initiativePlanId: "alpha", initiativePlanVersionId: "alpha:old",
};

const formed: InitiativeRecord = {
  initiativeId: "alpha", title: "成立的专项", description: "专项说明", status: "Active", ready: false,
  canSetPrepared: false, source: { initiativePlanId: "alpha", versionId: "alpha:latest", fingerprint: "alpha:latest" },
  members: [{ changeId: "change:a", dependsOn: [], title: "方案甲标题", description: "甲的完整正文", stage: "Draft" }],
  versions: [], currentVersion: { versionId: "approved", initiativeId: "alpha", sequence: 1,
    title: "成立的专项", description: "专项说明", fingerprint: "approved", members: [],
    draftVersionId: "alpha:latest", draftFingerprint: "alpha:latest" },
  mappings: [{ planId: "b", planVersionId: "vb", changeId: "change:b" }],
};

const approved = proposal("alpha", "approved", formed.title);
approved.confirmed = true;
approved.versions = approved.versions.map(version => ({ ...version, confirmed: true, canConfirm: false }));

const reviewSession = agentSessionFixture({ id: "s", projectId: "p", adapter: "codex", status: "connected" });

function IndividualReview({ record }: { record: DefinitionPlanRecord }) {
  const projectScope = useProjectScope(reviewSession.projectId);
  const model = projectEntryModelFixture({ projectScope, selectedChatSession: reviewSession,
    selectedProjectIdRef: { current: reviewSession.projectId }, selectedChatSessionIdRef: { current: reviewSession.id } });
  const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => null });
  return <DefinitionReviewActions proposalEventId={record.latestProposalEventId!} review={record.review!}
    projectPlan={record} projectId={reviewSession.projectId} sessionId={reviewSession.id} creatingChange
    commands={[]} actions={[]} results={[]} locale="zh-CN" recoveryFeedback={null}
    onOpenChange={() => {}} onResume={async () => {}}
    onSubmit={(plan, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(plan, proposal, fingerprint, content,
      { model: "", reasoningEffort: null, serviceTier: null }, approved, target)} />;
}

function Harness({ initialFailure = false, revise = false, empty = false, accepted = false, removed = false, onlyAlpha = false, revisionMembers, candidateMembers, individual,
  completion = [false, false], confirm = async () => ({}), readProgress }: {
  initialFailure?: boolean;
  revise?: boolean;
  empty?: boolean;
  accepted?: boolean;
  removed?: boolean;
  onlyAlpha?: boolean;
  revisionMembers?: typeof members;
  candidateMembers?: typeof members;
  individual?: { qualified: boolean };
  completion?: boolean[];
  confirm?: (input: { initiativeId: string; versionId: string; fingerprint: string; commandId: string }) => Promise<unknown>;
  readProgress?: InitiativeProgressRead;
}) {
  const [owner] = useState(createWorkspaceStore);
  const [failure, setFailure] = useState(initialFailure);
  const revision = proposal("revision", "revision:latest", "更新目标甲", { kind: "revise", initiativeId: "alpha" });
  if (revisionMembers) revision.versions = revision.versions.map(version => ({ ...version,
    members: revisionMembers, canConfirm: revisionMembers.length > 0 }));
  const current = revise ? revision
    : accepted ? approved
    : empty ? { ...alpha, versions: alpha.versions.map(version => ({ ...version, members: [], canConfirm: false })) }
    : candidateMembers ? { ...alpha, versions: alpha.versions.map(version => ({
      ...version, versionId: candidateMembers.length === members.length ? "alpha:readded" : "alpha:removed",
      fingerprint: candidateMembers.length === members.length ? "alpha:readded" : "alpha:removed",
      members: candidateMembers, canConfirm: candidateMembers.length > 0,
    })) } : alpha;
  const proposals = removed ? (onlyAlpha ? [] : [beta]) : empty || onlyAlpha ? [current] : [current, beta];
  const reviewed = accepted && revise ? [approved, ...proposals] : proposals;
  const attribution = accepted ? { ...grouped, kind: "initiative" as const, versionId: "approved" } : grouped;
  const entries: InitiativeReviewEntry[] = proposals.map((item, index) => ({
    initiativeId: item.initiativeId === "revision" ? "alpha" : item.initiativeId, initiativePlanId: item.initiativeId,
    versionId: item.versions[0]!.versionId, title: item.versions[0]!.title, complete: (accepted && !revise && index === 0) || (completion[index] ?? false),
  }));
  const planReading: InitiativePlanReading = { review, currentSpecs: failure ? [] : [baseline],
    currentSpecsError: failure ? "fixed base unavailable" : undefined, currentContexts: [] };
  const aRecord = planRecord("a", "va", { ...planReading, fingerprint: "a:fp" });
  const bRecord = planRecord("b", "vb", { ...planReading, fingerprint: "b:fp", review: { ...review, title: "方案乙标题" } });
  const records = individual?.qualified ? applyDefinitionQualification([aRecord, bRecord], {
    proposalEventId: "va", state: "initiative", initiative: grouped, basis: "basis", fingerprint: "a:fp", reason: null, diagnostics: [],
  }, false) : [aRecord, bRecord];
  return <WorkspaceStoreContext.Provider value={owner}>
    <ChatWorkspace scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null}
      viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档" sessionViews={["definition-plan"]}
      projectPlanEntry={{ available: true, initiativeEntries: entries, initiativeAnchors: eventAnchors, retry: () => {},
        anchors: [{ planId: "b", proposalEventId: "vb", title: "方案乙标题", confirmed: false,
          sourceAnchor: messageSource("member"), ...(removed ? {} : { initiative: attribution }) }] }}>
      <DefinitionPlanWorkspace identity="session" locale="zh-CN" onConfirmInitiative={confirm}
        onReadInitiativeProgress={readProgress}
        renderActions={id => individual && <IndividualReview record={records.find(record => record.latestProposalEventId === id)!} />}
        records={records}
        initiativeMaterials={{ proposals: reviewed, initiatives: accepted && !removed ? [formed] : [],
          planReadings: { va: planReading, vb: { ...planReading, review: { ...review, title: "方案乙标题", description: "乙的正文" } } } }}
        refreshMaterials={async () => setFailure(false)}>
        <AssistantThread {...assistantThreadFixtureProps({ projectId: "p", sessionId: "s", events: messages })} />
      </DefinitionPlanWorkspace>
    </ChatWorkspace>
  </WorkspaceStoreContext.Provider>;
}

const dialog = () => page.getByRole("dialog");
const creationElement = () => [...document.querySelectorAll("dialog")]
  .find(node => node.querySelector("h2")?.textContent === "创建专项") ?? null;
const creation = () => page.elementLocator(creationElement()!);
const closeCreation = async () => {
  await creation().getByRole("button", { name: "关闭", exact: true }).click();
};
const tab = (name: string) => dialog().getByRole("tab", { name, exact: true });
const close = () => dialog().getByRole("button", { name: "关闭", exact: true }).click();
const entry = () => page.elementLocator(document.querySelector<HTMLButtonElement>('.definition-plan-entry button[aria-label^="专项"]')!);

test("专项只有一个固定按钮，按精确结果聚合并在重开时保留专项", async () => {
  const view = await render(<Harness completion={[true, false]} />);
  await expect.element(entry()).toBeVisible();
  expect(entry().element().querySelector(".definition-plan-entry__done")).toBeNull();
  await entry().click();
  await tab("专项2").click();
  await close();
  await expect.element(entry()).toHaveFocus();
  await entry().click();
  await expect.element(tab("专项2")).toHaveAttribute("aria-selected", "true");
  await close();
  await view.rerender(<Harness completion={[true, true]} />);
  expect(entry().element().querySelector(".definition-plan-entry__done")).not.toBeNull();
  await view.rerender(<Harness revise completion={[false, true]} />);
  expect(entry().element().querySelector(".definition-plan-entry__done")).toBeNull();
});

test("登记和旧送审 pill 读同一最新正文，成员入口选中对应方案", async () => {
  await render(<Harness />);
  await expect.element(page.getByText("已登记", { exact: true })).toBeVisible();
  const failed = document.querySelector('[data-turn-output="failed"]');
  expect(failed).not.toBeNull();
  expect(failed?.closest(".assistant-message-window__item")?.querySelector(".definition-plan-anchor")).toBeNull();
  for (const [index, anchor] of eventAnchors.entries()) {
    const pills = document.querySelectorAll(`[data-interaction-id="${anchor.requestId}"]`);
    expect(pills).toHaveLength(1);
    const row = pills[0]?.closest(".assistant-message-window__item");
    expect(row?.querySelector("[data-turn-output]")?.getAttribute("data-turn-output")).toBe(anchor.requestId);
    expect(pills[0]?.querySelector("small")?.textContent).toBe(index ? "已送审" : "已登记");
    const title = anchor.title;
    await page.getByRole("button", { name: `专项 · ${title}` }).click();
    await expect.element(dialog().getByRole("heading", { name: "最新目标甲", exact: true })).toBeVisible();
    await expect.element(tab("专项1")).toHaveAttribute("aria-selected", "true");
    expect(dialog().element().textContent).not.toMatch(/版本 3|Version 3|此版本已确认/);
    await close();
  }
  await expect.element(page.getByText("属于专项", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "方案 · 方案乙标题" }).click();
  await expect.element(tab("方案2")).toHaveAttribute("aria-selected", "true");
  await expect.element(dialog().getByText("直接前序：方案甲标题")).toBeVisible();
});

test("成员区按 640 CSS px 切换导航，同版 Plan 共享需求差异和刷新", async () => {
  const view = await render(<Harness initialFailure />);
  await entry().click();
  expect(dialog().element().querySelector(".definition-plan-dialog__header code")?.textContent).toBe("main");
  expect(dialog().element().querySelector(".initiative-plan-facts")?.textContent).not.toContain("main");
  const membersNav = dialog().getByRole("tablist", { name: "专项成员方案" });
  const region = dialog().element().querySelector<HTMLDivElement>(".initiative-review__members")!;
  document.documentElement.dataset.theme = "light";
  region.style.width = "639px";
  await expect.element(membersNav).toHaveAttribute("aria-orientation", "horizontal");
  expect(getComputedStyle(membersNav.element()).overflowX).toBe("auto");
  await tab("方案1").click();
  await userEvent.keyboard("{ArrowRight}");
  await expect.element(tab("方案2")).toHaveFocus();
  document.documentElement.dataset.theme = "dark";
  region.style.width = "640px";
  await expect.element(membersNav).toHaveAttribute("aria-orientation", "vertical");
  await userEvent.keyboard("{ArrowUp}");
  await expect.element(tab("方案1")).toHaveFocus();
  await tab("Specs").click();
  expect(dialog().element().textContent).toContain("fixed base unavailable");
  await expect.element(dialog().getByText("The new content.", { exact: true })).toBeVisible();
  await dialog().getByRole("button", { name: "刷新专项材料" }).click();
  const difference = () => dialog().getByText("The old content.", { exact: true });
  await expect.element(difference()).toBeVisible();
  await expect.element(tab("专项1")).toHaveAttribute("aria-selected", "true");
  await expect.element(tab("方案1")).toHaveAttribute("aria-selected", "true");
  await expect.element(tab("Specs")).toHaveAttribute("aria-selected", "true");
  await view.rerender(<Harness initialFailure revise />);
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲", exact: true })).toBeVisible();
  await expect.element(tab("Specs")).toHaveAttribute("aria-selected", "true");
  await close();
  await page.getByRole("button", { name: "方案 · 方案甲标题" }).click();
  await tab("Specs").click();
  await expect.element(difference()).toBeVisible();
});

test("整组主操作始终绑定所见专项，成员切换不改变命令", async () => {
  const confirm = vi.fn(async () => ({}));
  const view = await render(<Harness confirm={confirm} />);
  await entry().click();
  await tab("方案2").click();
  const create = dialog().getByRole("button", { name: "创建专项" });
  expect(create.element().closest(".initiative-review__members")).toBeNull();
  await create.click();
  expect(confirm).toHaveBeenLastCalledWith({ initiativeId: "alpha", versionId: "alpha:latest", fingerprint: "alpha:latest", commandId: "alpha:alpha:latest" });
  await expect.element(creation().getByRole("heading", { name: "创建专项", exact: true })).toBeVisible();
  await closeCreation();
  await view.rerender(<Harness revise confirm={confirm} />);
  await expect.element(tab("方案2")).toHaveAttribute("aria-selected", "true");
  await dialog().getByRole("button", { name: "更新专项" }).click();
  expect(confirm).toHaveBeenLastCalledWith({ initiativeId: "revision", versionId: "revision:latest", fingerprint: "revision:latest", commandId: "revision:revision:latest" });
});

function progressMember(overrides: Partial<InitiativeConfirmationProgress["members"][number]>
  & Pick<InitiativeConfirmationProgress["members"][number], "memberKey" | "title" | "status">): InitiativeConfirmationProgress["members"][number] {
  return { kind: "plan", dependsOn: [], commandId: null, changeId: null, action: null, error: null, ...overrides };
}

function progressFixture(overrides: Partial<InitiativeConfirmationProgress>): InitiativeConfirmationProgress {
  return {
    commandId: "alpha:alpha:latest", initiativePlanId: "alpha", versionId: "alpha:latest",
    title: "最新目标甲", stage: "createMembers", completed: false, failed: false,
    completedNewPlans: 0, totalNewPlans: 2, initiative: null,
    members: [
      progressMember({ memberKey: "a", title: "方案甲标题", status: "running" }),
      progressMember({ memberKey: "b", title: "方案乙标题", status: "pending", dependsOn: ["a"] }),
    ],
    ...overrides,
  };
}

test("创建专项立即显示组进度，关闭后从原入口重开同一次在途操作", async () => {
  const confirm = vi.fn((_input: { initiativeId: string }) => new Promise<unknown>(() => {}));
  const readProgress = vi.fn<InitiativeProgressRead>(async () => progressFixture({ stage: "prepareBaseline" }));
  await render(<Harness confirm={confirm} readProgress={readProgress} />);
  await entry().click();
  await dialog().getByRole("button", { name: "创建专项", exact: true }).click();
  await expect.element(creation().getByRole("heading", { name: "创建专项", exact: true })).toBeVisible();
  await expect.element(creation().getByText("准备基线", { exact: true })).toBeVisible();
  await expect.element(creation().getByText("创建成员", { exact: true })).toBeVisible();
  await expect.element(creation().getByText("建立关联", { exact: true })).toBeVisible();
  expect(confirm).toHaveBeenCalledTimes(1);
  await closeCreation();
  await dialog().getByRole("button", { name: "创建专项", exact: true }).click();
  await expect.element(creation().getByRole("heading", { name: "创建专项", exact: true })).toBeVisible();
  expect(confirm).toHaveBeenCalledTimes(1);
});

test("等待首份进度时显示请求状态，仅含已有 Change 时跳过成员创建", async () => {
  const reading = Promise.withResolvers<InitiativeConfirmationProgress>();
  const readProgress = vi.fn<InitiativeProgressRead>(() => reading.promise);
  await render(<Harness confirm={async () => ({})} readProgress={readProgress} />);
  await entry().click();
  await dialog().getByRole("button", { name: "创建专项", exact: true }).click();
  await expect.element(creation().getByText("已发出创建请求，正在读取进度…", { exact: true })).toBeVisible();
  reading.resolve(progressFixture({ stage: "associate", completedNewPlans: 0, totalNewPlans: 0,
    members: [progressMember({ memberKey: "c", kind: "change", title: "已有成员", status: "existing" })] }));
  await expect.element(creation().getByText("建立关联", { exact: true })).toBeVisible();
  await creation().getByRole("button", { name: "进度详情" }).click();
  await creation().getByRole("button", { name: /创建成员/ }).click();
  await expect.element(creation().getByText("已完成新 Plan 0 / 0", { exact: true })).toBeVisible();
  expect(creationElement()?.textContent).toContain("已跳过");
  expect(creationElement()?.textContent).toContain("待关联");
});

test("专项进度按成员展示步骤、诊断与完成入口", async () => {
  let current = progressFixture({
    failed: true, totalNewPlans: 3,
    members: [
      progressMember({ memberKey: "a", title: "方案甲标题", status: "running",
        action: actionExecutionFixture({ id: "action:a", projectId: "p", kind: "defineChange", status: "active", steps: [
          { key: "createDraft", status: "completed" },
          { key: "prepareWorkspace", status: "active" },
          { key: "writeDocuments", status: "pending" },
          { key: "writeSpecs", parentKey: "writeDocuments", status: "pending" },
          { key: "writeFile:0", parentKey: "writeSpecs", status: "pending" },
        ] }) }),
      progressMember({ memberKey: "d", title: "方案丁标题", status: "running",
        action: actionExecutionFixture({ id: "action:d", projectId: "p", kind: "defineChange", status: "active", steps: [
          { key: "createDraft", status: "completed" },
          { key: "prepareWorkspace", status: "active" },
        ] }) }),
      progressMember({ memberKey: "b", title: "方案乙标题", status: "failed", error: new Error("成员保存失败") }),
      progressMember({ memberKey: "c", kind: "change", title: "已有成员", status: "existing" }),
    ],
  });
  const readProgress = vi.fn<InitiativeProgressRead>(async () => current);
  await render(<Harness confirm={async () => ({})} readProgress={readProgress} />);
  await entry().click();
  await dialog().getByRole("button", { name: "创建专项", exact: true }).click();
  await expect.element(creation().getByText("创建成员", { exact: true })).toBeVisible();
  expect(creationElement()?.querySelector('.progress-steps > .status-list-layout > .status-list > .status-list__item[data-status="failed"]')).not.toBeNull();
  await creation().getByRole("button", { name: "进度详情" }).click();
  await expect.element(creation().getByText("已完成新 Plan 0 / 3", { exact: true })).toBeVisible();
  expect(creationElement()?.textContent).toContain("待关联");
  expect(creationElement()?.textContent).not.toContain("步骤关系异常");
  await vi.waitFor(() => expect(creationElement()?.textContent).toContain("创建 Draft"));
  await vi.waitFor(() => expect(creationElement()?.textContent).toContain("准备方案工作区"));
  await vi.waitFor(() => expect(creationElement()?.textContent).toContain("写入方案"));
  await vi.waitFor(() => expect(creationElement()?.textContent).toContain("写入 delta specs"));
  await creation().getByRole("button", { name: /方案乙标题/ }).click();
  await vi.waitFor(() => expect(creationElement()?.textContent).toContain("成员保存失败"));
  current = progressFixture({ stage: "completed", completed: true, completedNewPlans: 2,
    initiative: formed, members: [
      progressMember({ memberKey: "a", title: "方案甲标题", status: "completed" }),
      progressMember({ memberKey: "b", title: "方案乙标题", status: "completed" }),
    ] });
  await expect.element(creation().getByRole("button", { name: "打开专项画布" })).toBeVisible();
  await vi.waitFor(() => expect(creationElement()?.querySelector(".progress-dialog__status")?.textContent).toBe("已完成"));
});


test("空专项保留单书签，已成立专项的执行入口打开对应画布", async () => {
  const view = await render(<Harness empty />);
  await entry().click();
  await expect.element(tab("专项1")).toBeVisible();
  await expect.element(dialog().getByText("尚无成员方案")).toBeVisible();
  await close();
  await view.rerender(<Harness accepted />);
  await entry().click();
  await dialog().getByRole("button", { name: "打开专项画布" }).click();
  await expect.element(dialog().getByRole("heading", { name: "成立的专项" })).toBeVisible();
});


test("失效的历史锚点保留原消息且不跳到其他专项，固定入口选择仍有效的项", async () => {
  const view = await render(<Harness />);
  await entry().click();
  await view.rerender(<Harness removed />);
  await expect.element(dialog().getByRole("heading", { name: "目标乙" })).toBeVisible();
  await view.rerender(<Harness />);
  await expect.element(dialog().getByRole("heading", { name: "目标乙" })).toBeVisible();
  await close();
  await expect.element(entry()).toHaveFocus();
  await entry().click();
  await expect.element(tab("专项2")).toHaveAttribute("aria-selected", "true");
  await close();
  await view.rerender(<Harness removed />);
  await page.getByRole("button", { name: "专项 · 送审目标" }).click();
  await expect.element(dialog().getByText("此专项已不可用。")).toBeVisible();
  expect(dialog().element().textContent).not.toContain("目标乙说明");
  await close();
  const removedMember = page.elementLocator(document.querySelector('[data-proposal-reference="vb"]')!);
  await expect.element(removedMember.getByText("已登记", { exact: true })).toBeVisible();
  await removedMember.getByRole("button", { name: "方案 · 方案乙标题" }).click();
  await expect.element(dialog().getByRole("heading", { name: "方案乙标题", exact: true })).toBeVisible();
  await close();
  await view.rerender(<Harness removed onlyAlpha />);
  expect(document.querySelector('.definition-plan-entry button[aria-label^="专项"]')).toBeNull();
});

test("已成立专项的画布和待审修订同时可打开，保留候选独立材料", async () => {
  await render(<Harness accepted revise />);
  await entry().click();
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲" })).toBeVisible();
  await expect.element(dialog().getByRole("button", { name: "更新专项" })).toBeVisible();
  await expect.element(dialog().getByText("固定基线", { exact: true })).toBeVisible();
  await expect.element(dialog().getByText("bbbbbbbb", { exact: true })).toBeVisible();
  await dialog().getByRole("button", { name: "复制提交号 bbbbbbbb", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe("b".repeat(40));
  await expect.element(dialog().getByText("尚未检查", { exact: true })).toBeVisible();
  await dialog().getByRole("button", { name: "打开专项画布" }).click();
  await expect.element(dialog().getByRole("heading", { name: "成立的专项" })).toBeVisible();
});


test("已入组的成员定位已批准版本，固定入口与历史 pill 定位待审修订", async () => {
  const view = await render(<Harness accepted revise revisionMembers={[]} />);
  const openMember = () => page.getByRole("button", { name: "方案 · 方案乙标题" }).click();
  await openMember();
  await expect.element(dialog().getByRole("heading", { name: "成立的专项" })).toBeVisible();
  await expect.element(tab("方案2")).toHaveAttribute("aria-selected", "true");
  await expect.element(dialog().getByText("直接前序：方案甲标题")).toBeVisible();
  await expect.element(dialog().getByRole("button", { name: "更新专项" })).not.toBeInTheDocument();
  await close();
  await view.rerender(<Harness accepted revise revisionMembers={members.slice(0, 1)} />);
  await openMember();
  await expect.element(dialog().getByText("直接前序：方案甲标题")).toBeVisible();
  await close();
  await entry().click();
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲" })).toBeVisible();
  await close();
  await page.getByRole("button", { name: "专项 · 送审目标" }).click();
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲" })).toBeVisible();
  await close();
  await view.rerender(<Harness accepted removed />);
  await openMember();
  await expect.element(dialog().getByRole("heading", { name: "方案乙标题", exact: true })).toBeVisible();
});


test("锚点与固定入口的成员选择在移出和重新加入时保持实际回退项", async () => {
  const confirm = vi.fn(async () => ({}));
  const view = await render(<Harness confirm={confirm} />);
  const removeThenRestore = async () => {
    await view.rerender(<Harness confirm={confirm} candidateMembers={members.slice(1)} />);
    await expect.element(dialog().getByRole("heading", { name: "方案乙标题", exact: true })).toBeVisible();
    await expect.element(tab("方案1")).toHaveAttribute("aria-selected", "true");
    await expect.element(dialog().getByText("当前专项正文不包含此方案。")).not.toBeInTheDocument();
    await dialog().getByRole("button", { name: "创建专项", exact: true }).click();
    expect(confirm).toHaveBeenLastCalledWith(expect.objectContaining({ initiativeId: "alpha", versionId: "alpha:removed" }));
    await expect.element(creation().getByRole("heading", { name: "创建专项", exact: true })).toBeVisible();
    await closeCreation();
    await view.rerender(<Harness confirm={confirm} candidateMembers={members} />);
    await expect.element(tab("方案2")).toHaveAttribute("aria-selected", "true");
    await expect.element(dialog().getByRole("heading", { name: "方案乙标题", exact: true })).toBeVisible();
    await expect.element(dialog().getByRole("button", { name: "创建专项", exact: true })).toBeVisible();
    await close();
    await view.rerender(<Harness confirm={confirm} />);
  };

  await page.getByRole("button", { name: "方案 · 方案乙标题" }).click();
  await expect.element(tab("方案2")).toHaveAttribute("aria-selected", "true");
  await tab("方案1").click();
  await removeThenRestore();

  await entry().click();
  await tab("方案1").click();
  await removeThenRestore();
});

test("待审成员从旧单项入口导航，迟到重定向保留新选的专项", async () => {
  const submit = vi.fn(async (_args: Record<string, unknown>): Promise<DefinitionConfirmationResponse> => ({
    kind: "initiative", planId: "a", initiative: grouped,
  }));
  mockIPC((command, payload) => {
    if (command === "confirm_definition_review") return submit(ipcArguments(payload));
    if (command === "get_session_navigation_projection") return { session: reviewSession, sessionViews: ["definition-plan"], eventCount: 0, unreadCount: 0, activeTurn: false };
    return scopeIPC(command);
  }, { shouldMockEvents: true });
  const view = await render(<Harness individual={{ qualified: true }} />);
  const openPlan = () => page.elementLocator(document.querySelector<HTMLButtonElement>('.definition-plan-entry button[aria-label^="方案"]')!).click();
  await openPlan();
  await dialog().getByRole("button", { name: "打开专项", exact: true }).click();
  await expect.element(tab("方案1")).toHaveAttribute("aria-selected", "true");
  await expect.element(dialog().getByRole("heading", { name: "最新目标甲", exact: true })).toBeVisible();
  expect(submit).not.toHaveBeenCalled();
  await close();

  await view.rerender(<Harness individual={{ qualified: false }} />);
  await openPlan();
  await dialog().getByRole("button", { name: "确认并创建", exact: true }).click();
  await expect.element(tab("方案1")).toHaveAttribute("aria-selected", "true");
  await expect.element(dialog().getByRole("heading", { name: "最新目标甲", exact: true })).toBeVisible();
  expect(submit).toHaveBeenCalledTimes(1);
  expect(submit).toHaveBeenCalledWith(expect.objectContaining({ planId: "a", proposalEventId: "va", fingerprint: "a:fp" }));
  expect(projectScopes.scope("p").store.getState().sessions.definitionSaves.va).toBeUndefined();
  expect(document.querySelectorAll("dialog[open]")).toHaveLength(1);
  await close();

  let reply: (response: DefinitionConfirmationResponse) => void;
  submit.mockImplementationOnce(() => new Promise(resolve => { reply = resolve; }));
  await openPlan();
  await dialog().getByRole("button", { name: "确认并创建", exact: true }).click();
  await expect.poll(() => reply).toBeTypeOf("function");
  const progress = page.elementLocator(document.querySelector(".progress-dialog__header")!.closest("dialog")!);
  await progress.getByRole("button", { name: "关闭", exact: true }).click();
  await close();
  await entry().click();
  await tab("专项2").click();
  await expect.element(dialog().getByRole("heading", { name: "目标乙", exact: true })).toBeVisible();

  const saves = projectScopes.scope("p").store;
  reply!({ kind: "initiative", planId: "a", initiative: grouped });
  await expect.poll(() => saves.getState().sessions.definitionOperations["s:va"]?.busy).toBe(false);
  expect(saves.getState().sessions.definitionSaves.va).toBeUndefined();
  await expect.element(tab("专项2")).toHaveAttribute("aria-selected", "true");
  await expect.element(dialog().getByRole("heading", { name: "目标乙", exact: true })).toBeVisible();
});


test("来源会话的固定入口与旧送审在修订待审时共同更新，成功后恢复完成状态", async () => {
  const view = await render(<Harness accepted onlyAlpha />);
  expect(entry().element().querySelector(".definition-plan-entry__done")).not.toBeNull();
  await view.rerender(<Harness accepted revise onlyAlpha />);
  expect(entry().element().querySelector(".definition-plan-entry__done")).toBeNull();
  await entry().click();
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲", exact: true })).toBeVisible();
  await close();
  await page.getByRole("button", { name: "专项 · 送审目标" }).click();
  await expect.element(dialog().getByRole("heading", { name: "更新目标甲", exact: true })).toBeVisible();
  await expect.element(dialog().getByRole("button", { name: "更新专项", exact: true })).toBeVisible();
  await close();
  await view.rerender(<Harness accepted onlyAlpha />);
  expect(entry().element().querySelector(".definition-plan-entry__done")).not.toBeNull();
});

test("方案甲的迟到专项响应保留方案乙正在进行的确认进度", async () => {
  const replies = { a: Promise.withResolvers<DefinitionConfirmationResponse>(), b: Promise.withResolvers<DefinitionConfirmationResponse>() };
  const submit = vi.fn((args: Record<string, unknown>) => (args.planId === "a" ? replies.a : replies.b).promise);
  mockIPC((command, payload) => {
    if (command === "confirm_definition_review") return submit(ipcArguments(payload));
    if (command === "get_session_navigation_projection") return { session: reviewSession, sessionViews: ["definition-plan"], eventCount: 0, unreadCount: 0, activeTurn: false };
    return scopeIPC(command);
  }, { shouldMockEvents: true });
  await render(<Harness individual={{ qualified: false }} />);
  await page.elementLocator(document.querySelector<HTMLButtonElement>('.definition-plan-entry button[aria-label^="方案"]')!).click();
  const planDialog = page.getByRole("dialog", { name: "方案乙标题" });
  const progress = () => document.querySelector(".progress-dialog__header")?.closest("dialog");
  await dialog().getByRole("button", { name: "确认并创建", exact: true }).click();
  await expect.poll(() => submit.mock.calls.length).toBe(1);
  await page.elementLocator(progress()!).getByRole("button", { name: "关闭", exact: true }).click();
  await tab("方案2").click();
  await planDialog.getByRole("button", { name: "确认并创建", exact: true }).click();
  await expect.poll(() => submit.mock.calls.length).toBe(2);
  const scope = projectScopes.scope("p");
  const secondCommand = scope.store.getState().sessions.definitionSaves.vb?.commandId;
  expect(submit.mock.calls[1]?.[0]).toMatchObject({ planId: "b", proposalEventId: "vb", fingerprint: "b:fp", commandId: secondCommand });
  const secondProgress = progress();
  expect(secondProgress?.open).toBe(true);

  replies.a.resolve({ kind: "initiative", planId: "a", initiative: grouped });
  await expect.poll(() => scope.store.getState().sessions.definitionOperations["s:va"]?.busy).toBe(false);
  expect(scope.store.getState().sessions.definitionSaves.va).toBeUndefined();
  expect(scope.store.getState().sessions.definitionSaves.vb?.commandId).toBe(secondCommand);
  expect(scope.store.getState().sessions.definitionOperations["s:vb"]?.busy).toBe(true);
  expect(progress()).toBe(secondProgress);
  expect(secondProgress?.open).toBe(true);

  replies.b.resolve({ kind: "stateChanged", planId: "b", proposalEventId: "vb", reason: "superseded" });
  await expect.element(planDialog.getByText("方案状态已更新，本次未保存", { exact: true })).toBeVisible();
  expect(progress()).toBeUndefined();
  expect(submit).toHaveBeenCalledTimes(2);
});

test("成员区使用紧凑导航复用方案正文层级，标题与前序位于成员导航之后、文档导航之前", async () => {
  const view = await render(<Harness />);
  await entry().click();
  await tab("方案2").click();
  const members = dialog().element().querySelector<HTMLElement>(".initiative-review__members")!;
  expect(getComputedStyle(members).marginInlineStart).toBe("0px");
  expect(getComputedStyle(members).marginInlineEnd).toBe("0px");
  expect(getComputedStyle(members).borderBlockStartWidth).toBe("0px");
  expect(getComputedStyle(members).borderTopWidth).toBe("0px");
  const memberNav = dialog().getByRole("tablist", { name: "专项成员方案" }).element();
  const panel = members.querySelector<HTMLElement>(".initiative-review__member-panel")!;
  const heading = panel.querySelector<HTMLElement>(".initiative-review__member-heading")!;
  const docNav = panel.querySelector<HTMLElement>(".definition-review__document .document-tabs")!;
  const docBody = panel.querySelector<HTMLElement>(".definition-review__document .definition-review__section-body")!;
  expect(heading.textContent).toContain("方案乙标题");
  expect(heading.textContent).toContain("直接前序：方案甲标题");
  expect(memberNav.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(heading.compareDocumentPosition(docNav) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  members.style.width = "520px";
  await expect.element(dialog().getByRole("tablist", { name: "专项成员方案" })).toHaveAttribute("aria-orientation", "horizontal");
  expect(getComputedStyle(memberNav).overflowX).toBe("auto");
  expect(getComputedStyle(panel).paddingInlineStart).toBe("0px");
  const horizontalNav = memberNav.getBoundingClientRect();
  const horizontalHeading = heading.getBoundingClientRect();
  expect(horizontalNav.bottom).toBeLessThanOrEqual(horizontalHeading.top + 1);
  expect(Math.abs(horizontalHeading.left - horizontalNav.left)).toBeLessThanOrEqual(1);

  members.style.width = "720px";
  await expect.element(dialog().getByRole("tablist", { name: "专项成员方案" })).toHaveAttribute("aria-orientation", "vertical");
  expect(getComputedStyle(panel).paddingInlineStart).toBe("0px");
  expect(getComputedStyle(panel).paddingTop).toBe("0px");
  expect(getComputedStyle(members).columnGap).toBe("16px");
  const verticalNav = memberNav.getBoundingClientRect();
  const verticalPanel = panel.getBoundingClientRect();
  expect(verticalNav.right).toBeLessThanOrEqual(verticalPanel.left + 1);
  expect(Math.abs(heading.getBoundingClientRect().left - docNav.getBoundingClientRect().left)).toBeLessThanOrEqual(1);
  expect(docBody).not.toBeNull();
  expect(Math.abs(docBody.getBoundingClientRect().left - docNav.getBoundingClientRect().left)).toBeLessThanOrEqual(1);
  await close();
  view.rerender(<></>);
});


test("专项书签按创建顺序展示，标题与描述各出现一次且不展示版本序号或历史列表", async () => {
  const view = await render(<Harness />);
  await entry().click();
  const root = dialog().element();
  expect([...root.querySelectorAll('[role="tab"]')].map(node => node.textContent))
    .toEqual(expect.arrayContaining(["专项1", "专项2", "方案1", "方案2"]));
  const exactLeaves = (text: string) => [...root.querySelectorAll("*")]
    .filter(node => node.children.length === 0 && node.textContent?.trim() === text);
  expect(exactLeaves("最新目标甲")).toHaveLength(1);
  expect(exactLeaves("最新目标甲说明")).toHaveLength(1);
  expect(root.textContent).not.toMatch(/(?:版本|Version)\s*\d+/i);
  expect(root.textContent).not.toContain("此版本已确认");
  expect(root.textContent).not.toContain("历史版本");
  expect(root.querySelector("h2")?.textContent).toBe("最新目标甲");
  const create = dialog().getByRole("button", { name: "创建专项", exact: true }).element();
  expect(create.closest(".initiative-review__members")).toBeNull();
  await close();
  view.rerender(<></>);
});
