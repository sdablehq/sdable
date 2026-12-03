import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryAgentActionsFixture, projectEntrySessionActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { agentSessionFixture, changeFixture, agentTurnFixture, sessionEventFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { SessionEvent } from "../../types/session";
import type { Change } from "../../types/change";


let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  clearMocks();  container = undefined; });

async function harness(stage: "Draft" | "Running" | "Ready", proposal: AgentInteractionRequest, initialEvents: SessionEvent[] = [], historical: AgentInteractionRequest[] = [], approved = false) {
  const projectId = `revision-page:${crypto.randomUUID()}`;
  const session = agentSessionFixture({ id: "session", projectId, adapter: "codex", status: "connected", subject: { kind: "change", changeId: "change" }, trigger: "changesNewSession" });
  let item = { ...proposal, projectId, sessionId: session.id };
  const pending = { revision: 7, proposal: {}, approved } as NonNullable<Change["definitionRevision"]>;
  const change = changeFixture({ id: "change", projectId, stage, title: "后来标题不能替代", definitionRevision: pending });
  const turn = agentTurnFixture({ id: "turn", sessionId: session.id, eventId: "event", status: "completed", phase: "terminal" });
  const workspace = createWorkspaceStore(); workspace.selectProject(projectId);
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  mockIPC((command, payload) => {
    calls.push({ command, args: (payload ?? {}) as Record<string, unknown> });
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: ((payload ?? {}) as {sessionId?: string}).sessionId ?? null, changeId: ((payload ?? {}) as {changeId?: string}).changeId ?? null, interactions: [item, ...historical.map(record => ({ ...record, projectId: record.projectId ?? projectId, sessionId: record.sessionId }))] });
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [item, ...historical.map(record => ({ ...record, projectId: record.projectId ?? projectId, sessionId: record.sessionId }))];
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "decide_definition_revision") {
      item = { ...item, revision: item.revision + 1, processed: true, historyText: "已采纳",
        definitionProposal: { ...item.definitionProposal!, actionable: false, resultStage: stage === "Ready" ? "Running" : stage,
          canContinueDraft: stage === "Draft" },
      };
      return change;
    }
    if (command === "revise_running_definition") return change;
    if (command === "process_session_interaction") {
      const retry = item.continuation?.error != null;
      const continuation = { commandId: "continue:request", turnId: retry ? "next" : null,
        error: retry ? null : "来源会话入队失败" };
      item = { ...item, revision: item.revision + 1, continuation };
      return { processed: true, sourceSessionId: session.id, event: null, continuation };
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  async function render(events: SessionEvent[]) {
    const model = projectEntryModelFixture({ selectedProject: { id: projectId, available: true } as never, selectedChatSession: session, selectedChange: change,
      chatEvents: events, sessionAgentTurns: [turn], sessionHasActiveTurn: () => false, recordInteractionResponse: () => {}, activeAdapterId: "codex" });
    (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ChatWorkspace sessionViews={["definition-plan"]} embedded scope="change" changeContext={null} title="test" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive"><ProjectEntryChatContent conversation={model} commands={{ ...projectEntryAgentActionsFixture(), ...projectEntrySessionActionsFixture() }} definitionRecovery={{ feedback: null, resume: async () => {} }} agentPermissionMode="requestApproval" setPreferredAgentPermissionMode={() => {}} sessionHasActiveWork={() => false} openAgentSettings={() => {}} openDetailSection={() => {}} publishAction={() => {}} /></ChatWorkspace></WorkspaceStoreContext.Provider>, { container: container! }));
  }
  await render(initialEvents);
  return { calls, render, item, turn,
    publish(next: AgentInteractionRequest) { item = { ...next, projectId, sessionId: session.id }; },
  };
}
const proposal: AgentInteractionRequest = { requestId: "request", sessionId: "session", turnId: "turn", revision: 3, processed: false, presentation: "blocker", payload: { kind: "definitionRevision", arguments: { proposalRevision: 7, proposalFingerprint: "fingerprint", submissionFingerprint: "submission" } }, definitionProposal: { changeId: "change", preparedTitle: "准备时的很长标题".repeat(8), description: "提案独有正文", actionable: true, unavailableReason: null } };
function origin(id = "tool") { return sessionEventFixture({ eventId: "event", sequence: 1, kind: "assistantMessage", parts: [messagePartFixture({ id, kind: "toolCall", status: "complete", toolName: "sdable_propose_definition_revision", result: JSON.stringify({ status: "awaitingHumanConfirmation", interactionId: "request", proposalRevision: 7 }) })] }); }
function click(node: HTMLElement) { flushSync(() => node.click()); }

for (const stage of ["Draft", "Running", "Ready"] as const) test(`${stage} 页面只有弹窗提供修订确认`, async () => {
  const h = await harness(stage, proposal);
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  expect(container!.textContent).not.toContain("提案独有正文");
  expect(container!.textContent).not.toContain("确认采纳");
  const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  expect(entry.getAttribute("aria-label")).toContain(proposal.definitionProposal!.preparedTitle);
  click(entry);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("提案独有正文"));
  const dialog = document.querySelector("dialog")!;
  expect(dialog.querySelector("h2")?.textContent).toBe(proposal.definitionProposal!.preparedTitle);
  expect(dialog.textContent).not.toContain("原聊天位置未确认");
  const confirm = [...dialog.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === "确认采纳")!;
  expect(confirm.disabled).toBe(false); click(confirm);
  await vi.waitFor(() => expect(h.calls.filter(call => call.command === "decide_definition_revision")).toHaveLength(1));
  expect(h.calls.find(call => call.command === "decide_definition_revision")?.args).toEqual({
    projectId: h.item.projectId, changeId: "change", revision: 7, fingerprint: "fingerprint", action: "accept",
    planId: null, versionId: null,
  });
});

test("无来源、重复来源及恢复唯一来源共用定位，正文始终可读", async () => {
  const h = await harness("Draft", { ...proposal, sourceAnchor: { assistantEventId: "event", afterPartId: "tool" } });
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  click(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).not.toContain("原聊天位置未确认"));
  expect(document.querySelector("dialog")?.textContent).toContain("提案独有正文");
  const first = origin();
  await h.render([{ ...first, parts: [...first.parts, { ...first.parts[0]! }] }]);
  expect(document.querySelector("dialog")?.textContent).not.toContain("原聊天位置未确认");
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(0);
  await h.render([first]);
  await vi.waitFor(() => expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(1));
  expect(document.querySelector("dialog")?.textContent).not.toContain("原聊天位置未确认");
  await h.render([first]);
  expect(container!.querySelectorAll(".definition-plan-anchor")).toHaveLength(1);
  expect(document.querySelector("dialog")?.textContent).toContain("提案独有正文");
});


test("省略标题的最新文档修订保留准备标题且不暴露历史", async () => {
  const longTitle = "文档修订的准备标题".repeat(10);
  const { description: _description, ...withoutDescription } = proposal.definitionProposal!;
  const doc: AgentInteractionRequest = { ...proposal, definitionProposal: { ...withoutDescription, preparedTitle: longTitle, documents: { proposal: "文档正文", design: "设计正文", specs: [], tasks: "任务正文" } } };
  const old: AgentInteractionRequest = { ...proposal, requestId: "historical", turnId: "old-turn", processed: true, payload: { kind: "definitionRevision", arguments: { proposalRevision: 6, proposalFingerprint: "old", submissionFingerprint: "old-submit" } }, definitionProposal: { ...proposal.definitionProposal!, preparedTitle: "历史版本原始标题", description: "历史正文", actionable: false } };
  const h = await harness("Ready", doc, [], [old]);
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  expect(entry.getAttribute("aria-label")).toContain(longTitle); click(entry);
  await vi.waitFor(() => expect(document.querySelector("dialog h2")?.textContent).toBe(longTitle));
  click([...document.querySelectorAll<HTMLButtonElement>('dialog [role="tab"]')].find(tab => tab.textContent === "Proposal")!);
  expect(document.querySelector("dialog")?.textContent).toContain("文档正文");
  expect(document.querySelector("dialog")?.textContent).not.toContain("历史版本原始标题");
  expect(document.querySelector("dialog")?.textContent).not.toContain("历史正文");
  expect(h.calls.filter(call => call.command === "process_session_interaction")).toHaveLength(0);
});


test("已批准修订的原投影恢复仅在其方案弹窗内可达", async () => {
  const h = await harness("Running", proposal, [], [], true);
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  expect(container!.textContent).not.toContain("完成文档投影");
  click(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!);
  const dialog = document.querySelector("dialog")!;
  await vi.waitFor(() => expect(dialog.textContent).toContain("完成文档投影"));
  click([...dialog.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "完成文档投影")!);
  await vi.waitFor(() => expect(h.calls.filter(call => call.command === "revise_running_definition")).toHaveLength(1));
  expect(h.calls.find(call => call.command === "revise_running_definition")!.args).toMatchObject({ projectId: h.item.projectId, changeId: "change", operation: "approve", expectedRevision: 7 });
  expect(h.calls.filter(call => call.command === "process_session_interaction")).toHaveLength(0);
});


test("最新修订不可读时不回退可读旧稿", async () => {
  const latest = { ...proposal, requestId: "latest-unreadable", definitionProposal: null,
    payload: { kind: "definitionRevision" as const, arguments: { proposalRevision: 8, proposalFingerprint: "p8", submissionFingerprint: "f8" } } };
  const h = await harness("Ready", proposal, [], [latest]);
  await vi.waitFor(() => expect(container!.textContent).toContain("修订提案的精确正文不可读取"));
  const button = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  expect(button.disabled).toBe(true); click(button);
  expect(document.querySelector("dialog")).toBeNull();
  expect(h.calls.filter(call => call.command === "process_session_interaction")).toHaveLength(0);
});

test("本会话已处理最新修订保持只读且不混入子会话更新", async () => {
  const child = { ...proposal, requestId: "child", sessionId: "child", payload: { kind: "definitionRevision" as const,
    arguments: { proposalRevision: 9, proposalFingerprint: "child", submissionFingerprint: "child" } },
    definitionProposal: { ...proposal.definitionProposal!, description: "子会话正文" } };
  const h = await harness("Running", { ...proposal, processed: true, definitionProposal: { ...proposal.definitionProposal!, actionable: false } }, [], [child]);
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  click(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("提案独有正文"));
  expect(document.querySelector("dialog")?.textContent).not.toContain("子会话正文");
  expect(document.querySelector("dialog")?.textContent).not.toContain("确认采纳");
  expect(document.querySelector("dialog .agent-interaction-source")).toBeNull();
  expect(h.calls.filter(call => call.command === "process_session_interaction")).toHaveLength(0);
});

test("双栏阅读时换稿，采纳只提交当前所见的精确修订", async () => {
  const reviewed: AgentInteractionRequest = { ...proposal, definitionProposal: { ...proposal.definitionProposal!,
    review: { previousDescription: "原描述", impact: { titleChanged: false, descriptionChanged: true, documentsChanged: false, definitionChanged: true } } } };
  const h = await harness("Running", reviewed);
  const entry = () => container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  const dialogButton = (label: string) => [...document.querySelectorAll<HTMLButtonElement>("dialog button")]
    .find(button => button.textContent === label)!;
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  click(entry());
  click(dialogButton("描述"));
  click(dialogButton("双栏"));
  h.publish({ ...reviewed, requestId: "new-request", payload: { kind: "definitionRevision",
    arguments: { proposalRevision: 8, proposalFingerprint: "new-fingerprint", submissionFingerprint: "new-submission" } },
    definitionProposal: { ...reviewed.definitionProposal!, description: "新登记正文" } });
  click(entry());
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("新登记正文"));
  expect(document.querySelector('dialog [role="tab"][aria-selected="true"]')?.textContent).toBe("描述");
  expect(document.querySelector('dialog [data-layout="split"]')).not.toBeNull();
  click(dialogButton("确认采纳"));
  await vi.waitFor(() => expect(h.calls.filter(call => call.command === "decide_definition_revision")
    .map(call => call.args)).toEqual([{ projectId: h.item.projectId, changeId: "change", revision: 8,
      fingerprint: "new-fingerprint", action: "accept", planId: null, versionId: null }]));
});

test("Draft 采纳后来源会话入队失败，原位只重试同一接续", async () => {
  const h = await harness("Draft", proposal);
  const entry = () => container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  const button = (name: string) => [...document.querySelectorAll<HTMLButtonElement>("dialog button")]
    .find(node => node.textContent === name);
  await vi.waitFor(() => expect(entry()?.disabled).toBe(false));
  click(entry());
  click(button("确认采纳")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("已采纳"));
  expect(button("确认采纳")).toBeUndefined();
  await vi.waitFor(() => expect(button("继续来源会话")).toBeDefined());
  click(button("继续来源会话")!);
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("来源会话入队失败"));
  expect(document.querySelector("dialog")?.textContent).toContain("已采纳");
  click(button("仅重试接续")!);
  await vi.waitFor(() => expect(button("仅重试接续")).toBeUndefined());
  expect(document.querySelector("dialog")?.textContent).toContain("已采纳");
  expect(h.calls.filter(call => call.command === "decide_definition_revision")).toHaveLength(1);
  const continuations = h.calls.filter(call => call.command === "process_session_interaction");
  expect(continuations).toHaveLength(2);
  for (const call of continuations) expect(call.args).toMatchObject({
    projectId: h.item.projectId, requestId: h.item.requestId, response: null, continueSession: true,
  });
  expect(h.calls.some(call => call.command === "begin_running" || call.command === "approve_and_run")).toBe(false);
  console.info("Draft 来源与操作", { source: h.item.sessionId, calls: h.calls
    .filter(call => ["decide_definition_revision", "process_session_interaction"].includes(call.command)) });
});
