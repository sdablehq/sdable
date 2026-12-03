import { assert, expect } from "vitest";
import { test, vi } from "vitest";
import { mockIPC } from "@tauri-apps/api/mocks";
import { historyIdentity, publishHistory, updateSessionData } from "../../state/project/sessionState";
import type { AgentTurnResult } from "../../types/session";
import { harness, response, selection, transcript } from "./useProjectEntrySessionActions.fixtures.test";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";


function setup() {
  const h = harness();
  const session = { ...response("source").session, subject: null };
  h.model.selectedChatSession = session;
  h.selectedSession.current = session.id;
  const refresh = vi.fn(async () => null);
  h.model.refreshDefinitionMaterials = refresh;
  return { ...h, session, refresh };
}

test("精确 A/B 方案修改不等待来源活动 Turn，各自请求不合并来源旧 transcript", async () => {
  const h = setup();
  const active = { streamSessionId: h.session.id, sessionId: h.session.id, requestedTurnId: "turn:B-running", startedAtMs: 1 };
  updateSessionData(h.projectScope, state => ({ ...state, activeTurns: { [h.session.id]: active } }));
  publishHistory(h.projectScope, historyIdentity(h.session), current => ({ ...current,
    events: [{ kind: "assistantMessage", eventId: "source-live", content: "B 仍在运行", sequence: 1, parts: [] }] }));
  const history = h.projectScope.store.getState().sessions.histories[historyIdentity(h.session)];
  const requests: { args: Record<string, unknown>; resolve: (result: AgentTurnResult) => void }[] = [];
  mockIPC((command, payload) => {
    assert.equal(command, "send_agent_message", "方案修改不入普通队列，也不通过来源 Turn 列表核对");
    return new Promise<AgentTurnResult>(resolve => requests.push({ args: payload as Record<string, unknown>, resolve }));
  });
  const a = (await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:A", "修改 A", selection, false);
  const b = (await h.render()).submitPlanConfirmation("plan:B", "proposal:B", "fingerprint:B", "修改 B", selection, false);
  void a.catch(() => {}); void b.catch(() => {});
  await h.act(() => {});
  assert.equal(requests.length, 2);
  assert.deepEqual(requests.map(r => r.args.definitionTarget), [
    { planId: "plan:A", proposalEventId: "proposal:A", fingerprint: "fingerprint:A" },
    { planId: "plan:B", proposalEventId: "proposal:B", fingerprint: "fingerprint:B" },
  ]);
  assert.notEqual(requests[0]!.args.turnId, requests[1]!.args.turnId);
  assert.equal(h.projectScope.store.getState().sessions.definitionOperations[`${h.session.id}:proposal:A`]!.busy, true);
  assert.equal(h.projectScope.store.getState().sessions.definitionOperations[`${h.session.id}:proposal:B`]!.busy, true);
  const receipt = { ...response("source"), session: h.session, transcript: { ...transcript,
    messages: [{ kind: "assistantMessage" as const, eventId: "old-source", content: "来源旧结果不可合并", sequence: 2, parts: [] }] } };
  requests[0]!.resolve(receipt);
  await a;
  assert.equal(h.projectScope.store.getState().sessions.definitionOperations[`${h.session.id}:proposal:B`]!.busy, true);
  requests[1]!.resolve(receipt);
  await b;
  assert.deepEqual(h.projectScope.store.getState().sessions.activeTurns, { [h.session.id]: active });
  assert.equal(h.projectScope.store.getState().sessions.histories[historyIdentity(h.session)], history);
  assert.equal(h.refresh.mock.calls.length, 2);
  assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
});

for (const failure of ["transport", "host-unconfirmed"] as const) {
  test(`${failure} 未知结果重试沿原请求和精确输入重放，后来修改不创建替代请求`, async () => {
    const h = setup();
    const requests: Record<string, unknown>[] = [];
    let admitted = false;
    mockIPC((command, payload) => {
      assert.equal(command, "send_agent_message", "恢复不以不存在的 source Turn 判断接纳");
      requests.push(payload as Record<string, unknown>);
      if (admitted) return { ...response("source"), session: h.session };
      if (failure === "transport") throw new Error("原请求响应丢失");
      return { code: 90801, message: "Host outcome unknown", data: { context: { executionOutcome: "unconfirmed" } } };
    });
    await expect((await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:A", "原修改", selection, false, "exact:A")).rejects.toThrow();
    const key = `project:${h.session.id}:proposal:A`;
    const request = h.projectScope.store.getState().sessions.adjustments[key]!;
    assert.ok(request);
    assert.equal(request.content, "原修改");
    assert.equal(h.projectScope.canRelease(), false);
    h.model.locale = "en-US";
    h.workspace.editComposerPermission("project", h.session.id, "fullAccess");
    h.model.agentMetadata.initializationStates = { codex: "failed" };
    admitted = true;
    await expect((await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:new", "后来草稿", { ...selection, model: "later-model" }, false, "exact:new")).rejects.toThrow(/后来编辑的草稿仍保留/);
    assert.equal(requests.length, 2);
    assert.deepEqual(requests[1], requests[0], "Host 以相同 requestId、正文、选项及精确 target 核对原请求");
    assert.equal(requests[1]!.turnId, request.turnId);
    assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
    assert.equal(h.projectScope.canRelease(), true);
  });
}

test("未知原请求遇到退出拒绝仍保持原身份，恢复后同内容重试只核对原请求", async () => {
  const h = setup();
  const requests: Record<string, unknown>[] = [];
  mockIPC((command, payload) => {
    assert.equal(command, "send_agent_message");
    requests.push(payload as Record<string, unknown>);
    if (requests.length === 1) throw new Error("响应丢失");
    if (requests.length === 2) return { kind: "notAdmitted", reason: "applicationClosing" };
    return { ...response("source"), session: h.session };
  });
  const send = async () => (await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:A", "原修改", selection, false);
  await expect(send()).rejects.toThrow();
  const before = h.projectScope.store.getState().sessions.adjustments;
  await expect(send()).rejects.toThrow();
  assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, before);
  assert.equal(h.projectScope.canRelease(), false);
  await send();
  assert.equal(requests.length, 3);
  assert.deepEqual(requests[1], requests[0]);
  assert.deepEqual(requests[2], requests[0]);
  assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
});

test("已知 Host 拒绝保留结构化原错且不查询 Turn；下一次显式发送可使用新请求", async () => {
  const h = setup();
  const source = { code: 30003, message: "精确目标已变化", data: { errorId: "plan-refusal", module: "plan", scenario: "target" } };
  const requests: Record<string, unknown>[] = [];
  mockIPC((command, payload) => {
    assert.equal(command, "send_agent_message");
    requests.push(payload as Record<string, unknown>);
    return requests.length === 1 ? source : { ...response("source"), session: h.session };
  });
  let refused: unknown;
  try { await (await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:A", "原修改", selection, false); }
  catch (error) { refused = error; }
  const { errorPresentation } = await import("../../lib/errors");
  assert.equal(errorPresentation(refused, "失败", "zh-CN").errorId, "plan-refusal");
  assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
  await (await h.render()).submitPlanConfirmation("plan:A", "proposal:A", "fingerprint:A", "修正修改", selection, false);
  assert.equal(requests.length, 2);
  assert.notEqual(requests[1]!.turnId, requests[0]!.turnId);
});

test("没有 definitionTarget 的普通卡片发送保留来源忙碌拒绝", async () => {
  const h = setup();
  updateSessionData(h.projectScope, state => ({ ...state, activeTurns: { [h.session.id]: {
    streamSessionId: h.session.id, sessionId: h.session.id, startedAtMs: 1,
  } } }));
  mockIPC(command => assert.fail(`不应调用 ${command}`));
  assert.equal((await (await h.render()).submitAgentMessage("普通卡片", [], selection, true)).kind, "admission-failed");
});

test("方案发送失败从真实命令边界经操作存储到共享展示保留原诊断，显式重试可成功", async () => {
  const { errorPresentation } = await import("../../lib/errors");
  const h = harness();
  h.model.selectedChatSession = agentSessionFixture({ id: "target", projectId: "project", adapter: "codex", status: "connected" });
  const source = { code: 30003, message: "Node probe failed", data: { errorId: "node-probe-original", module: "node-runtime", scenario: "probe",
    context: { stage: "spawn", osError: "permission denied", stderr: "probe denied" } } };
  let failed = true, sends = 0, latestReads = 0, governanceReads = 0;
  h.selectedSession.current = "target";
  h.model.refreshDefinitionMaterials = async () => { governanceReads++; return null; };
  mockIPC(command => {
    if (command === "list_agent_events") { latestReads++; throw new Error("Unexpected prose read"); }
    if (command === "send_agent_message") { sends++; return failed ? source : response("A"); }
    if (command === "list_agent_turns") return [];
    throw new Error(`Unexpected ${command}`);
  });
  let thrown: unknown;
  try { await (await h.render()).submitPlanConfirmation("plan", "proposal", "fingerprint", "保留修改草稿", selection, false); }
  catch (error) { thrown = error; }
  assert.ok(thrown);
  assert.equal(latestReads, 0, "命令失败不得重新读取正文最新页");
  assert.equal(governanceReads, 1, "命令失败沿专用治理路径回读");
  assert.equal(h.projectScope.store.getState().sessions.definitionOperations["target:proposal"]!.error, thrown);
  const presentation = errorPresentation(thrown, "未知错误", "zh-CN");
  assert.equal(presentation.code, source.code);
  assert.equal(presentation.errorId, source.data.errorId);
  assert.equal(presentation.module, source.data.module);
  assert.equal(presentation.scenario, source.data.scenario);
  assert.deepEqual(JSON.parse(presentation.diagnosticData).context, source.data.context);
  assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
  failed = false;
  await (await h.render()).submitPlanConfirmation("plan", "proposal", "fingerprint", "保留修改草稿", selection, false);
  assert.equal(sends, 2);
  assert.equal(h.projectScope.store.getState().sessions.definitionOperations["target:proposal"]!.error, null);
});
