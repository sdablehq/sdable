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


let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();


  container = undefined;
  clearMocks();
});

test("Runtime owns the pending revision once and leaves other blockers to the shared interaction list", async () => {
  const revision: AgentInteractionRequest = {
    requestId: "revision", projectId: "runtime", sessionId: "session", turnId: "turn", revision: 1,
    processed: false, presentation: "blocker",
    payload: { kind: "definitionRevision", arguments: { proposalRevision: 2, proposalFingerprint: "proposal", submissionFingerprint: "submission" } },
    definitionProposal: { description: "Proposed target", actionable: true, unavailableReason: null },
  };
  const blocker: AgentInteractionRequest = {
    requestId: "blocker", projectId: "runtime", sessionId: "session", turnId: "turn", revision: 1,
    processed: false, presentation: "blocker",
    payload: { kind: "url", arguments: {message: "Runtime blocker\n\nBlocked\n\nAct", url: "https://example.com/verify"} },
  };
  mockIPC(async (command, args) => {
    if (command === "read_definition_revision") return { proposal: revision.definitionProposal, fingerprint: "original", decision: null, status: "unconfirmed" };
    if (command === "get_change_human_decisions") return humanDecisionsFixture([], [revision]);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [revision, blocker, {...blocker, requestId: "processed", processed: true, payload: {kind: "url", arguments: {message: "历史 blocker\n\n旧内容\n\n旧操作", url: "https://example.com/verify"}}}] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [revision, blocker, {...blocker, requestId: "processed", processed: true, payload: {kind: "url", arguments: {message: "历史 blocker\n\n旧内容\n\n旧操作", url: "https://example.com/verify"}}}];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const t = locales["zh-CN"];
  const change = changeFixture({ id: "change", projectId: "runtime", stage: "Running", revision: 4, description: "Current description",
    definitionRevision: { revision: 2, baseFrozenRevision: 1, approved: false,       proposal: { description: "Proposed target", documents: { proposal: "Proposed document", design: "", specs: [], tasks: "" } } } });
  container = document.body.appendChild(document.createElement("div"));

  (await renderReact(<ChangeRuntimePanel change={change} runtime={null} services={[]} workspacePath={null}
    revealingWorkspace={false} onOpenWorkspace={() => {}} t={t} locale="zh-CN" />, { container: container! }));

  await vi.waitFor(() => expect(container!.querySelectorAll(".definition-plan-anchor button")).toHaveLength(1));
  expect(container!.textContent).not.toContain("Proposed target");
  await vi.waitFor(() => expect(container!.textContent).toContain("Runtime blocker"));
  expect([...container.querySelectorAll("button")].some(button => button.textContent?.includes("确认采纳"))).toBe(true);
  const shared = container.querySelector(".change-runtime-attention");
  expect(shared?.textContent).toContain("Runtime blocker");
  expect(shared?.textContent).not.toContain("Definition 修改提案");
  expect(shared?.textContent).not.toContain("Proposed target");
  expect(shared?.querySelector('[data-interaction-id="processed"] > details:not([open])')).toBeTruthy();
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
