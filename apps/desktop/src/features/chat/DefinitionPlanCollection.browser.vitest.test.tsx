import { act } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { abandonDefinitionPlan } from "../../lib/agentHistory";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { ChatWorkspace } from "./ChatWorkspace";
import { DefinitionPlanWorkspace } from "./DefinitionPlanWorkspace";
import { DefinitionPlanAnchor } from "./DefinitionPlanAnchor";
import { definitionPlanIdentity, type DefinitionPlan } from "./definitionPlanHistory";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { DefinitionPlanRecord } from "../../types/session";
import { planRecord } from "./definitionPlanTestFixtures";
import "../../styles/app.scss";

let container: HTMLDivElement | undefined;
let workspace = createWorkspaceStore();
beforeEach(() => { workspace = createWorkspaceStore(); });
afterEach(async () => { await cleanupReact(); container?.remove(); container = undefined; clearMocks(); });

function version(proposalEventId: string, title: string, designDetails = ""): DefinitionPlan {
  const review: DefinitionPlan["review"] = { version: 1, locale: "zh-CN", title, description: title + "正文", destinationRef: "feature/next",
    documents: { proposal: title + "提案", design: title + "设计" + designDetails, tasks: title + "任务", specs: [] } };
  return { id: definitionPlanIdentity(proposalEventId, review), proposalEventId, current: true, readOnly: false, review,
    projection: { state: "validated", reason: null, diagnostics: [] } };
}
async function draw(plans: DefinitionPlan[], records: DefinitionPlanRecord[], onAbandon?: (planId: string) => Promise<unknown>, refreshMaterials?: () => Promise<unknown>) {
  container ??= document.body.appendChild(document.createElement("div"));

  container.style.cssText = "position: fixed; inset: 0;";
  await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ChatWorkspace projectPlanEntry={{ available: records.some(record => !record.abandoned), retry: () => {} }} sessionViews={["definition-plan"]} scope="global" changeContext={null} title="多方案" chatLabel="会话"
    backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={records.map(record => {
        const version = plans.find(plan => plan.proposalEventId === record.latestProposalEventId);
        return version ? { ...record, review: version.review } : record;
      })} onAbandon={onAbandon} refreshMaterials={refreshMaterials} identity="collection" locale="zh-CN"
      renderActions={(_id, _review, _placement, decision) => <>{decision}</>}
      materialRead={{ loaded: true, loading: false, error: null }}>
      {plans.map(plan => <DefinitionPlanAnchor key={plan.id} plan={plan} locale="zh-CN" />)}
    </DefinitionPlanWorkspace>
  </ChatWorkspace></WorkspaceStoreContext.Provider>, { container: container! });
}
const dialog = () => document.querySelector<HTMLDialogElement>("dialog")!;
const button = (text: string) => [...dialog().querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === text)!;

test("独立方案页签直达最新正文，B 更新不抢 A，A 更新保留阅读页签且关闭恢复焦点", async () => {
  const a = version("A:1", "方案 A", "\n\n设计细节".repeat(100)), oldA = version("A:0", "A 旧稿"), b = version("B:1", "方案 B");
  let records = [planRecord("plan:A", a.proposalEventId), planRecord("plan:B", "B:unreadable", { creationSequence: 2 })];
  await draw([oldA, a], records);
  const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  await userEvent.click(entry);
  expect(button("方案1").getAttribute("aria-selected")).toBe("true");
  expect(button("方案2").disabled).toBe(true);
  expect(dialog().textContent).not.toContain("A 旧稿");
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(1);
  expect(dialog().querySelector("header small")?.textContent).toBe("plan:A");
  expect(dialog().querySelector("header code")?.textContent).toBe("feature/next");
  expect(dialog().querySelector(".definition-plan-dialog__scroll")?.textContent).not.toContain("feature/next");
  const designTab = [...dialog().querySelectorAll<HTMLElement>('[role="tab"]')].find(tab => tab.textContent === "Design")!;
  await userEvent.click(designTab);
  expect(dialog().textContent).toContain("方案 A设计");
  records = [records[0]!, planRecord("plan:B", b.proposalEventId, { creationSequence: 2 })];
  await draw([oldA, a, b], records);
  expect(dialog().querySelector("h2")?.textContent).toBe("方案 A");
  expect(dialog().textContent).toContain("方案 A设计");
  const scroll = dialog().querySelector<HTMLElement>(".definition-plan-dialog__scroll")!;
  scroll.scrollTop = 150;
  expect(scroll.scrollTop).toBe(150);
  const readingPosition = () => scroll.querySelector('.definition-review [role="tabpanel"]')!.getBoundingClientRect().top;
  const beforeUpdate = readingPosition();
  const nextA = version("A:2", "方案 A 新稿", "\n\n新增细节".repeat(100));
  records = [planRecord("plan:A", nextA.proposalEventId), records[1]!];
  await draw([oldA, a, nextA, b], records);
  expect(dialog().querySelector("h2")?.textContent).toBe("方案 A 新稿");
  expect(dialog().textContent).toContain("方案 A 新稿设计");
  expect(dialog().textContent).toContain("方案已更新");
  expect(Math.abs(readingPosition() - beforeUpdate)).toBeLessThanOrEqual(1);
  await vi.waitFor(() => expect(dialog().textContent).not.toContain("方案已更新"), { timeout: 5000 });
  expect(Math.abs(readingPosition() - beforeUpdate)).toBeLessThanOrEqual(1);
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(2);
  await userEvent.click(button("方案1"));
  await userEvent.keyboard("{ArrowRight}");
  expect(document.activeElement).toBe(button("方案2"));
  expect(dialog().querySelector("header small")?.textContent).toBe("plan:B");
  expect(dialog().textContent).toContain("方案 B正文");
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  expect(document.activeElement).toBe(entry);
  const anchorB = container!.querySelector<HTMLButtonElement>('[data-proposal-reference="B:1"] button')!;
  for (const trigger of [entry, anchorB]) {
    await userEvent.click(trigger);
    expect(document.activeElement).toBe(button("方案2"));
    expect(dialog().querySelector("h2")?.textContent).toBe("方案 B");
    await userEvent.keyboard("{ArrowLeft}");
    expect(document.activeElement).toBe(button("方案1"));
    expect(dialog().querySelector("h2")?.textContent).toBe("方案 A 新稿");
    expect(dialog().querySelector("header small")?.textContent).toBe("plan:A");
    await userEvent.keyboard("{Escape}");
    expect(document.activeElement).toBe(trigger);
  }
});

test("A 的最新不可读不回退旧稿，B 可读；全部放弃关闭可用阅读", async () => {
  const oldA = version("A:old", "旧 A"), b = version("B:1", "可读 B");
  const records = [planRecord("plan:A", "A:unreadable"), planRecord("plan:B", b.proposalEventId, { creationSequence: 2, terminal: true })];
  await draw([oldA, b], records);
  const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  expect(entry.disabled).toBe(false);
  await userEvent.click(entry);
  expect(dialog().textContent).not.toContain("旧 A");
  expect(button("方案1").disabled).toBe(true);
  expect(button("方案2").getAttribute("aria-selected")).toBe("true");
  expect(dialog().textContent).not.toContain("需要修改时请新建方案");
  expect([...dialog().querySelectorAll("button")].some(node => node.textContent === "确认并创建" || node.textContent === "放弃方案")).toBe(false);
  await draw([oldA, b], records.map(record => ({ ...record, abandoned: true })));
  expect(entry.isConnected).toBe(false);
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
  expect(dialog()).toBeNull();
});


test("放弃通过精确 plan IPC，失败保留记录并沿同一身份重试，终态不提供放弃", async () => {
  const a = version("A:1", "放弃 A");
  const attempts: unknown[] = [];
  let fail = true;
  mockIPC((command, args) => {
    expect(command).toBe("abandon_definition_plan");
    attempts.push(args);
    if (fail) throw new Error("取消未结算");
    return { kind: "cancelling", planId: "plan:A" };
  });
  const refresh = vi.fn(async () => {});
  await draw([a], [planRecord("plan:A", a.proposalEventId)], planId => abandonDefinitionPlan("project:A", planId), refresh);
  await userEvent.click(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!);
  refresh.mockClear();
  await userEvent.click(button("放弃方案"));
  await vi.waitFor(() => expect(attempts).toHaveLength(1));
  expect(dialog().textContent).toContain("放弃 A正文");
  expect(refresh).not.toHaveBeenCalled();
  fail = false;
  await vi.waitFor(() => expect(button("放弃方案").disabled).toBe(false));
  await userEvent.click(button("放弃方案"));
  await vi.waitFor(() => expect(refresh).toHaveBeenCalledExactlyOnceWith());
  await draw([a], [planRecord("plan:A", a.proposalEventId, { terminal: true })], planId => abandonDefinitionPlan("project:A", planId));
  expect([...dialog().querySelectorAll("button")].some(button => button.textContent === "放弃方案")).toBe(false);
});

test("A/B 放弃在途、失败与重试分别保留自己的按钮状态和诊断", async () => {
  const a = version("A:1", "方案 A"), b = version("B:1", "方案 B");
  function deferred() {
    let resolve!: (value: unknown) => void, reject!: (reason: unknown) => void;
    const promise = new Promise<unknown>((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
  }
  const pendingB = deferred(), retryB = deferred();
  const abandon = vi.fn<(planId: string) => Promise<unknown>>()
    .mockImplementationOnce(() => pendingB.promise)
    .mockImplementationOnce(() => retryB.promise);
  const refresh = vi.fn(async () => {});
  const records = [planRecord("plan:A", a.proposalEventId), planRecord("plan:B", b.proposalEventId, { creationSequence: 2 })];
  await draw([a, b], records, abandon, refresh);
  await userEvent.click(container!.querySelector<HTMLButtonElement>('[data-proposal-reference="B:1"] button')!);
  expect(button("方案2").getAttribute("aria-selected")).toBe("true");
  await userEvent.click(button("放弃方案"));
  expect(button("放弃方案").disabled).toBe(true);
  await userEvent.click(button("方案1"));
  pendingB.reject(new Error("B 取消未结算"));
  expect(button("放弃方案").disabled).toBe(false);
  expect(dialog().textContent).not.toContain("B 取消未结算");
  await userEvent.click(button("方案2"));
  await vi.waitFor(() => expect(dialog().textContent).toContain("B 取消未结算"));
  await userEvent.click(button("放弃方案"));
  await userEvent.click(button("方案1"));
  refresh.mockClear();
  retryB.resolve({ kind: "cancelling", planId: "plan:B" });
  await vi.waitFor(() => expect(refresh).toHaveBeenCalledOnce());
  expect(button("方案2")).toBeDefined();
  await draw([a, b], [records[0]!, { ...records[1]!, abandoned: true }], abandon, refresh);
  expect(button("方案2")).toBeUndefined();
  expect(dialog().querySelector("header small")?.textContent).toBe("plan:A");
  expect(abandon.mock.calls).toEqual([["plan:B"], ["plan:B"]]);
});

test("同一来源会话同时持有 Change 修订与独立方案时从同一入口分别打开", async () => {
  const projectId = "mixed-reader";
  const revision = (requestId: string, number: number, description: string | null): AgentInteractionRequest => ({
    requestId, projectId, sessionId: "source", turnId: `turn-${requestId}`, revision: 1, processed: false, presentation: "blocker",
    payload: { kind: "definitionRevision", arguments: { proposalRevision: number, proposalFingerprint: `p${number}`, submissionFingerprint: `s${number}` } },
    ...(description ? { definitionProposal: { changeId: "change-a", preparedTitle: "A 修订", description,
      actionable: true, unavailableReason: null } } : {}),
  });
  let interactions = [revision("revision-a", 3, "A 修订正文")];
  let sequence = 0;
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({
      sessionId: (args as { sessionId?: string }).sessionId ?? null, interactions, sequence: sequence++,
    });
    if (command === "get_agent_interaction" || command === "get_change_interactions") return interactions;
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const b = version("B:1", "独立方案 B");
  const record = planRecord("plan:B", b.proposalEventId, { creationSequence: 1, versionSequence: 1, review: b.review });
  container ??= document.body.appendChild(document.createElement("div"));
  await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }} sessionViews={["definition-plan"]} scope="global" changeContext={null} title="混合" chatLabel="会话"
    backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={[record]} identity="mixed" locale="zh-CN" revisionSource={{ projectId, sessionId: "source" }}
      materialRead={{ loaded: true, loading: false, error: null }} renderActions={(id, _review, placement) => <span data-plan-action={id}>{placement}</span>}>
      <span>正文</span>
    </DefinitionPlanWorkspace>
  </ChatWorkspace></WorkspaceStoreContext.Provider>, { container: container! });
  const entry = () => container!.querySelector<HTMLButtonElement>(".definition-plan-entry button");
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await userEvent.click(entry()!);
  await vi.waitFor(() => expect(dialog().textContent).toContain("A 修订正文"));
  const tab = (label: string) => [...dialog().querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(node => node.textContent === label)!;
  const hasButton = (label: string) => [...dialog().querySelectorAll("button")].some(node => node.textContent === label);
  expect(tab("修订").getAttribute("aria-selected")).toBe("true");
  expect(dialog().querySelector("[data-plan-action]")).toBeNull();
  expect(hasButton("确认采纳")).toBe(true);
  await userEvent.click(tab("方案1"));
  expect(dialog().textContent).toContain("独立方案 B正文");
  expect(dialog().querySelector("[data-plan-action]")?.getAttribute("data-plan-action")).toBe(b.proposalEventId);
  expect(hasButton("确认采纳")).toBe(false);
  await userEvent.click(tab("修订"));
  expect(dialog().textContent).toContain("A 修订正文");
  expect(dialog().querySelector("[data-plan-action]")).toBeNull();
  expect(hasButton("确认采纳")).toBe(true);

  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  interactions = [revision("revision-b", 4, null)];
  await act(async () => { window.dispatchEvent(new Event("focus")); });
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await userEvent.click(entry()!);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("修订提案的精确正文不可读取"));
  expect([...dialog().querySelectorAll("button")].some(node => node.textContent === "重试")).toBe(true);
  expect(dialog().textContent).not.toContain("A 修订正文");
  await userEvent.click(tab("方案1"));
  expect(dialog().textContent).toContain("独立方案 B正文");
});

test("放弃当前项后直达剩余首个可读项；只余不可读项时退出正文", async () => {
  const a = version("A:1", "方案 A"), b = version("B:1", "方案 B");
  const first = planRecord("plan:X", "missing");
  const second = planRecord("plan:A", a.proposalEventId, { creationSequence: 2 });
  const third = planRecord("plan:B", b.proposalEventId, { creationSequence: 3 });
  await draw([a, b], [first, second, third]);
  const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  await userEvent.click(entry);
  await userEvent.click(button("方案3"));
  await draw([a], [first, second, { ...third, abandoned: true }]);
  expect(button("方案2").getAttribute("aria-selected")).toBe("true");
  expect(dialog().textContent).toContain("方案 A正文");
  await draw([], [first, { ...second, abandoned: true }, { ...third, abandoned: true }]);
  expect(button("方案1").disabled).toBe(true);
  expect(entry.disabled).toBe(false);
  expect(dialog().textContent).toContain("最新方案正文不可读");
  expect(dialog().textContent).not.toContain("方案 A正文");
});
