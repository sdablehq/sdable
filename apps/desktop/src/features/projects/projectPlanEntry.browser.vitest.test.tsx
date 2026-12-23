import { act } from "react";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { createProjectStore } from "../../state/project/projectStore";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { AssistantThread } from "../chat/AssistantThread";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import type { InitiativeConfirm } from "../chat/InitiativePlanView";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { useAgentHistory } from "./useAgentHistory";
import { useProjectPlanEntry } from "./useProjectPlanEntry";
import type { InitiativePlanAnchorSummary, InitiativePlanVersionMaterial, ProjectPlanEntrySnapshot, SessionEvent } from "../../types/session";

afterEach(async () => { await cleanup(); clearMocks(); });

async function sessionReader(holdSnapshot = false, events: SessionEvent[] = []) {
  const scope = createProjectStore("project");
  let sequence = 0;
  let epoch = "e";
  const revisions = new Map<string, number>();
  const snapshots: Array<() => void> = [];
  const calls: string[] = [];
  const reads: Array<(result: Pick<ProjectPlanEntrySnapshot, "available" | "sessionRevision">
    & Partial<Omit<ProjectPlanEntrySnapshot, "epoch">>) => void> = [];
  const readFailures: Array<(reason: Error) => void> = [];
  const bodies: Array<{ resolve: (value: unknown) => void; reject: (error: Error) => void }> = [];
  const confirmInitiative = vi.fn(async (_input: Parameters<InitiativeConfirm>[0]) => ({}));
  mockIPC((command, args) => {
    calls.push(command);
    switch (command) {
      case "get_session_navigation_projection": return new Promise(() => {});
      case "read_project_plan_entry": return new Promise((resolve, reject) => {
        const startedEpoch = epoch;
        reads.push(result => resolve({ epoch: startedEpoch, ...result }));
        readFailures.push(reject);
      });
      case "read_definition_materials": return new Promise((resolve, reject) => bodies.push({ resolve, reject }));
      case "get_projection_invalidation_revision": return 0;
      case "get_agent_interaction":
      case "get_agent_permission_attention": return [];
      case "list_session_messages": return { messages: [], paused: false, error: null };
      case "list_agent_events": return { messages: [], historySnapshotGeneration: 1, history: { kind: "loaded" },
        governanceEvents: [], governanceReadThroughSequence: null, hasMore: false, beforeCursor: null };
      case "read_session_realtime_snapshot": {
        const sessionId = args && "sessionId" in args ? String(args.sessionId) : "";
        const snapshot = { sessionId, epoch, sequence, queues: [], interactions: [], permissionAttention: [],
          connectionStates: {}, definition: { sessionRevision: revisions.get(sessionId) ?? 0, changeRevision: 0 } };
        return holdSnapshot ? new Promise(resolve => snapshots.push(() => resolve(snapshot))) : snapshot;
      }
      default: throw new Error("Unexpected IPC " + command);
    }
  }, { shouldMockEvents: true });
  function Surface({ id }: { id: string }) {
    const session = agentSessionFixture({ id, projectId: "project", adapter: "codex", status: "connected" });
    const entry = useProjectPlanEntry(scope, session, true);
    const history = useAgentHistory({ projectScope: scope, session, enabled: true, refreshKey: "", visibleSessionId: () => id, onGovernanceRead: async () => {} });
    return <ChatWorkspace projectPlanEntry={entry} sessionViews={["definition-plan"]} scope="global" changeContext={null}
      title={id} chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="">
      <DefinitionPlanWorkspace identity={id} locale="zh-CN" records={history.definitionPlans} renderActions={(_id, _review, mode) => <span>{mode}</span>}
        initiativeMaterials={history.initiativeMaterials} materialRead={history.materialRead}
        retainMaterials={history.retainMaterials} retryMaterials={history.retryMaterials} refreshMaterials={history.refreshMaterials}
        onConfirmInitiative={confirmInitiative}>
        {events.length > 0 && <AssistantThread {...assistantThreadFixtureProps({ projectId: "project", sessionId: id, events })} />}
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  const notify = (id: string, cause: string, revision: number, materialRef = "plan", planVersionSequence?: number) => {
    revisions.set(id, revision);
    return emit("sdable-session-realtime", { projectId: "project", sessionId: id,
    kind: "definition", epoch, sequence: ++sequence,
    payload: { cause, sessionRevision: revision, changeRevision: 0, materialRef, planVersionSequence } });
  };
  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button");
  const dialog = () => document.querySelector("dialog");
  const restart = (next: string) => { epoch = next; sequence = 0; revisions.clear(); };
  const releaseSnapshots = () => { holdSnapshot = false; snapshots.splice(0).forEach(release => release()); };
  const missedAbandon = () => {
    revisions.set("A", 3);
    sequence += 2;
    return emit("sdable-session-realtime", { epoch, sequence, projectId: "project", sessionId: "B",
      kind: "queue", payload: { messages: [], paused: false } });
  };
  const view = await render(<Surface id="A" />);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  return { notify, entry, dialog, reads, bodies, calls, readFailures, restart, releaseSnapshots, missedAbandon, confirmInitiative,
    select: (id: string) => view.rerender(<Surface id={id} />) };
}

test("导航及普通快照挂起时首个绑定就地生效，打开后才能读取和重试正文", async () => {
  const { notify, entry, dialog, reads, bodies, releaseSnapshots, select, calls } = await sessionReader(true);
  await notify("A", "planPreparation", 1);
  expect(entry()).toBeNull();
  await notify("A", "projectPlanBound", 2);
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  const first = entry();
  await notify("A", "projectPlanBound", 2);
  reads.shift()!({ available: false, sessionRevision: 0 });
  await act(async () => {});
  expect(entry()).toBe(first);
  expect(bodies).toHaveLength(0);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 2 });
  releaseSnapshots();
  await act(async () => {});
  await userEvent.click(first!);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("正在读取方案"));
  expect(bodies).toHaveLength(1);
  bodies.shift()!.reject(new Error("精确读取失败"));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("精确读取失败"));
  expect(entry()?.parentElement?.textContent).not.toContain("重试");
  const retry = [...dialog()!.querySelectorAll("button")].find(button => button.textContent === "重试")!;
  await userEvent.click(retry);
  expect(bodies).toHaveLength(1);
  bodies.shift()!.resolve({ definitionPlans: [], governanceEvents: [], governanceReadThroughSequence: null, definitionSaveResults: [], definitionSaveCommands: [] });
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("此会话暂无方案"));
  await userEvent.keyboard("{Escape}");
  expect(entry()?.disabled).toBe(false);
  expect(document.activeElement).toBe(first);
  await notify("A", "projectPlanChanged", 3);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 3 });
  await act(async () => {});
  expect(entry()).toBe(first);
  await notify("A", "projectPlanChanged", 4);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 4 });
  await vi.waitFor(() => expect(entry()).toBeNull());
  await select("B");
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  await notify("A", "projectPlanBound", 5);
  expect(entry()).toBeNull();
  await notify("B", "projectPlanBound", 1);
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  const staleB = reads.shift()!;
  await select("A");
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 5 });
  staleB({ available: false, sessionRevision: 0 });
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  expect(calls.filter(c => /confirm|send_agent|enqueue/.test(c))).toEqual([]);
});

test("切回失败保留 A 的已知入口与诊断，换代和漏收放弃均能收起按钮", async () => {
  const { notify, entry, reads, readFailures, bodies, select, restart, missedAbandon } = await sessionReader();
  reads.shift()!({ available: true, sessionRevision: 8 });
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await select("B");
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 2 });
  await vi.waitFor(() => expect(entry()).toBeNull());
  await select("A");
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift();
  readFailures.at(-1)!(new Error("会话 A 关联读取失败"));
  await vi.waitFor(() => expect(document.body.textContent).toContain("会话 A 关联读取失败"));
  expect(entry()?.disabled).toBe(false);
  expect(bodies).toHaveLength(0);

  window.dispatchEvent(new Event("focus"));
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 8 });
  await vi.waitFor(() => expect(document.body.textContent).not.toContain("会话 A 关联读取失败"));
  expect(entry()?.disabled).toBe(false);

  restart("restarted");
  await notify("A", "projectPlanChanged", 1);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 1 });
  await vi.waitFor(() => expect(entry()).toBeNull());
  await notify("A", "projectPlanBound", 2);
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  reads.shift()!({ available: true, sessionRevision: 2 });
  await missedAbandon();
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 3 });
  await vi.waitFor(() => expect(entry()).toBeNull());

  expect(bodies).toHaveLength(0);
});

test("面板内不可读可恢复为最新只读正文，打开时换代仍接收新版本", async () => {
  const { notify, entry, dialog, reads, bodies, restart, calls } = await sessionReader();
  reads.shift()!({ available: true, sessionRevision: 8 });
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  await userEvent.click(entry()!);
  const material = (definitionPlans: ReturnType<typeof planRecord>[]) => ({
    definitionPlans, governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
  });
  const record = planRecord("plan:A", "v8", { terminal: true });
  bodies.shift()!.resolve(material([record]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("最新方案正文不可读"));
  const retryBody = [...dialog()!.querySelectorAll("button")].find(button => button.textContent === "重试")!;
  await userEvent.click(retryBody);
  const review = { version: 1 as const, locale: "zh-CN" as const, title: "最新方案", description: "恢复的只读正文",
    documents: { proposal: "提案", design: "设计", tasks: "任务", specs: [] } };
  bodies.shift()!.resolve(material([{ ...record, review }]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("恢复的只读正文"));
  expect(dialog()?.textContent).toContain("readOnly");
  restart("third");
  await notify("A", "projectPlanBound", 1);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  bodies.shift()!.resolve(material([{ ...record, latestProposalEventId: "new", review: { ...review, description: "换代后的正文" } }]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("换代后的正文"));
  expect(calls.filter(c => /confirm|send_agent|enqueue/.test(c))).toEqual([]);
});


test("完成勾在生成期间撤下，取消后按精确回执恢复，关闭面板始终不读正文", async () => {
  const { entry, reads, bodies, notify } = await sessionReader();
  const check = () => entry()?.querySelector(".definition-plan-entry__done");
  reads.shift()!({ available: true, sessionRevision: 8, complete: true });
  await vi.waitFor(() => expect(check()).toBeTruthy());
  await notify("A", "planGeneration", 9);
  await vi.waitFor(() => expect(check()).toBeNull());
  reads.shift()!({ available: true, sessionRevision: 9, complete: false });
  await notify("A", "planGeneration", 10);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 10, complete: true });
  await vi.waitFor(() => expect(check()).toBeTruthy());
  expect(bodies).toHaveLength(0);
});

test("固定入口屏蔽已知过期的无锚点正文，失败后可重试并切换其他可读方案", async () => {
  const { notify, entry, dialog, reads, bodies, calls } = await sessionReader();
  const review = (title: string) => ({ version: 1 as const, locale: "zh-CN" as const, title, description: title + "正文",
    documents: { proposal: title, design: "", tasks: "", specs: [] } });
  const a1 = planRecord("plan:A", "a1", { versionSequence: 1, sourceAnchor: null, review: review("A 旧版") });
  const a2 = planRecord("plan:A", "a2", { versionSequence: 2, sourceAnchor: null, review: review("A 最新") });
  const b = planRecord("plan:B", "b1", { versionSequence: 1, creationSequence: 2, review: review("B 可读") });
  const material = (definitionPlans: ReturnType<typeof planRecord>[]) => ({
    definitionPlans, governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
  });
  const button = (label: string) => [...dialog()!.querySelectorAll("button")].find(item => item.textContent === label)!;
  reads.shift()!({ available: true, sessionRevision: 8, latestVersions: { "plan:A": 1, "plan:B": 1 } });
  await vi.waitFor(() => expect(entry()).toBeTruthy());
  await userEvent.click(entry()!);
  bodies.shift()!.resolve(material([a1, b]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("A 旧版正文"));
  await userEvent.keyboard("{Escape}");
  await notify("A", "projectPlanBound", 9);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 9, latestVersions: { "plan:A": 2, "plan:B": 1 } });
  await act(async () => {});
  expect(bodies).toHaveLength(0);
  await userEvent.click(entry()!);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("正在读取方案"));
  expect(dialog()?.textContent).not.toContain("A 旧版正文");
  expect(button("方案2").disabled).toBe(false);
  bodies.shift()!.reject(new Error("最新方案读取被拒绝"));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("最新方案读取被拒绝"));
  expect(dialog()?.textContent).not.toContain("A 旧版正文");
  const close = dialog()!.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!;
  close.focus();
  expect(document.activeElement).toBe(close);
  expect(close.closest('[role="tabpanel"]')).toBeNull();
  button("方案2").focus();
  expect(document.activeElement).toBe(button("方案2"));
  await userEvent.keyboard("{Enter}");
  expect(dialog()?.textContent).toContain("B 可读正文");
  await userEvent.click(button("重试"));
  bodies.shift()!.resolve(material([a2, b]));
  await vi.waitFor(() => expect(button("方案1").disabled).toBe(false));
  expect(dialog()?.textContent).toContain("B 可读正文");
  await userEvent.click(button("方案1"));
  expect(dialog()?.textContent).toContain("A 最新正文");
  await notify("A", "projectPlanBound", 10);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  const longReview = (title: string) => ({ ...review(title), description: title + "正文" + "\n\n方案细节".repeat(24) });
  const a3 = planRecord("plan:A", "a3", { versionSequence: 3, review: longReview("A 再次更新") });
  bodies.shift()!.resolve(material([a3, b]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("A 再次更新正文"));
  expect(reads).toHaveLength(1);
  reads.shift()!({ available: true, sessionRevision: 10, latestVersions: { "plan:A": 3, "plan:B": 1 } });
  const scroll = dialog()!.querySelector<HTMLElement>(".definition-plan-dialog__scroll")!;
  scroll.style.cssText = "height: 120px; overflow: auto";
  scroll.scrollTop = 140;
  expect(scroll.scrollTop).toBe(140);
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  await notify("A", "projectPlanBound", 11);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 11, latestVersions: { "plan:A": 4, "plan:B": 1 } });
  await vi.waitFor(() => expect(dialog()?.textContent).not.toContain("A 再次更新正文"));
  const a4 = planRecord("plan:A", "a4", { versionSequence: 4, review: longReview("A 已恢复") });
  bodies.shift()!.resolve(material([a4, b]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("A 已恢复正文"));
  expect(scroll.scrollTop).toBe(140);
  expect(calls.filter(c => /confirm|send_agent|enqueue/.test(c))).toEqual([]);
});

test("同会话绑定 B 时保留 A 原位锚点和焦点，锚点直接读取 A", async () => {
  const event: SessionEvent = {
    eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "",
    parts: ["a-part", "b-part"].map(id => ({ id, kind: "toolCall", text: "", toolName: "sdable_create_definition_plan",
      arguments: "{}", argumentsTruncated: false, result: "{}", resultTruncated: false, actionExecutionId: null, status: "complete" })),
  };
  const a = { planId: "plan:A", proposalEventId: "a1", title: "A 原位方案", confirmed: false,
    sourceAnchor: { assistantEventId: event.eventId, afterPartId: "a-part" } };
  const b = { planId: "plan:B", proposalEventId: "b1", title: "B 新绑定方案", confirmed: false,
    sourceAnchor: { assistantEventId: event.eventId, afterPartId: "b-part" } };
  const { notify, entry, dialog, reads, bodies, readFailures } = await sessionReader(false, [event]);
  const anchor = (id: string) => document.querySelector<HTMLButtonElement>(`[data-proposal-reference="${id}"] button`);
  reads.shift()!({ available: true, sessionRevision: 0, latestVersions: { "plan:A": 1 }, anchors: [a] });
  await vi.waitFor(() => expect(anchor("a1")).toBeTruthy());
  const original = anchor("a1")!;
  original.focus();
  await notify("A", "projectPlanBound", 1, b.planId, 1);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  expect(anchor("a1")).toBe(original);
  expect(document.activeElement).toBe(original);
  expect(bodies).toHaveLength(0);
  reads.shift();
  readFailures.at(-1)!(new Error("B 来源位置尚不可读"));
  await vi.waitFor(() => expect(document.body.textContent).toContain("B 来源位置尚不可读"));
  expect(anchor("a1")).toBe(original);
  expect(document.activeElement).toBe(original);
  await userEvent.click(original);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("正在读取方案"));
  const record = (plan: typeof a, versionSequence: number, creationSequence: number) =>
    planRecord(plan.planId, plan.proposalEventId, { creationSequence, versionSequence, review: {
      version: 1, locale: "zh-CN", title: plan.title, description: plan.title + "正文",
      documents: { proposal: plan.title, design: "", tasks: "", specs: [] },
    } });
  const material = (definitionPlans: ReturnType<typeof planRecord>[]) => ({
    definitionPlans,
    governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
  });
  bodies.shift()!.resolve(material([record(a, 1, 1), record(b, 1, 2)]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("A 原位方案正文"));
  await userEvent.keyboard("{Escape}");
  expect(anchor("a1")).toBe(original);
  expect(document.activeElement).toBe(original);
  const retry = [...document.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "重试")!;
  await userEvent.click(retry);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: true, sessionRevision: 1, latestVersions: { "plan:A": 1, "plan:B": 1 }, anchors: [a, b] });
  await vi.waitFor(() => expect(anchor("b1")).toBeTruthy());
  expect(anchor("b1")?.disabled).toBe(false);
  const independent = anchor("b1")!;
  independent.focus();
  await notify("A", "projectPlanBound", 2, a.planId, 2);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift();
  readFailures.at(-1)!(new Error("入口回读失败"));
  await vi.waitFor(() => expect(document.body.textContent).toContain("入口回读失败"));
  expect(anchor("a1")).toBeNull();
  expect(anchor("b1")).toBe(independent);
  expect(document.activeElement).toBe(independent);
  expect(independent.disabled).toBe(false);
  await notify("A", "projectPlanBound", 2, a.planId, 2);
  expect(reads).toHaveLength(0);
  expect(bodies).toHaveLength(0);
  expect(anchor("b1")).toBe(independent);
  await userEvent.click(entry()!);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("正在读取方案"));
  expect(dialog()?.textContent).not.toContain("A 原位方案正文");
  bodies.shift()!.resolve(material([record({ ...a, proposalEventId: "a2", title: "A 新版本" }, 2, 1), record(b, 1, 2)]));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("A 新版本正文"));
  await userEvent.keyboard("{Escape}");
  expect(anchor("a1")).toBeNull();
  expect(anchor("b1")).toBe(independent);
  await userEvent.click(independent);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("B 新绑定方案正文"));
});


test("专项首次读取失败时可以从专项入口重试并由实际读取结果恢复", async () => {
  const { dialog, reads, readFailures, notify, bodies } = await sessionReader();
  const initiative = () => [...document.querySelectorAll<HTMLButtonElement>(".definition-plan-entry button")]
    .find(button => button.textContent?.trim() === "专项") ?? null;
  expect(initiative()).toBeNull();
  reads.shift();
  readFailures.at(-1)!(new Error("专项关联首次读取失败"));
  await vi.waitFor(() => expect(initiative()).not.toBeNull());
  await userEvent.click(initiative()!);
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("专项关联首次读取失败"));
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  const initialBody = bodies.shift()!;
  await userEvent.click([...dialog()!.querySelectorAll("button")].find(button => button.textContent === "重试")!);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 1, initiativeEntries: [{
    initiativeId: "i", initiativePlanId: "i", versionId: "v", title: "恢复后的专项", complete: false,
  }] });
  initialBody.reject(new Error("首次正文请求迟到失败"));
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  bodies.shift()!.resolve({
    definitionPlans: [], governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveResults: [], definitionSaveCommands: [],
    initiativeMaterials: { initiatives: [], proposals: [{
      initiativeId: "i", target: { kind: "create" }, destinationRef: "main", baseCommit: "base", confirmed: false,
      versions: [{ versionId: "v", title: "恢复后的专项", description: "恢复后的专项正文",
        sequence: 1, fingerprint: "fp", members: [], check: null, confirmed: false, canConfirm: false }],
    }] },
  });
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("恢复后的专项正文"));
  expect(dialog()?.textContent).not.toMatch(/专项关联首次读取失败|首次正文请求迟到失败/);
  await userEvent.keyboard("{Escape}");
  expect(document.activeElement).toBe(initiative());
  await userEvent.click(initiative()!);
  await notify("A", "projectPlanChanged", 2);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  reads.shift()!({ available: false, sessionRevision: 2, initiativeEntries: [] });
  await vi.waitFor(() => expect(initiative()).toBeNull());
  expect(dialog()).toBeNull();
});

test.each(["固定专项按钮", "原登记标记", "旧送审标记"])("%s 等待入口指向的正文，加载期间隐藏缓存旧稿", async source => {
  const initiativeId = "initiative:a";
  const event: SessionEvent = {
    eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "",
    parts: ["sdable_create_initiative_plan", "sdable_submit_initiative_plan"].map(toolName => ({
      id: toolName, kind: "toolCall", text: "", toolName, arguments: "{}", argumentsTruncated: false,
      result: "{}", resultTruncated: false, actionExecutionId: null, status: "complete",
    })),
  };
  const anchors: InitiativePlanAnchorSummary[] = event.parts.map(({ id }, index) => ({
    requestId: id, initiativeId, reviewIdentity: initiativeId, versionId: "v1", title: index ? "初次送审" : "原登记",
    registered: index === 0, fingerprint: "fp1", sourceAnchor: { assistantEventId: event.eventId, afterPartId: id },
  }));
  const { notify, dialog, reads, bodies, confirmInitiative } = await sessionReader(false, [event]);
  const fixed = () => document.querySelector<HTMLButtonElement>('.definition-plan-entry button[aria-label^="专项"]');
  const pill = (anchor: InitiativePlanAnchorSummary) => document.querySelector<HTMLButtonElement>(`[data-interaction-id="${anchor.requestId}"] button`);
  const title = () => dialog()?.querySelector("h2")?.textContent;
  const confirm = () => [...(dialog()?.querySelectorAll("button") ?? [])].find(button => button.textContent === "创建专项");
  const member = (name: string, dependsOn: string[] = []): InitiativePlanVersionMaterial["members"][number] => ({
    member: { kind: "change", changeId: name, revision: 1, definitionEditRevision: 0 }, title: name, description: `${name}正文`, dependsOn, changeStage: "Draft",
  });
  const old = { versionId: "v1", sequence: 1, title: "专项旧标题", description: "专项旧说明", fingerprint: "fp1",
    members: [member("缓存旧成员")], check: null, confirmed: false, canConfirm: true };
  const latest = { versionId: "v2", sequence: 2, title: "专项新标题", description: "专项新说明", fingerprint: "fp2",
    members: [member("当前成员甲"), member("新关联成员乙", ["当前成员甲"])], check: null, confirmed: false, canConfirm: true };
  const publishEntry = (version: InitiativePlanVersionMaterial) => reads.shift()!({
    available: false, sessionRevision: version.sequence, initiativeAnchors: anchors,
    initiativeEntries: [{ initiativeId, initiativePlanId: initiativeId, versionId: version.versionId, title: version.title, complete: false }],
  });
  const material = (version: InitiativePlanVersionMaterial) => ({
    definitionPlans: [], governanceEvents: [], governanceReadThroughSequence: null,
    initiativeMaterials: { initiatives: [], proposals: [{ initiativeId, target: { kind: "create" }, destinationRef: "main",
      baseCommit: "base", confirmed: false, versions: [version] }] },
  });
  publishEntry(old);
  await vi.waitFor(() => expect(fixed()).toBeTruthy());
  await userEvent.click(fixed()!);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  bodies.shift()!.resolve(material(old));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("专项旧说明"));
  await userEvent.keyboard("{Escape}");

  await notify("A", "projectPlanChanged", 2, initiativeId);
  await vi.waitFor(() => expect(reads).toHaveLength(1));
  publishEntry(latest);
  await vi.waitFor(() => expect(fixed()?.getAttribute("aria-label")).toContain(latest.title));
  expect(bodies).toHaveLength(0);
  await userEvent.click(source === "固定专项按钮" ? fixed()! : pill(anchors[source === "原登记标记" ? 0 : 1]!)!);
  await vi.waitFor(() => expect(bodies).toHaveLength(1));
  expect(title()).toBe(latest.title);
  expect(dialog()?.textContent).toContain("正在读取专项");
  expect(dialog()?.textContent).not.toMatch(/专项旧说明|缓存旧成员/);
  expect(confirm()).toBeUndefined();
  expect(pill(anchors[0]!)?.parentElement?.textContent).toContain("已登记");
  expect(pill(anchors[1]!)?.parentElement?.textContent).toContain("已送审");

  if (source === "固定专项按钮") {
    bodies.shift()!.reject(new Error("当前专项正文读取失败"));
    await vi.waitFor(() => expect(dialog()?.textContent).toContain("当前专项正文读取失败"));
    expect(title()).toBe(latest.title);
    expect(dialog()?.textContent).not.toMatch(/专项旧说明|缓存旧成员/);
    expect(confirm()).toBeUndefined();
    await userEvent.click([...dialog()!.querySelectorAll("button")].find(button => button.textContent === "重试")!);
    await vi.waitFor(() => expect(reads).toHaveLength(1));
    publishEntry(latest);
    await vi.waitFor(() => expect(bodies).toHaveLength(1));
  }
  bodies.shift()!.resolve(material(latest));
  await vi.waitFor(() => expect(dialog()?.textContent).toContain("专项新说明"));
  await userEvent.click([...dialog()!.querySelectorAll("button")].find(button => button.textContent === "方案2")!);
  expect(dialog()?.textContent).toContain("新关联成员乙正文");
  expect(dialog()?.textContent).toContain("直接前序：当前成员甲");
  expect(fixed()?.querySelector(".definition-plan-entry__done")).toBeNull();
  await userEvent.click(confirm()!);
  expect(confirmInitiative).toHaveBeenCalledExactlyOnceWith({ initiativeId, versionId: "v2", fingerprint: "fp2", commandId: `${initiativeId}:v2` });
});
