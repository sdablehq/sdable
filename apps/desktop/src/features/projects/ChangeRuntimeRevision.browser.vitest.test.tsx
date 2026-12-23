import { humanDecisionsFixture } from "../../../../../quality/fixtures/data/human-decisions";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ChangeRuntimePanel } from "./ChangeRuntimePanel";
import "./changeWorkspace.scss";
import "../../styles/app.scss";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { RuntimeWorkRoundBlocker } from "../../lib/workRoundBlockers";


let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();


  container = undefined;
  clearMocks();
});

function revisionRequest(revision: number, title?: string): AgentInteractionRequest {
  return {
    requestId: `revision-${revision}`, projectId: "runtime", sessionId: "session", turnId: "turn", revision: 1,
    processed: false, presentation: "blocker", turnStartedAtMs: 1000,
    payload: { kind: "definitionRevision", arguments: { proposalRevision: revision, proposalFingerprint: `proposal-${revision}`, submissionFingerprint: `submission-${revision}` } },
    definitionProposal: { ...(title ? { title } : {}), description: `提议内容 ${revision}`, actionable: true, unavailableReason: null },
  };
}

function ordinaryInput(): RuntimeWorkRoundBlocker {
  return { changeId: "change", attemptId: "attempt", roundId: "round", id: "blocker", originTurnId: "turn",
    content: { title: "需要确认的阻塞", explanation: "阻塞说明", humanAction: "请答复" },
    revision: 0, decision: null, turnStartedAtMs: 2000, actionable: true };
}

const panel = (change = changeFixture({ id: "change", projectId: "runtime", stage: "Running", revision: 1 })) =>
  <ChangeRuntimePanel change={change} runtime={null} services={[]} workspacePath={null}
    revealingWorkspace={false} onOpenWorkspace={() => {}} t={locales["zh-CN"]} locale="zh-CN" />;

test("运行页用普通事项行承载修订，详情只读且不再出现聊天 pill", async () => {
  const revision = revisionRequest(2);
  const blocker = ordinaryInput();
  mockIPC(async (command, args) => {
    if (command === "read_definition_revision") return { proposal: revision.definitionProposal, fingerprint: "original", decision: null, status: "unconfirmed" };
    if (command === "get_change_human_decisions") return humanDecisionsFixture([blocker], [revision]);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(panel(), { container: container! });

  await vi.waitFor(() => expect(container!.querySelector(".runtime-revision-item")).toBeTruthy());
  const items = [...container!.querySelectorAll(".work-round-blockers__items > article.work-round-blocker")];
  expect(items).toHaveLength(2);
  expect(items[0]!.textContent).toContain("需要确认的阻塞");
  expect(items[0]!.textContent).toContain("请答复");
  expect(items[1]!.textContent).toContain("方案修订 #2");
  expect(items[1]!.textContent).toContain("待决策");
  expect(items[1]!.querySelector(":scope > header")).toBeTruthy();
  expect(items[1]!.querySelector(":scope > details")).toBeNull();
  expect(items[1]!.querySelector("time")?.dateTime).toBe(new Date(1000).toISOString());
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
  expect([...items[1]!.querySelectorAll("button")].map(button => button.textContent))
    .toEqual(["查看修订详情", "确认采纳", "拒绝", "忽略"]);

  await userEvent.click([...items[1]!.querySelectorAll("button")].find(button => button.textContent === "查看修订详情")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeTruthy());
  const dialog = document.querySelector("dialog")!;
  expect(dialog.textContent).toContain("提议内容 2");
  expect([...dialog.querySelectorAll("button")].map(button => button.textContent)).not.toContain("确认采纳");
  await userEvent.click(dialog.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!);
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
});

test("提交决定后原位折叠可回看，失败保留原行重试", async () => {
  const revision = revisionRequest(2);
  let pending = true;
  let saved: "cancel" | null = null;
  let attempts = 0;
  const projection = () => ({
    waiting: { workRoundBlocker: false, definitionRevision: pending ? 2 : null, definitionPlanId: pending ? "plan" : undefined, definitionVersionId: pending ? "version" : undefined },
    items: [{ kind: "definitionRevision", proposalRevision: 2, planId: "plan", versionId: "version", pending, turnStartedAtMs: 1000 }],
  });
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return projection();
    if (command === "read_definition_revision") return { proposal: revision.definitionProposal, fingerprint: "fingerprint", decision: saved, status: saved ? "notAdopted" : "unconfirmed", planId: "plan", versionId: "version" };
    if (command === "decide_definition_revision") {
      attempts++;
      expect(args).toMatchObject({ projectId: "runtime", changeId: "change", revision: 2, fingerprint: "fingerprint", action: "cancel", planId: "plan", versionId: "version" });
      if (attempts === 1) throw new Error("决定保存失败");
      saved = "cancel";
      pending = false;
      return changeFixture({ id: "change", projectId: "runtime", stage: "Running", revision: 2 });
    }
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: (args as {changeId?: string}).changeId ?? null, interactions: [] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const mount = async () => { await renderReact(panel(), { container: container! }); };
  const item = () => container!.querySelector<HTMLElement>(".runtime-revision-item");
  const button = (label: string) => [...item()!.querySelectorAll("button")].find(button => button.textContent === label)!;
  await mount();
  await vi.waitFor(() => expect(item()?.textContent).toContain("确认采纳"));

  await userEvent.click(button("忽略"));
  await vi.waitFor(() => expect(item()!.textContent).toContain("决定保存失败"));
  expect(item()!.querySelector(":scope > header")).toBeTruthy();
  await userEvent.click(button("忽略"));
  await vi.waitFor(() => expect(item()!.querySelector(":scope > details:not([open])")).toBeTruthy());
  expect(item()!.textContent).toContain("已忽略");
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
  expect(attempts).toBe(2);

  await userEvent.click(item()!.querySelector("summary")!);
  expect(item()!.textContent).toContain("查看修订详情");
  await userEvent.click(button("查看修订详情"));
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("提议内容 2"));
  await userEvent.click(document.querySelector<HTMLButtonElement>('dialog [aria-label="关闭"]')!);
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());

  await cleanupReact();
  document.body.append(container!);
  await mount();
  await vi.waitFor(() => expect(item()?.textContent).toContain("已忽略"));
  expect(item()!.querySelector(":scope > details:not([open])")).toBeTruthy();
  expect(item()!.textContent).toContain("方案修订 #2");
});

test("准备中保留原重试，失败留在原行", async () => {
  const revision = revisionRequest(2);
  let status: "projectionPending" | "completed" = "projectionPending";
  let attempts = 0;
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return {
      waiting: { workRoundBlocker: false, definitionRevision: null },
      items: [{ kind: "definitionRevision", proposalRevision: 2, planId: "plan", versionId: "version", pending: false, turnStartedAtMs: 1000 }],
    };
    if (command === "read_definition_revision") return { proposal: revision.definitionProposal, fingerprint: "fingerprint", decision: "accept", status, planId: "plan", versionId: "version" };
    if (command === "decide_definition_revision") {
      attempts++;
      expect(args).toMatchObject({ revision: 2, action: "resume", planId: "plan", versionId: "version" });
      if (attempts === 1) throw new Error("投影失败");
      status = "completed";
      return changeFixture({ id: "change", projectId: "runtime", stage: "Running", revision: 2 });
    }
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: (args as {changeId?: string}).changeId ?? null, interactions: [] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(panel(), { container: container! });
  const item = () => container!.querySelector<HTMLElement>(".runtime-revision-item");
  const retry = () => [...item()!.querySelectorAll("button")].find(button => button.textContent === "完成文档投影")!;
  await vi.waitFor(() => expect(item()?.textContent).toContain("完成文档投影"));
  expect(item()!.textContent).toContain("准备中");
  expect(item()!.querySelector(":scope > details:not([open])")).toBeTruthy();
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
  await userEvent.click(item()!.querySelector("summary")!);
  await userEvent.click(retry());
  await vi.waitFor(() => expect(item()!.textContent).toContain("投影失败"));
  await userEvent.click(retry());
  await vi.waitFor(() => expect(item()!.textContent).toContain("已采纳"));
  expect([...item()!.querySelectorAll("button")].some(button => button.textContent === "完成文档投影")).toBe(false);
  expect(attempts).toBe(2);
});

test("同名修订凭修订号区分并打开对应版本", async () => {
  const two = revisionRequest(2, "同名修订");
  const three = revisionRequest(3, "同名修订");
  const reads: Record<string, unknown>[] = [];
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return {
      waiting: { workRoundBlocker: false, definitionRevision: 3, definitionPlanId: "plan-3", definitionVersionId: "version-3" },
      items: [
        { kind: "definitionRevision", proposalRevision: 2, planId: "plan-2", versionId: "version-2", pending: false, turnStartedAtMs: 2000 },
        { kind: "definitionRevision", proposalRevision: 3, planId: "plan-3", versionId: "version-3", pending: true, turnStartedAtMs: 3000 },
      ],
    };
    if (command === "read_definition_revision") {
      reads.push(args as Record<string, unknown>);
      const revision = (args as { revision: number }).revision;
      return { proposal: (revision === 2 ? two : three).definitionProposal, fingerprint: `fingerprint-${revision}`, decision: null, status: "unconfirmed" };
    }
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: (args as {changeId?: string}).changeId ?? null, interactions: [] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(panel(), { container: container! });
  const item = (revision: number) => [...container!.querySelectorAll<HTMLElement>(".runtime-revision-item")]
    .find(element => element.textContent?.includes(`#${revision}`))!;
  await vi.waitFor(() => expect(item(2).textContent).toContain("同名修订 · #2"));
  await vi.waitFor(() => expect(item(3).textContent).toContain("同名修订 · #3"));
  expect(reads.map(call => [call.revision, call.planId, call.versionId])).toEqual(
    expect.arrayContaining([[2, "plan-2", "version-2"], [3, "plan-3", "version-3"]]));

  await userEvent.click(item(2).querySelector("summary")!);
  await userEvent.click([...item(2).querySelectorAll("button")].find(button => button.textContent === "查看修订详情")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("提议内容 2"));
  expect(document.querySelector("dialog")?.textContent).not.toContain("提议内容 3");
  await userEvent.click(document.querySelector<HTMLButtonElement>('dialog [aria-label="关闭"]')!);
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());

  await userEvent.click([...item(3).querySelectorAll("button")].find(button => button.textContent === "查看修订详情")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("提议内容 3"));
  expect(document.querySelector("dialog")?.textContent).not.toContain("提议内容 2");
});

test("运行页处理普通阻塞后原位折叠，重新挂载仍可回读", async () => {
  const longTitle = "原阻塞事项".repeat(30);
  let item: AgentInteractionRequest = {requestId: "done-only", projectId: "done-project", sessionId: "s", turnId: "t", revision: 1, processed: false, presentation: "blocker", turnStartedAtMs: 3000, createdSequence: 1, payload: {kind: "url", arguments: {message: longTitle, url: "https://example.com/verify"}}};
  const modal: AgentInteractionRequest = {...item, requestId: "modal", processed: true, presentation: "modal"};
  const older: AgentInteractionRequest = {...item, requestId: "older", processed: true, turnStartedAtMs: 1000, historyText: "较早答复"};
  let reads = 0;
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return humanDecisionsFixture();
    if (command === "read_session_realtime_snapshot") { reads++; return sessionRealtimeSnapshot({changeId: (args as {changeId?: string}).changeId ?? null, interactions: [older, modal, item]}); }
    if (command === "process_session_interaction") {
      item = {...item, revision: 2, processed: true, historyText: "已保存的答复"};
      return {processed: true, sourceSessionId: "s", event: null, continuation: null};
    }
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, {shouldMockEvents: true});
  const change = changeFixture({id: "done-change", projectId: "done-project", stage: "Running", revision: 1});
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "400px";
  const mount = async () => {

    (await renderReact(<ChangeRuntimePanel change={change} services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={() => {}} t={locales["zh-CN"]} locale="zh-CN"/>, { container: container! }));
  };
  await mount();
  const card = () => container!.querySelector<HTMLElement>('[data-interaction-id="done-only"]');
  await vi.waitFor(() => expect(card()).toBeTruthy());
  const original = card();
  const title = original!.querySelector("h4")!;
  expect(title.title).toBe(longTitle);
  expect(getComputedStyle(title).textOverflow).toBe("ellipsis");
  expect(title.scrollWidth).toBeGreaterThan(title.clientWidth);
  expect(container.scrollWidth).toBe(container.clientWidth);
  expect(Array.from(container.querySelectorAll(".runtime-interaction"), row => row.getAttribute("data-interaction-id"))).toEqual(["done-only", "older"]);
  await userEvent.click([...card()!.querySelectorAll("button")].find(button => button.textContent === "处理")!);
  await vi.waitFor(() => expect(card()?.querySelector(":scope > details:not([open])")).toBeTruthy());
  expect(card()).toBe(original);
  expect(card()?.innerText).toContain("已处理");
  expect(card()?.querySelector("summary")?.textContent).toContain("原阻塞事项");
  expect(card()?.innerText).not.toContain("已保存的答复");
  expect(card()?.querySelector("time")?.dateTime).toBe(new Date(3000).toISOString());
  expect(container.querySelector('[data-interaction-id="modal"]')).toBeNull();
  const oldReads = reads;
  await cleanupReact();
  document.body.append(container);
  await mount();
  await vi.waitFor(() => expect(reads).toBeGreaterThan(oldReads));
  await vi.waitFor(() => expect(card()?.querySelector(":scope > details:not([open])")).toBeTruthy());
  await userEvent.click(card()!.querySelector("summary")!);
  expect(card()?.innerText).toContain("已保存的答复");
  expect(card()?.innerText).toContain("原阻塞事项");
  expect(card()?.innerText).toContain("https://example.com/verify");
});

test("已处理项接续失败保留仅接续重试，成功后回到折叠历史", async () => {
  let item: AgentInteractionRequest = {requestId: "retry-continuation", projectId: "retry-project", sessionId: "source", sourceTitle: "导出任务 Session", turnId: "t", revision: 1, processed: true, presentation: "blocker", historyText: "已保存的决定", continuation: {commandId: "cmd", turnId: null, error: "接续失败"}, payload: {kind: "url", arguments: {message: "原事项\n\n原始说明\n\n人工操作", url: "https://example.com/verify"}}};
  const calls: unknown[] = [];
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return humanDecisionsFixture();
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [item]});
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [item];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "process_session_interaction") {
      calls.push(args);
      if (calls.length === 1) throw new Error("重试请求失败");
      item = {...item, revision: 2, continuation: {commandId: "cmd", turnId: "next", error: null}};
      return {processed: true, sourceSessionId: "source", event: null, continuation: item.continuation};
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, {shouldMockEvents: true});
  const change = changeFixture({id: "retry-change", projectId: "retry-project", stage: "Running", revision: 1});
  container = document.body.appendChild(document.createElement("div"));
  (await renderReact(<ChangeRuntimePanel change={change} runtime={null} services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={() => {}} t={locales["zh-CN"]} locale="zh-CN"/>, { container: container! }));
  await vi.waitFor(() => expect(container!.textContent).toContain("仅重试接续"));
  const errors = container.querySelector(".change-runtime-attention [data-interaction-id=retry-continuation]")!;
  expect(errors.querySelector(":scope > header")?.textContent).toContain("原事项");
  for (const text of ["原事项", "原始说明", "人工操作", "已保存的决定", "接续失败", "来源 Session · 导出任务 Session"]) expect(errors.textContent).toContain(text);
  const retry = () => [...container!.querySelectorAll("button")].find(button => button.textContent?.includes("仅重试接续"))!;
  retry().click();
  await vi.waitFor(() => expect(container!.textContent).toContain("重试请求失败"));
  expect(container.querySelectorAll(".change-runtime-attention:not([hidden])")).toHaveLength(1);
  retry().click();
  await vi.waitFor(() => expect(container!.querySelector('.change-runtime-attention [data-interaction-id="retry-continuation"] > details:not([open])')).toBeTruthy());
  expect(calls).toHaveLength(2);
  for (const args of calls) expect(args).toMatchObject({projectId: "retry-project", requestId: "retry-continuation", response: null, continueSession: true});
});

test("切换运行页签保留待答复多题的输入草稿", async () => {
  const request: AgentInteractionRequest = {
    requestId: "draft-questions", projectId: "draft-project", sessionId: "session", turnId: "turn",
    revision: 1, processed: false, presentation: "blocker",
    payload: { kind: "questions", arguments: { questions: [
      { id: "q1", header: "第一题", question: "选择第一题的答案", options: [{ label: "选项 A" }, { label: "选项 B" }] },
      { id: "q2", header: "第二题", question: "选择第二题的答案", options: [{ label: "选项 C" }, { label: "选项 D" }] },
    ] } },
  };
  mockIPC(async (command, args) => {
    if (command === "get_change_human_decisions") return humanDecisionsFixture();
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: (args as {changeId?: string}).changeId ?? null, interactions: [request] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const change = changeFixture({ id: "draft-change", projectId: "draft-project", stage: "Running", revision: 1 });
  container = document.body.appendChild(document.createElement("div"));
  const draw = (active: boolean) =>
    <ChangeRuntimePanel active={active} change={change} runtime={null} services={[]} workspacePath={null}
      revealingWorkspace={false} onOpenWorkspace={() => {}} t={locales["zh-CN"]} locale="zh-CN" />;
  const view = await renderReact(draw(true), { container: container! });
  const card = () => container!.querySelector<HTMLElement>('[data-interaction-id="draft-questions"]');
  await vi.waitFor(() => expect(card()).toBeTruthy());
  const choose = async (option: string) => {
    const label = [...card()!.querySelectorAll<HTMLLabelElement>("label")]
      .find(node => node.textContent?.includes(option))!;
    await userEvent.click(label.querySelector<HTMLInputElement>("input")!);
  };
  await choose("选项 A");
  await choose("选项 C");
  expect([...card()!.querySelectorAll<HTMLInputElement>("input:checked")]).toHaveLength(2);
  await view.rerender(draw(false));
  await view.rerender(draw(true));
  await vi.waitFor(() => expect(card()).toBeTruthy());
  expect([...card()!.querySelectorAll<HTMLInputElement>("input:checked")]).toHaveLength(2);
  expect([...card()!.querySelectorAll<HTMLLabelElement>('[data-selected="true"]')].map(node => node.textContent))
    .toEqual(["1选项 A", "1选项 C"]);
});

test("reentering the runtime tab reads the original Attempt preparation receipt", async () => {
  const change = changeFixture({ id: "old-change", projectId: "project", attemptId: "old-attempt", stage: "Running" });
  let reads = 0;
  mockIPC((command, args) => {
    if (command === "get_attempt_preparation") {
      expect(args).toMatchObject({ projectId: change.projectId, attemptId: change.attemptId });
      reads++;
      return { status: "failed", workspace: "/old/worktree", command: "prepare.sh", output: "dependency unavailable" };
    }
    if (command === "get_change_human_decisions") return humanDecisionsFixture();
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: change.id });
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_attempt_resource_metrics") return null;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const panel = (active: boolean) => <ChangeRuntimePanel active={active} change={change}
    services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={() => {}}
    t={locales["zh-CN"]} locale="zh-CN" />;
  container = document.body.appendChild(document.createElement("div"));
  const view = await renderReact(panel(true), { container });
  await vi.waitFor(() => expect(container?.textContent).toContain("/old/worktree"));
  await view.rerender(panel(false));
  await view.rerender(panel(true));
  await vi.waitFor(() => expect(container?.textContent).toContain("dependency unavailable"));
  expect(container?.textContent).toContain("prepare.sh");
  expect(reads).toBe(2);
});
