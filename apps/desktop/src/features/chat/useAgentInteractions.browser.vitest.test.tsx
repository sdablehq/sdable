import { assert, expect } from "vitest";
import { cleanup, renderHook } from "vitest-browser-react/pure";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { mockSessionRealtimeHost } from "../../../../../quality/fixtures/tauri/session-realtime-host";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { SessionEvent } from "../../types/session";
import { refreshSessionRealtime, type SessionRealtimeScope } from "../../state/project/sessionRealtime";
import { AppResponseError } from "../../lib/errors";
import { useAgentInteractions, type InteractionReaderProps } from "./useAgentInteractions";

const hooks = vi.hoisted(() => ({
  projects: new Map<string, ProjectStore>(),
}));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: (id: string) => hooks.projects.get(id) }));
vi.mock("./permissionAttention", () => ({ refreshPermissionAttention: async () => {}, applyPermissionAttention: () => {} }));

const snapshots = new Map<string, AgentInteractionRequest[]>();
let ipc: ReturnType<typeof mockSessionRealtimeHost>;
let active: { project: ProjectStore; scope: SessionRealtimeScope };
let failure: unknown;
let reads: number;
beforeEach(() => {
  localStorage.setItem("sdable.locale", "zh-CN");
  reads = 0;
  ipc = mockSessionRealtimeHost(({ projectId }) => {
    reads++;
    if (failure) throw failure;
    return { interactions: snapshots.get(projectId) ?? [] };
  });
});
afterEach(async () => { await cleanup(); snapshots.clear(); hooks.projects.clear(); failure = undefined; clearMocks(); vi.unstubAllGlobals(); });
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const request: AgentInteractionRequest = {
  requestId: "permission", projectId: "A", sessionId: "child", parentSessionId: "parent", turnId: "original-turn",
  revision: 1, presentation: "modal", processed: false,
  payload: { kind: "permission", arguments: { toolCall: { toolCallId: "tool" }, options: [{ optionId: "allow", name: "Allow", kind: "allow_once" }] } },
};
const revisionRequest: AgentInteractionRequest = { ...request, requestId: "revision", presentation: "blocker", payload: { kind: "definitionRevision", arguments: { proposalRevision: 2, proposalFingerprint: "p", submissionFingerprint: "s" } }, definitionProposal: { actionable: true, unavailableReason: null, observedChangeRevision: 3 } };
const event: SessionEvent = { eventId: "answer", kind: "userMessage", sequence: 10, content: "Permission recorded", parts: [] };

async function reader(project: ProjectStore, props: Partial<InteractionReaderProps> = {}) {
  hooks.projects.set(project.projectId, project);
  active = { project, scope: { sessionId: "parent", ...props } };
  const view = await renderHook(() => useAgentInteractions({ projectId: project.projectId, sessionId: "parent", locale: "zh-CN", ...props }));
  return view;
}

async function emitSnapshot(interactions: AgentInteractionRequest[]) {
  snapshots.set(active.project.projectId, interactions);
  await refreshSessionRealtime(active.project, active.scope);
}
async function emitInteraction(value: AgentInteractionRequest) {
  await ipc.publish(active.project, active.scope, "interaction", value);
}
const scopes = [{ sessionId: "parent" }, { sessionId: undefined, changeId: "change" }];

test.each(scopes)("挂载后自动读取范围内的交互快照：%o", async props => {
  const project = createProjectStore("A");
  snapshots.set(project.projectId, [request]);
  const view = await reader(project, props);
  await vi.waitUntil(() => view.result.current.loaded);
  assert.deepEqual(view.result.current.requests, [request]);
  assert.equal(view.result.current.loaded, true);
  await view.unmount();
});

test("较新事件覆盖旧修订，终止事件不可回退", async () => {
  const project = createProjectStore("A");
  const view = await reader(project);
  await emitSnapshot([request]);
  await emitInteraction({ ...request, revision: 2 });
  assert.equal(view.result.current.requests[0]?.revision, 2);
  await emitInteraction({ ...request, revision: 1 });
  assert.equal(view.result.current.requests[0]?.revision, 2, "旧修订不回退");
  await emitInteraction({ ...request, revision: 2, processed: true });
  assert.equal(view.result.current.requests[0]?.processed, true, "终止事件覆盖进行中状态");
  await emitSnapshot([{ ...request, revision: 2, processed: false }]);
  assert.equal(view.result.current.requests[0]?.processed, true, "迟到旧快照不能把已处理交互恢复为进行中");
});

test("原 Turn 过期事件移除待答 Modal，旧快照和事件不会恢复它", async () => {
  const project = createProjectStore("A");
  const view = await reader(project);
  const modal = { ...request, projectId: "A" };
  await emitSnapshot([modal]);
  assert.deepEqual(view.result.current.requests, [modal]);
  await emitInteraction({ ...modal, expired: true });
  assert.deepEqual(view.result.current.requests, []);
  await emitInteraction(modal);
  await emitSnapshot([modal]);
  assert.deepEqual(view.result.current.requests, []);
});

test("已处理的原生权限从列表移除，持久交互保留为已处理", async () => {
  const project = createProjectStore("A");
  const view = await reader(project);
  await emitSnapshot([{ ...request, projectId: null }, { ...revisionRequest, projectId: "A" }]);
  assert.deepEqual(view.result.current.requests.map(item => item.requestId), ["permission", "revision"]);
  await emitInteraction({ ...request, projectId: null, processed: true });
  assert.deepEqual(view.result.current.requests.map(item => item.requestId), ["revision"]);
  await emitInteraction({ ...revisionRequest, processed: true });
  await view.act(() => {});
  await emitSnapshot([{ ...revisionRequest, processed: true }]);
  assert.deepEqual(view.result.current.requests.map(item => [item.requestId, item.processed]), [["revision", true]]);
});

test("Definition 事件通过快照补齐内容并保留资格顺序", async () => {
  const project = createProjectStore("A");
  const change = await reader(project, { sessionId: undefined, changeId: "change" });
  await emitSnapshot([revisionRequest]);
  const before = reads;
  await emitInteraction({ ...revisionRequest, definitionProposal: null });
  await change.act(() => {});
  assert.equal(reads - before, 1, "Definition 事件不直接用缺少提案内容的事件覆盖");
  await emitSnapshot([{ ...revisionRequest, definitionProposal: { ...revisionRequest.definitionProposal!, observedChangeRevision: 4, actionable: false, unavailableReason: "expired" } }]);
  assert.equal(change.result.current.requests[0]?.definitionProposal?.actionable, false);
  await emitSnapshot([revisionRequest]);
  assert.equal(change.result.current.requests[0]?.definitionProposal?.unavailableReason, "expired", "较新资格不被旧资格回退");
});

test("快照失败保留已有事实与原错误，下一次合法快照清除错误", async () => {
  const project = createProjectStore("A");
  const readError = new AppResponseError({ code: 50501, data: null, message: "interaction read failed" });
  const view = await reader(project);
  await emitSnapshot([request]);
  failure = readError;
  await refreshSessionRealtime(project, active.scope);
  assert.equal(view.result.current.error, readError);
  failure = undefined;
  assert.equal(view.result.current.requests[0]?.revision, 1, "失败不丢弃已有事实");
  await emitSnapshot([{ ...request, revision: 2 }]);
  assert.equal(view.result.current.error, null);
  assert.equal(view.result.current.requests[0]?.revision, 2);
});

test("确认成功记录已保存回答并保留处理结果，失败保留原错误且不重放", async () => {
  const project = createProjectStore("A");
  const response = deferred<unknown>();
  let writes = 0;
  ipc.respondWith(command => {
    assert.equal(command, "process_session_interaction");
    writes++;
    return response.promise;
  });
  const view = await reader(project);
  await emitSnapshot([request]);
  const answer = { outcome: "selected", optionId: "allow" } as const;
  const pending = view.result.current.respond(request, answer);
  await view.act(() => {});
  response.resolve({ processed: true, sourceSessionId: "child", event, continuation: null });
  await pending;
  assert.equal(writes, 1);
  assert.deepEqual(view.result.current.saved(request.requestId), answer);
  assert.equal(view.result.current.requests[0]?.processed, true);

  const failed = createProjectStore("B");
  const failure = new AppResponseError({ code: 50502, data: null, message: "confirmation failed" });
  ipc.respondWith(() => { throw failure; });
  const failedView = await reader(failed);
  await emitSnapshot([{ ...request, projectId: "B" }]);
  await expect(failedView.result.current.respond({ ...request, projectId: "B" }, answer)).rejects.toBe(failure);
  assert.equal(failedView.result.current.failure(request.requestId), failure);
  assert.equal(failedView.result.current.requests[0]?.processed, false);
});

test("同一范围的两个入口共享监听与一次回答", async () => {
  const project = createProjectStore("A");
  let writes = 0;
  ipc.respondWith(() => { writes++; return { processed: true, sourceSessionId: "child", event, continuation: null }; });
  const first = await reader(project), second = await reader(project);
  await emitSnapshot([request]);
  const answer = { outcome: "selected", optionId: "allow" } as const;
  await Promise.all([first.result.current.respond(request, answer), second.result.current.respond(request, answer)]);
  assert.equal(writes, 1);
  await first.unmount();
  assert.deepEqual(second.result.current.requests.map(item => item.requestId), [request.requestId], "先释放的入口不得删除另一入口的共享交互");
  assert.equal(second.result.current.loaded, true);
  await second.unmount();
  assert.deepEqual(project.store.getState().sessions.interactionQueries, {});
  assert.deepEqual(project.store.getState().sessions.interactions, {});
});


test("保存回执直接提供同一交互结果正文，不等待后续快照", async () => {
  const project = createProjectStore("A");
  const question: AgentInteractionRequest = { ...request, requestId: "saved-question", payload: { kind: "questions", arguments: { questions: [{ id: "q", header: "Q", question: "问题", options: [] }] } } };
  const saved: SessionEvent = { eventId: `user-input:${question.requestId}`, sequence: 1, kind: "systemNotice", source: "sdable", content: "问题回答",
    parts: [{ id: "saved-answer", kind: "text", text: "问题\n原样答案", arguments: JSON.stringify({ assistantEventId: "assistant", afterPartId: "tool", questionAnswers: [{ question: "问题", answer: "原样答案" }] }), argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete", toolName: null }] };
  ipc.respondWith(() => ({ processed: true, sourceSessionId: question.sessionId, event: saved, continuation: null }));
  const view = await reader(project); await emitSnapshot([question]);
  await view.result.current.respond(question, { cancelled: false, answers: { q: { answers: ["原样答案"] } } });
  assert.equal(view.result.current.requests[0]?.historyText, saved.parts[0]?.text);
  assert.equal(view.result.current.requests[0]?.processed, true);
});

test("原生临时表单回答关闭同一请求，不发布正文或进入持久处理", async () => {
  const project = createProjectStore("A");
  const recorded = vi.fn();
  const native: AgentInteractionRequest = { ...request, requestId: "native-form", projectId: null,
    payload: { kind: "form", arguments: { message: "输入名称", requestedSchema: { type: "object", properties: { name: { type: "string", title: "名称" } }, required: ["name"] } } } };
  const commands: string[] = [];
  ipc.respondWith((command, args) => {
    commands.push(command);
    assert.equal(command, "respond_agent_interaction");
    assert.ok(args && "requestId" in args);
    assert.equal(args.requestId, native.requestId);
    return null;
  });
  const view = await reader(project, { onResponseRecorded: recorded });
  await emitSnapshot([native]);
  await view.result.current.respond(native, { action: "accept", content: { name: "输入" } });
  assert.deepEqual(commands, ["respond_agent_interaction"]);
  assert.equal(recorded.mock.calls.length, 0);
  assert.deepEqual(view.result.current.requests, []);
  await emitInteraction(native);
  assert.deepEqual(view.result.current.requests, [], "迟到的原生投影不复活已结算表单");
});
