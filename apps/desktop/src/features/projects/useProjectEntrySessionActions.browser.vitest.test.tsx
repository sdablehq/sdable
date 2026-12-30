import { planRecord } from "../chat/definitionPlanTestFixtures.ts";
import { assert } from "vitest";
import { test } from "vitest";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { errorPresentation } from "../../lib/errors";
import { errorReporter } from "../../lib/errorReporting";
import { publishEstablishedSession } from "../../state/project/projectStore";
import { publishHistory, historyIdentity, createHistorySnapshot, publishDraftSubmission, updateSessionData } from "../../state/project/sessionState";
import { retainHistoryWindow } from "../../state/project/historyRetention";
import { completeQueueDraftRecovery, observeSessionQueueBodies } from "../../state/project/sessionQueue";
import { shouldRestoreComposerDraft } from "../chat/composerSubmission";
import { completeDraftInputRecovery } from "./draftInputHandoff";
import { subscribeProjectDiscussionRailOrder } from "./projectDiscussionRailOrder";
import { restoreChatRailLayout } from "./sessionRailPresentation";
import { agentSessionFixture, agentTurnFixture, changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { IntentProjection } from "../../types/agentIntent";
import type { AgentTurnResult } from "../../types/session";
import { harness, response, selection, intent, transcript } from "./useProjectEntrySessionActions.fixtures.test";

test.each([null, { kind: "change" as const, changeId: "A" }])("首条入队回执没有Turn也完成Session绑定且不重发：%j", async subject => {
  const h = harness(), reports: unknown[] = [];
  const receipt: Pick<AgentTurnResult, "session" | "eventCount"> = {
    session: { ...response("A").session, subject }, eventCount: 1,
  };
  let sends = 0;
  mockIPC(command => {
    if (command === "start_and_send_agent_message") { sends++; return { code: 0, message: "", data: receipt }; }
    throw new Error(`Unexpected recovery after accepted receipt: ${command}`);
  });
  const stop = errorReporter.subscribe(report => reports.push(report));
  reports.length = 0;
  try {
    const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject,
      trigger: subject ? "changeNewSession" : "changesNewSession" })!;
    const result = await (await h.render()).submitPendingAgentMessage("first message", [], selection, draft);
    assert.deepEqual(reports, [], "queue acceptance must not become an observation failure");
    assert.equal(result.kind, "accepted");
    const state = h.projectScope.store.getState().sessions;
    assert.equal(state.draftSubmissions[draft.instanceId]?.phase, "settled");
    assert.equal(state.draftSubmissions[draft.instanceId]?.session?.id, receipt.session.id);
    assert.deepEqual(state.activeTurns, {});
    assert.equal(h.activeDraft.current, null);
    assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "established", sessionId: receipt.session.id });
    assert.deepEqual(h.errors.filter(Boolean), []);
    assert.equal((await (await h.render()).submitPendingAgentMessage("first message", [], selection, draft)).kind, "accepted");
    assert.equal(sends, 1);
  } finally { stop(); }
});

test.each(["established", "rejected"])("设置讨论首轮停止跟随原请求的建立事件，拒绝后不影响重试 %s", async mode => {
  const h = harness(), stops: unknown[] = [];
  const session = { ...response("settings").session, sessionSpace: "settings" as const, subject: null };
  let settle!: (value: unknown) => void, answer!: (value: boolean) => void, acceptRetry!: (value: unknown) => void;
  const first = new Promise(resolve => { settle = resolve; });
  const retry = new Promise(resolve => { acceptRetry = resolve; });
  const stopResult = new Promise<boolean>(resolve => { answer = resolve; });
  const receipt = { code: 0, message: "", data: { session, eventCount: 1 } };
  let sends = 0;
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") return ++sends === 1 ? first : retry;
    if (command === "cancel_agent_turn") { stops.push(payload); return stops.length === 1 ? stopResult : true; }
    throw new Error(`Unexpected ${command}`);
  });
  const actions = await h.render();
  const draft = actions.openPendingSession({ sessionSpace: "settings", subject: null, trigger: "settingsNewSession", adapter: "codex" })!;
  const submit = () => actions.submitPendingAgentMessage("立即停止", [], selection, draft);
  const sent = submit();
  await h.act(() => {});
  const request = h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]!;
  const target = { projectId: "project", targetTurnId: request.turnId };
  const stopped = actions.stopCurrentAgentTurn();
  await h.act(() => {});
  assert.deepEqual(stops, [{ ...target, sessionId: request.turnId }]);
  if (mode === "established") {
    answer(false);
    publishDraftSubmission(h.projectScope, { ...request, session });
    await stopped;
    assert.deepEqual(stops[1], { ...target, sessionId: session.id });
    updateSessionData(h.projectScope, state => ({ ...state, activeTurns: {
      [request.turnId]: { ...state.activeTurns[request.turnId]!, sessionId: session.id },
    } }));
    h.workspace.selectChat("project", { kind: "established", sessionId: session.id });
    Object.assign(h.model, { selectedChatSession: session, sessionHasActiveTurn: (id: string) => id === session.id });
    await (await h.render()).stopCurrentAgentTurn();
    assert.deepEqual(stops[2], { sessionId: session.id }, "已建立会话保留整个会话及其子会话的停止语义");
    settle(receipt);
    await sent;
    assert.lengthOf(stops, 3);
  } else {
    settle({ kind: "notAdmitted", reason: "applicationClosing" });
    assert.equal((await sent).kind, "admission-failed");
    const retried = submit();
    await h.act(() => {});
    assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]?.turnId, request.turnId);
    await actions.stopCurrentAgentTurn();
    assert.deepEqual(stops[1], { ...target, sessionId: request.turnId }, "重试复用身份也必须独立发出停止");
    acceptRetry(receipt);
    assert.equal((await retried).kind, "accepted");
    answer(false);
    await stopped;
    assert.lengthOf(stops, 2, "首次停止的迟到响应不得补发到重试产生的会话");
  }
});

test("总体新会话只在真实启动时前移，最终发送返回不覆盖后启动会话", async () => {
  const h = harness();
  const a = { ...response("A"), session: { ...response("A").session, subject: null } };
  const b = { ...response("B").session, subject: null };
  publishEstablishedSession(h.projectScope, b, 1);
  restoreChatRailLayout(h.workspace, "project");
  h.workspace.orderRailSessions("project", { project: [b.id] });
  const requests: { resolve: (value: AgentTurnResult) => void }[] = [];
  mockIPC(command => {
    if (command === "start_and_send_agent_message") return new Promise<AgentTurnResult>(resolve => requests.push({ resolve }));
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  const stop = subscribeProjectDiscussionRailOrder(h.workspace, error => { throw error; });
  const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
  const pending = (await h.render()).submitPendingAgentMessage("first message", [], selection, draft);
  await h.act(() => {});
  assert.equal(requests.length, 1);
  assert.deepEqual(h.workspace.read("project").chatRailSessionOrder.project, [b.id]);
  await emit("sdable-agent-turn-started", { sessionId: a.session.id, streamSessionId: "draft-stream", startedAtMs: 100, session: a.session });
  publishEstablishedSession(h.projectScope, a.session, 1);
  assert.deepEqual(h.workspace.read("project").chatRailSessionOrder.project, [a.session.id, b.id]);
  await emit("sdable-agent-turn-started", { sessionId: b.id, streamSessionId: b.id, startedAtMs: 101, session: b });
  requests[0]!.resolve(a);
  await pending;
  assert.deepEqual(h.workspace.read("project").chatRailSessionOrder.project, [b.id, a.session.id]);
  stop();
});

test("首条明确未接纳后相同输入重试复用身份和原配置，修改输入使用新身份", async () => {
  const h = harness(), ids: string[] = [], payloads: Record<string, unknown>[] = [];
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") {
      ids.push(String((payload as Record<string, unknown>).turnId));
      payloads.push(payload as Record<string, unknown>);
      throw { code: 1, message: "rejected", data: null };
    }
    if (command === "list_agent_sessions") return [];
    throw new Error(`Unexpected ${command}`);
  });
  const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
  await (await h.render()).submitPendingAgentMessage("same", [], selection, draft);
  Object.assign(h.model.intentState, { projection: { ...intent, resolutions: { draft: { selection: { ...selection, agent: "cursor", model: "new-model" } } } } });
  await (await h.render()).submitPendingAgentMessage("same", [], selection, draft);
  Object.assign(h.model.intentState, { projection: intent });
  await (await h.render()).submitPendingAgentMessage("changed", [], selection, draft);
  assert.equal(ids.length, 3);
  assert.equal(ids[0], ids[1]);
  assert.equal(payloads[0]?.adapter, payloads[1]?.adapter);
  assert.equal(payloads[0]?.model, payloads[1]?.model);
  assert.notEqual(ids[1], ids[2]);
});

test("首条真实未接纳保留正文和附件，只有原Composer恢复完成才清理对应反馈", async () => {
  const h = harness();
  mockIPC(command => {
    assert.equal(command, "start_and_send_agent_message");
    return { kind: "notAdmitted", reason: "applicationClosing" };
  });
  const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
  const result = await (await h.render()).submitPendingAgentMessage("原始失败输入", ["image"], selection, draft);
  assert.equal(result.kind, "admission-failed");
  const history = () => h.projectScope.store.getState().sessions.histories[`draft:${draft.instanceId}`]!;
  const request = h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]!;
  assert.deepEqual(result.draftSubmission, { draftId: draft.instanceId, turnId: request.turnId });
  assert.equal(history().events[0]!.eventId, `user:${request.turnId}`);
  assert.equal(history().events[0]!.content, "原始失败输入");
  assert.deepEqual(history().events[0]!.images, ["image"]);
  const snapshot = { composerIdentity: draft.instanceId, draft: "原始失败输入", draftRevision: 1, composerRevision: 1 };
  assert.equal(shouldRestoreComposerDraft(result, snapshot, { ...snapshot, draft: "较新草稿", hasAttachments: false }), false);
  completeDraftInputRecovery(h.projectScope, draft.instanceId, "other-turn");
  assert.equal(history().events.length, 1, "其它提交的恢复不能清理原失败输入");
  assert.equal(shouldRestoreComposerDraft(result, snapshot, { ...snapshot, draft: "", hasAttachments: false }), true);
  completeDraftInputRecovery(h.projectScope, result.draftSubmission!.draftId, result.draftSubmission!.turnId);
  assert.equal(history().events.length, 0);
  assert.equal(request.result?.kind, "admission-failed", "恢复草稿不改写未接纳事实");
});

test("完善入口恢复带调整方向的完整输入后沿同一Draft恢复边界清理失败反馈", async () => {
  const h = harness();
  const requests: Record<string, unknown>[] = [];
  mockIPC((command, args) => {
    assert.equal(command, "start_and_send_agent_message");
    requests.push(args as Record<string, unknown>);
    return { kind: "notAdmitted", reason: "applicationClosing" };
  });
  let restored = "";
  const direction = "先缩小范围\n补充取消场景";
  await (await h.render()).refineChangePlan(changeFixture({ id: "A", projectId: "project", stage: "Running",
    definitionDocuments: { proposal: "已有方案", design: "", tasks: "", specs: [] } }),
    (_key, content) => { restored = content; }, direction);
  const state = h.projectScope.store.getState().sessions;
  const draftId = state.refineDrafts.A!;
  assert.equal(restored, `${h.model.t.refinePlanInitialMessage}\n\n${h.model.t.refinePlanDirectionMessage(direction)}`);
  assert.equal(state.histories[`draft:${draftId}`]!.events.length, 0);
  assert.equal(state.draftSubmissions[draftId]!.result?.kind, "admission-failed");
  assert.equal(state.draftSubmissions[draftId]!.messageTitle, h.model.t.definitionAdjustMessageTitle);
  const request = state.draftSubmissions[draftId]!;
  assert.equal(request.humanInput?.text, direction);
  await (await h.render()).submitPendingAgentMessage(restored, [], request.selection, request.draft);
  assert.deepEqual(requests[1], requests[0], "原样重试复用 Turn 和精确输入");
  const editedDirection = "先验证取消，再扩大范围";
  const edited = restored.replace(direction, editedDirection);
  await (await h.render()).submitPendingAgentMessage(edited, [], request.selection, request.draft);
  assert.notEqual(requests[2]!.turnId, requests[0]!.turnId);
  assert.equal(requests[2]!.messageSource, "sdable");
  assert.equal(requests[2]!.messageTitle, h.model.t.definitionAdjustMessageTitle);
  assert.equal(requests[2]!.content, edited);
  assert.deepEqual(requests[2]!.messageHumanInput, { ...request.humanInput, text: editedDirection });
  const replacement = "仅保留取消场景";
  await (await h.render()).submitPendingAgentMessage(replacement, [], request.selection, request.draft);
  assert.equal(requests[3]!.messageTitle, h.model.t.definitionAdjustMessageTitle);
  assert.deepEqual(requests[3]!.messageHumanInput, { text: replacement, taskBytes: 0 });
});

test("生产完善入口同目标合流、独立目标可提交，迟到成功不覆盖后来选择", async () => {
  const h = harness();
  const requests: { args: Record<string, unknown>; resolve: (value: AgentTurnResult) => void }[] = [];
  mockIPC((command, payload) => {
    const args = payload as Record<string, unknown>;
    if (command === "start_and_send_agent_message") return new Promise<AgentTurnResult>(resolve => requests.push({ args, resolve }));
    throw new Error(`Unexpected ${command}`);
  });
  const existing = agentSessionFixture({ id: "unrelated", projectId: "project", adapter: "codex", status: "connected" });
  h.model.selectedChatSession = existing;
  h.model.sendingAgentMessage = true;
  h.activeDraft.current = "unrelated-stream";
  publishHistory(h.projectScope, historyIdentity(existing), current => ({ ...current, events: [{ eventId: "original", kind: "userMessage", sequence: 1, content: "existing history", parts: [] }] }));
  const actions = await h.render();
  const a = changeFixture({ id: "A", projectId: "project", stage: "Draft" });
  const b = changeFixture({ id: "B", projectId: "project", stage: "Draft" });
  const first = actions.refineChangePlan(a, () => {});
  await h.act(() => {});
  const repeated = actions.refineChangePlan(a, () => {});
  const second = actions.refineChangePlan(b, () => {});
  await h.act(() => {});
  assert.equal(requests.length, 2);
  const histories = h.projectScope.store.getState().sessions.histories;
  assert.equal(histories[historyIdentity(existing)]!.events[0]!.content, "existing history");
  const drafts = h.projectScope.store.getState().sessions.refineDrafts;
  assert.equal(histories[`draft:${drafts.A}`]!.events.length, 1);
  assert.equal(histories[`draft:${drafts.B}`]!.events.length, 1);
  assert.ok(requests.every(request => request.args.adapter === null && request.args.model === null), "Host resolves the registered draft route");
  assert.deepEqual(requests.map(request => request.args.subject), [{ kind: "change", changeId: "A" }, { kind: "change", changeId: "B" }]);
  assert.ok(requests.every(request => request.args.trigger === "refinePlan"));
  requests[0]!.resolve(response("A"));
  await first; await repeated;
  const selected = h.workspace.read("project").chatSurface;
  assert.equal(selected.kind, "draft");
  if (selected.kind === "draft") assert.deepEqual(selected.draft.subject, { kind: "change", changeId: "B" });
  requests[1]!.resolve(response("B")); await second;
  assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "established", sessionId: "session:B" });
  assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[h.projectScope.store.getState().sessions.refineDrafts.A!]!.session!.id, "session:A");
});

for (const [source, preference, target, expected, sourceAvailable] of [
  ["codex", "approveForMe", "cursor", "requestApproval", true],
  ["cursor", "requestApproval", "codex", "approveForMe", true],
  ["codex", "fullAccess", "cursor", "requestApproval", true],
  ["cursor", "requestApproval", "codex", "approveForMe", false],
] as const) {
  test(`完善权限属于目标Draft：${source}/${preference}/${sourceAvailable} → ${target}/${expected}`, async () => {
    const h = harness();
    const unrelated = agentSessionFixture({ id: "unrelated", projectId: "project", adapter: source, status: "connected" });
    h.model.selectedChatSession = unrelated;
    h.selectedSession.current = unrelated.id;
    h.workspace.selectChat("project", { kind: "established", sessionId: unrelated.id });
    h.workspace.editComposerPermission("project", unrelated.id, preference);
    if (!sourceAvailable) h.model.agentMetadata.permissionModes![source] = [];
    h.model.intentState.projection = { ...intent, resolutions: { draft: { selection: { ...selection, agent: target } } } } as unknown as IntentProjection;
    const requests: { args: Record<string, unknown>; resolve: (value: AgentTurnResult) => void }[] = [];
    mockIPC((command, payload) => {
      if (command === "start_and_send_agent_message") return new Promise<AgentTurnResult>(resolve => requests.push({ args: payload as Record<string, unknown>, resolve }));
      throw new Error(`Unexpected ${command}`);
    });
    const actions = await h.render();
    const a = changeFixture({ id: "A", projectId: "project", stage: "Draft" });
    const first = actions.refineChangePlan(a, () => {});
    await h.act(() => {});
    const repeated = actions.refineChangePlan(a, () => {});
    const second = actions.refineChangePlan({ ...a, id: "B" }, () => {});
    await h.act(() => {});
    assert.equal(requests.length, 2, "Unrelated permission support must not prevent independent target requests");
    assert.deepEqual(requests.map(({ args }) => args.permissionMode), [expected, expected]);
    assert.ok(requests.every(({ args }) => args.adapter === null && args.model === null && args.trigger === "refinePlan"));
    assert.deepEqual(requests.map(({ args }) => args.subject), [{ kind: "change", changeId: "A" }, { kind: "change", changeId: "B" }]);
    for (const id of ["A", "B"]) {
      const state = h.projectScope.store.getState().sessions;
      assert.equal(state.draftSubmissions[state.refineDrafts[id]!]!.permissionMode, expected);
    }
    requests[0]!.resolve({ ...response("A"), session: { ...response("A").session, adapter: target } });
    await first; await repeated;
    const current = h.workspace.read("project").chatSurface;
    assert.equal(current.kind, "draft");
    if (current.kind === "draft") assert.deepEqual(current.draft.subject, { kind: "change", changeId: "B" });
    requests[1]!.resolve({ ...response("B"), session: { ...response("B").session, adapter: target } });
    await second;
  });
}

test("目标Agent没有支持的权限时不借用当前讨论权限提交", async () => {
  const h = harness();
  h.model.intentState.projection = { ...intent, resolutions: { draft: { selection: { ...selection, agent: "cursor" } } } } as unknown as IntentProjection;
  h.model.agentMetadata.permissionModes!.cursor = [];
  let sends = 0;
  mockIPC(command => {
    if (command === "start_and_send_agent_message") { sends++; return response("A"); }
    throw new Error(`Unexpected ${command}`);
  });
  const drafts: string[] = [];
  await (await h.render()).refineChangePlan(changeFixture({ id: "A", projectId: "project", stage: "Draft" }), (_id, value) => drafts.push(value));
  assert.equal(sends, 0);
  assert.deepEqual(drafts, [h.model.t.refinePlanInitialMessage]);
});

test("首条消息读取自身Draft偏好，未知结果保留原权限和Turn", async () => {
  const h = harness();
  const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: { kind: "change", changeId: "A" }, trigger: "changeNewSession" })!;
  h.workspace.editComposerPermission("project", `draft:${draft.instanceId}`, "fullAccess");
  const requests: Record<string, unknown>[] = [];
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") { requests.push(payload as Record<string, unknown>); throw new Error("receipt lost"); }
    if (command === "list_agent_sessions") throw new Error("lookup unavailable");
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).submitPendingAgentMessage("own draft", [], selection, draft);
  const before = h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]!;
  assert.equal(before.phase, "unknown");
  assert.equal(before.permissionMode, "fullAccess");
  h.workspace.editComposerPermission("project", `draft:${draft.instanceId}`, "requestApproval");
  await (await h.render()).submitPendingAgentMessage("own draft", [], selection, draft);
  const after = h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]!;
  assert.equal(requests.length, 1);
  assert.equal(requests[0]!.permissionMode, "fullAccess");
  assert.equal(after.turnId, before.turnId);
  assert.equal(after.permissionMode, before.permissionMode);
});

for (const revisionDelta of [0, 1]) {
  test(`完善成功结算后再次显式点击创建新请求，保留进行中去重：revisionDelta=${revisionDelta}`, async () => {
    const h = harness();
    const requests: { args: Record<string, unknown>; resolve: (value: AgentTurnResult) => void }[] = [];
    mockIPC((command, payload) => {
      if (command === "start_and_send_agent_message") return new Promise<AgentTurnResult>(resolve =>
        requests.push({ args: payload as Record<string, unknown>, resolve }));
      throw new Error(`Unexpected ${command}`);
    });
    const a = changeFixture({ id: "A", projectId: "project", stage: "Draft" });
    const first = (await h.render()).refineChangePlan(a, () => {});
    await h.act(() => {});
    const firstDraft = h.projectScope.store.getState().sessions.refineDrafts.A!;
    const completed = response("A");
    requests[0]!.resolve({ ...completed, turn: { ...completed.turn, id: String(requests[0]!.args.turnId) } });
    await first;
    const original = h.projectScope.store.getState().sessions.draftSubmissions[firstDraft]!;
    assert.equal(original.phase, "settled");
    assert.equal(original.result?.kind, "accepted");
    assert.equal(requests.length, 1, "Completion must not automatically submit again");
    h.workspace.selectChat("project", { kind: "closed" });
    h.workspace.selectView("project", "detail");
    h.model.workspaceView = "detail";
    const current = { ...a, revision: a.revision + revisionDelta };
    const second = (await h.render()).refineChangePlan(current, () => {});
    await h.act(() => {});
    const repeated = (await h.render()).refineChangePlan(current, () => {});
    await h.act(() => {});
    assert.equal(requests.length, 2, "A new explicit request must be admitted once after successful completion");
    const secondDraft = h.projectScope.store.getState().sessions.refineDrafts.A!;
    assert.notEqual(secondDraft, firstDraft);
    assert.notEqual(requests[1]!.args.turnId, requests[0]!.args.turnId);
    assert.equal(h.workspace.read("project").chatSurface.kind, "draft");
    assert.equal(h.workspace.read("project").route.view, "chat");
    requests[1]!.resolve({ ...completed, turn: { ...completed.turn, id: String(requests[1]!.args.turnId) } });
    await second; await repeated;
    assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[firstDraft], original);
    assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[secondDraft]!.result?.kind, "accepted");
    assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "established", sessionId: completed.session.id });
  });
}

test("完善投递未知保留原Turn，仅核对事实，不重复默认提交", async () => {
  const h = harness();
  let sends = 0, readable = false;
  let originalTurn: string | undefined;
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") { sends++; originalTurn = String((payload as Record<string, unknown>).turnId); throw new Error("transport lost"); }
    if (command === "list_agent_sessions") {
      if (!readable) throw new Error("lookup unavailable");
      return [response("A").session];
    }
    if (command === "list_agent_turns") return [{ id: originalTurn }];
    throw new Error(`Unexpected ${command}`);
  });
  const a = changeFixture({ id: "A", projectId: "project", stage: "Draft" });
  await (await h.render()).refineChangePlan(a, () => { throw new Error("unknown cannot restore default input"); });
  const draftId = h.projectScope.store.getState().sessions.refineDrafts.A!;
  assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[draftId]!.phase, "unknown");
  assert.equal(h.projectScope.canRelease(), false);
  await (await h.render()).refineChangePlan(a, () => {});
  assert.equal(sends, 1);
  readable = true;
  await (await h.render()).refineChangePlan(a, () => {});
  const request = h.projectScope.store.getState().sessions.draftSubmissions[draftId]!;
  assert.equal(request.turnId, originalTurn);
  assert.equal(request.result?.kind, "execution-failed");
  assert.equal(request.phase, "settled");
  assert.equal(sends, 1);
  assert.equal(h.projectScope.canRelease(), true);
  await (await h.render()).refineChangePlan(a, () => { throw new Error("An admitted failure cannot restore default input"); });
  assert.equal(sends, 1, "Resolving unknown admission must not turn the original request into a new default submission");
});

test("A请求切至其它Project后，失败仅结算A且不写当前输入错误", async () => {
  const h = harness();
  let reject!: (reason: unknown) => void;
  mockIPC(command => {
    if (command === "start_and_send_agent_message") return new Promise((_resolve, fail) => { reject = fail; });
    if (command === "list_agent_sessions") return [];
    throw new Error(`Unexpected ${command}`);
  });
  const pending = (await h.render()).refineChangePlan(changeFixture({ id: "A", projectId: "project", stage: "Draft" }), () => {});
  await h.act(() => {});
  h.currentProject.current = "other-project";
  h.workspace.selectProject("other-project");
  h.workspace.selectChat("project", { kind: "closed" });
  const errorsBefore = h.errors.length, updatesBefore = h.updates.length;
  reject({ code: 1, message: "rejected", data: null }); await pending;
  assert.equal(h.errors.length, errorsBefore);
  assert.equal(h.updates.length, updatesBefore);
  assert.equal(h.workspace.store.getState().selectedProjectId, "other-project");
  const state = h.projectScope.store.getState().sessions;
  assert.equal(state.draftSubmissions[state.refineDrafts.A!]!.result?.kind, "admission-failed");
});

test("Host90801未确认结果即使暂未查到Turn也保留原请求且不重新完善", async () => {
  const h = harness();
  let sends = 0, originalTurn = "", admitted = false;
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") {
      sends++; originalTurn = String((payload as Record<string, unknown>).turnId);
      return { code: 90801, message: "Host task panicked", data: { context: { executionOutcome: "unconfirmed" } } };
    }
    if (command === "list_agent_sessions") return admitted ? [response("A").session] : [];
    if (command === "list_agent_turns") return [{ id: originalTurn }];
    throw new Error(`Unexpected ${command}`);
  });
  const a = changeFixture({ id: "A", projectId: "project", stage: "Draft" });
  await (await h.render()).refineChangePlan(a, () => { throw new Error("unknown cannot restore input"); });
  await (await h.render()).refineChangePlan(a, () => { throw new Error("unknown cannot restore input"); });
  assert.equal(sends, 1);
  const id = h.projectScope.store.getState().sessions.refineDrafts.A!;
  assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[id]!.phase, "unknown");
  assert.equal(h.projectScope.canRelease(), false);
  admitted = true;
  await (await h.render()).refineChangePlan(a, () => {});
  assert.equal(sends, 1);
  assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[id]!.turnId, originalTurn);
  assert.equal(h.projectScope.store.getState().sessions.draftSubmissions[id]!.phase, "settled");
  assert.equal(h.projectScope.canRelease(), true);
});

test("首条已入队但回执丢失时只读队列确认，不重发", async () => {
  const h = harness(), ids: string[] = [];
  let visible = false;
  mockIPC((command, payload) => {
    if (command === "start_and_send_agent_message") {
      ids.push(String((payload as Record<string, unknown>).turnId));
      return { code: 90801, message: "response lost", data: { context: { executionOutcome: "unconfirmed" } } };
    }
    if (command === "list_agent_sessions") return visible ? [response("A").session] : [];
    if (command === "list_agent_turns") return [];
    if (command === "list_session_messages") return { paused: false, error: null, messages: [{ turnId: ids[0], revision: 0, state: "pending", input: { content: "first", images: [], model: "draft-model", reasoningEffort: "high", serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" } }] };
    throw new Error(`Unexpected ${command}`);
  });
  const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
  await (await h.render()).submitPendingAgentMessage("first", [], selection, draft);
  visible = true;
  const result = await (await h.render()).submitPendingAgentMessage("first", [], selection, draft);
  assert.equal(result.kind, "accepted");
  assert.equal(ids.length, 1);
});

for (const queueInitiallyReadable of [true, false]) {
  test(`首条持久入队后普通回执读取错误按队列事实对账：initiallyReadable=${queueInitiallyReadable}`, async () => {
    const h = harness();
    const source = { code: 30003, message: "history count read failed", data: { errorId: "receipt-read-failed", module: "sessions", scenario: "read" } };
    let sends = 0, turnId = "", readable = queueInitiallyReadable;
    mockIPC((command, payload) => {
      if (command === "start_and_send_agent_message") {
        sends++; turnId = String((payload as Record<string, unknown>).turnId);
        return source;
      }
      if (command === "list_agent_sessions") return [response("A").session, response("unrelated").session];
      if (command === "list_agent_turns") {
        if ((payload as Record<string, unknown>).sessionId === "session:unrelated") throw new Error("unrelated read failed");
        return [];
      }
      if (command === "list_session_messages") {
        if (!readable) throw new Error("queue read failed");
        return { paused: false, error: null, messages: (payload as Record<string, unknown>).sessionId === "session:A" ? [{ turnId, state: "pending" }] : [] };
      }
      throw new Error(`Unexpected ${command}`);
    });
    const draft = (await h.render()).openPendingSession({ sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
    const first = await (await h.render()).submitPendingAgentMessage("durable input", ["attachment"], selection, draft);
    const stored = () => h.projectScope.store.getState().sessions.draftSubmissions[draft.instanceId]!;
    const composer = { composerIdentity: draft.instanceId, draft: "durable input", draftRevision: 1, composerRevision: 1 };
    assert.equal(first.kind, queueInitiallyReadable ? "accepted" : "execution-failed");
    assert.equal(shouldRestoreComposerDraft(first, composer, { ...composer, draft: "", hasAttachments: false }), false);
    if (!queueInitiallyReadable) {
      assert.equal(stored().phase, "unknown");
      assert.equal(errorPresentation(stored().error, "unknown", "zh-CN").errorId, source.data.errorId);
      assert.equal(h.projectScope.store.getState().sessions.histories[`draft:${draft.instanceId}`]!.events[0]!.content, "durable input");
      assert.equal((await (await h.render()).submitPendingAgentMessage("durable input", ["attachment"], selection, draft)).kind, "execution-failed");
      assert.equal(stored().phase, "unknown");
      readable = true;
      h.model.refreshDefinitionMaterials = async () => { throw new Error("governance read failed after admission"); };
    }
    assert.equal((await (await h.render()).submitPendingAgentMessage("durable input", ["attachment"], selection, draft)).kind, "accepted");
    assert.equal(stored().turnId, turnId);
    assert.equal(stored().phase, "settled");
    assert.equal(stored().session?.id, "session:A");
    assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "established", sessionId: "session:A" });
    assert.equal((await (await h.render()).submitPendingAgentMessage("edited input", [], selection, draft)).kind, "accepted");
    assert.equal(sends, 1, "Known acceptance and read failures must never send a replacement request");
  });
}

test("打开新Draft只改变选择，不通过旧页面setter清除共享Session历史", async () => {
  const h = harness();
  const original = agentSessionFixture({ id: "original", projectId: "project", adapter: "codex", status: "connected" });
  h.model.selectedChatSession = original;
  h.selectedSession.current = original.id;
  h.model.setChatEvents = () => assert.fail("Navigation must not write the previous transcript");
  publishHistory(h.projectScope, historyIdentity(original), current => ({ ...current,
    events: [{ eventId: "saved", sequence: 1, kind: "assistantMessage", content: "Shared original", parts: [] }],
  }));
  const before = h.projectScope.store.getState().sessions.histories[historyIdentity(original)];
  (await h.render()).openNewSession();
  assert.equal(h.workspace.read("project").chatSurface.kind, "draft");
  assert.equal(h.projectScope.store.getState().sessions.histories[historyIdentity(original)], before);
});

test("中断编辑直接写原Session；切换B后A的回执不替换B历史", async () => {
  const h = harness();
  const a = agentSessionFixture({ id: "A", projectId: "project", adapter: "codex", status: "connected" });
  const b = { ...a, id: "B" };
  h.model.selectedChatSession = a; h.selectedSession.current = a.id;
  h.model.agentMetadata.durableCorrection = { codex: true };
  h.model.setChatEvents = () => assert.fail("Editing must publish to its captured Session");
  const message = (id: string, content: string, kind: "userMessage" | "assistantMessage", sequence: number) => ({ eventId: id, content, kind, sequence, parts: [] });
  publishHistory(h.projectScope, historyIdentity(a), current => ({ ...current, events: [message("input", "original", "userMessage", 1), message("answer", "interrupted", "assistantMessage", 2)] }));
  publishHistory(h.projectScope, historyIdentity(b), current => ({ ...current, events: [message("B-answer", "keep B", "assistantMessage", 1)] }));
  let resolve!: (value: unknown) => void;
  mockIPC((command, args) => {
    if (command === "edit_interrupted_agent_message") {
      assert.equal((args as Record<string, unknown>).sessionId, "A");
      return new Promise(done => { resolve = done; });
    }
    throw new Error(`Unexpected ${command}`);
  });
  const pending = (await h.render()).editInterruptedMessage("input", "corrected", selection); await h.act(() => {});
  assert.equal(h.projectScope.store.getState().sessions.histories[historyIdentity(a)]!.events[0]!.content, "corrected");
  const beforeB = h.projectScope.store.getState().sessions.histories[historyIdentity(b)];
  h.model.selectedChatSession = b; h.selectedSession.current = b.id;
  h.workspace.selectChat("project", { kind: "established", sessionId: b.id });
  resolve({ session: a, turn: agentTurnFixture({
    id: "edited-turn", eventId: "edited-answer", sessionId: a.id,
    status: "completed", phase: "terminal",
  }), eventCount: 1,
    transcript: { ...transcript, messages: [message("A-result", "A finished", "assistantMessage", 3)] } });
  await pending;
  assert.equal(h.projectScope.store.getState().sessions.histories[historyIdentity(b)], beforeB);
  assert.equal(h.workspace.read("project").chatSurface.kind, "established");
});

test.each(["send_agent_message", "edit_interrupted_agent_message", "start_and_send_agent_message"] as const)(
  "%s 的迟到命令页不清除发送后记录的材料失败", async commandName => {
    const h = harness();
    const result = response("command-materials");
    h.model.selectedChatSession = result.session; h.selectedSession.current = result.session.id;
    h.model.agentMetadata.durableCorrection = { codex: true };
    let resolve!: (value: AgentTurnResult) => void;
    let sends = 0;
    mockIPC(command => {
      if (command === commandName) { sends++; return new Promise<AgentTurnResult>(done => { resolve = done; }); }
      throw new Error(`Unexpected ${command}`);
    });
    const actions = await h.render();
    const draft = actions.openPendingSession({ adapter: "codex", sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
    const pending = commandName === "send_agent_message" ? actions.submitAgentMessage("adjust", [], selection, true)
      : commandName === "edit_interrupted_agent_message" ? actions.editInterruptedMessage("input", "edit", selection)
        : actions.submitPendingAgentMessage("first", [], selection, draft);
    await h.act(() => {}); assert.equal(sends, 1);
    const { toAppResponseError } = await import("../../lib/errors");
    const failure = toAppResponseError(new Error("current material read failed"), "Unable to read materials");
    const currentEvent = { eventId: "current", sequence: 2, kind: "systemNotice" as const, content: "current materials", parts: [] };
    publishHistory(h.projectScope, historyIdentity(result.session), current => ({ ...current,
      governanceEvents: [currentEvent],
      materialRead: { loaded: true, loading: false, error: failure } }));
    resolve({ ...result, transcript: { ...transcript, definitionPlans: [planRecord("plan:fixture", "proposal:obsolete", { fingerprint: "fingerprint:" + "proposal:obsolete" })],
      messages: [{ eventId: "command-body", sequence: 3, kind: "assistantMessage", content: "command body", parts: [] }] } });
    await pending;
    const actual = h.projectScope.store.getState().sessions.histories[historyIdentity(result.session)]!;
    assert.equal(actual.materialRead.error, failure);
    assert.equal(actual.definitionPlans?.[0]?.currentProposalEventId ?? null, null);
    assert.deepEqual(actual.governanceEvents, [currentEvent]);
    assert.equal(actual.events.at(-1)!.content, "command body");
    assert.equal(sends, 1);
  });

test("队列拒绝恢复后显式重发使用新身份，丢失回执只读原队列且不重复发送", async () => {
  const h = harness();
  h.model.selectedChatSession = agentSessionFixture({ id: "session", projectId: "project", status: "connected", adapter: "codex" });
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  const queued: { turnId: string }[] = [];
  let rejected = true;
  mockIPC((command, payload) => {
    const args = payload as Record<string, unknown>;
    calls.push({ command, args });
    if (command === "list_session_messages") return { messages: queued, paused: false, error: null };
    if (command === "list_agent_turns") return [];
    assert.equal(command, "enqueue_session_message");
    if (rejected) return { kind: "notAdmitted", reason: "applicationClosing" };
    queued.push({ turnId: String(args.turnId) });
    throw new Error("Accepted receipt lost");
  });
  const refusal = await (await h.render()).submitAgentMessage("with image", ["image"], selection);
  assert.equal(refusal.kind, "admission-failed");
  assert.ok(refusal.queueSubmission);
  assert.equal(h.projectScope.canRelease(), false, "Unrestored failed content remains owned across navigation");
  completeQueueDraftRecovery(h.projectScope, "session", refusal.queueSubmission.turnId);
  assert.equal(h.projectScope.canRelease(), true, "Successful draft restoration releases feedback content");
  rejected = false;
  assert.equal((await (await h.render()).submitAgentMessage("with image", ["image"], selection)).kind, "accepted");
  const admissions = calls.filter(call => call.command === "enqueue_session_message");
  assert.equal(admissions.length, 2);
  assert.notEqual(admissions[0]!.args.turnId, admissions[1]!.args.turnId);
  assert.deepEqual(admissions[0]!.args.input, admissions[1]!.args.input);
  const accepted = Object.values(h.projectScope.store.getState().sessions.queueFeedback.session!.submissions);
  assert.equal(accepted.length, 1);
  assert.equal(accepted[0]!.phase, "accepted");
  observeSessionQueueBodies(h.projectScope, "session", [{ kind: "userMessage", eventId: `user:${accepted[0]!.turnId}`, content: "with image", sequence: 1, parts: [] }]);
  assert.equal(h.projectScope.canRelease(), true);
});

test("已确认未接纳的队列输入可修改再发，未知原请求不能被新编辑替换或重放", async () => {
  const h = harness();
  h.model.selectedChatSession = agentSessionFixture({ id: "session", projectId: "project", status: "connected", adapter: "codex" });
  const admissions: Record<string, unknown>[] = [];
  let mode: "refused" | "accepted" | "unknown" = "refused";
  let readable = false, admitted = false;
  mockIPC((command, payload) => {
    if (command === "list_session_messages") {
      if (mode === "unknown" && !readable) throw new Error("Original queue lookup unavailable");
      return { messages: admitted ? [{ turnId: admissions[2]!.turnId }] : [], paused: false, error: null };
    }
    if (command === "list_agent_turns") return [];
    assert.equal(command, "enqueue_session_message");
    admissions.push(payload as Record<string, unknown>);
    if (mode === "refused") return { kind: "notAdmitted", reason: "applicationClosing" };
    if (mode === "unknown") throw new Error("Accepted receipt lost");
    return null;
  });
  assert.equal((await (await h.render()).submitAgentMessage("first", [], selection)).kind, "admission-failed");
  mode = "accepted";
  assert.equal((await (await h.render()).submitAgentMessage("edited", [], selection)).kind, "accepted");
  assert.notEqual(admissions[0]!.turnId, admissions[1]!.turnId);
  mode = "unknown";
  assert.equal((await (await h.render()).submitAgentMessage("uncertain", [], selection)).kind, "execution-failed");
  assert.equal(h.projectScope.canRelease(), false);
  assert.equal((await (await h.render()).submitAgentMessage("later edit", [], selection)).kind, "admission-failed");
  assert.equal((await (await h.render()).submitAgentMessage("uncertain", [], selection)).kind, "execution-failed");
  readable = true;
  assert.equal((await (await h.render()).submitAgentMessage("uncertain", [], selection)).kind, "execution-failed");
  assert.equal(admissions.length, 3, "Unknown delivery is only reconciled, never replayed");
  admitted = true;
  assert.equal((await (await h.render()).submitAgentMessage("uncertain", [], selection)).kind, "accepted");
  assert.equal(admissions.length, 3);
  assert.equal(h.projectScope.canRelease(), false, "Accepted content remains until body handoff; the older unrestored failure remains readable");
});

for (const [failure, recovery] of [["transport", "queue"], ["host-unconfirmed", "turn"]] as const) {
  test(`队列${failure}后暂时读空仍保留原身份，经${recovery}事实核对恢复`, async () => {
    const h = harness();
    h.model.selectedChatSession = agentSessionFixture({ id: "session", projectId: "project", status: "connected", adapter: "codex" });
    const admissions: Record<string, unknown>[] = [];
    let admitted = false;
    mockIPC((command, payload) => {
      const original = admissions[0]?.turnId;
      if (command === "list_session_messages") return { messages: admitted && recovery === "queue" ? [{ turnId: original }] : [], paused: false, error: null };
      if (command === "list_agent_turns") return admitted && recovery === "turn" ? [{ id: original }] : [];
      assert.equal(command, "enqueue_session_message");
      admissions.push(payload as Record<string, unknown>);
      if (failure === "transport") throw new Error("Receipt lost before admission was observed");
      return { code: 90801, message: "Host task panicked", data: { context: { executionOutcome: "unconfirmed" } } };
    });
    assert.equal((await (await h.render()).submitAgentMessage("original", [], selection)).kind, "execution-failed");
    const request = Object.values(h.projectScope.store.getState().sessions.queueFeedback.session!.submissions)[0]!;
    assert.equal(request.phase, "unknown");
    assert.equal(h.projectScope.canRelease(), false);
    assert.equal((await (await h.render()).submitAgentMessage("later edit", [], selection)).kind, "admission-failed");
    assert.equal((await (await h.render()).submitAgentMessage("original", [], selection)).kind, "execution-failed");
    assert.equal(Object.values(h.projectScope.store.getState().sessions.queueFeedback.session!.submissions)[0]!.turnId, request.turnId);
    assert.equal(admissions.length, 1, "Unknown admission permits reconciliation only, even when both reads are empty");
    admitted = true;
    assert.equal((await (await h.render()).submitAgentMessage("original", [], selection)).kind, "accepted");
    assert.equal(admissions.length, 1);
    assert.equal(h.projectScope.store.getState().sessions.queueFeedback.session!.submissions[request.turnId]!.phase, "accepted");
    assert.equal(h.projectScope.canRelease(), false, "Acceptance alone does not release unread content");
    observeSessionQueueBodies(h.projectScope, "session", [{ kind: "userMessage", eventId: `user:${request.turnId}`, content: "original", sequence: 1, parts: [] }]);
    assert.equal(h.projectScope.canRelease(), true);
  });
}

test("归档直接应用所属会话回执并关闭原会话", async () => {
  const h = harness();
  const session = agentSessionFixture({ id: "archive-target", projectId: "project", status: "connected", adapter: "codex" });
  h.workspace.selectChat("project", { kind: "established", sessionId: session.id });
  h.model.workspaceView = "chat";
  h.selectedSession.current = session.id;
  const commands: string[] = [];
  mockIPC(command => {
    commands.push(command);
    assert.equal(command, "archive_agent_session");
    return { ...session, status: "archived", revision: session.revision + 1 };
  });
  assert.equal(await (await h.render()).archiveSelectedAgentSession(session), true);
  assert.deepEqual(commands, ["archive_agent_session"]);
  assert.equal(h.projectScope.store.getState().facts.sessions.find(row => row.id === session.id)?.status, "archived");
  assert.equal(h.projectScope.store.getState().sessions.sessionOperations[session.id]!.archiving, false);
  assert.equal(h.workspace.read("project").chatSurface.kind, "closed");
});

for (const operation of ["archive", "delete"] as const) {
  test(`${operation} clears only the successfully changed Session`, async () => {
    const h = harness();
    const target = agentSessionFixture({ id: "target", projectId: "project", status: "connected", adapter: "codex" });
    const other = { ...target, id: "other" };
    for (const session of [target, other]) {
      const key = historyIdentity(session);
      publishHistory(h.projectScope, key, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 }));
      retainHistoryWindow(h.projectScope, key);
    }
    let fail = true;
    mockIPC(command => {
      if (command === `${operation}_agent_session`) {
        if (fail) throw new Error("command rejected");
        return operation === "archive" ? { ...target, status: "archived", revision: target.revision + 1 } : null;
      }
      throw new Error(`Unexpected ${command}`);
    });
    const run = async () => operation === "archive" ? (await h.render()).archiveSelectedAgentSession(target) : (await h.render()).deleteSelectedAgentSession(target);
    await run();
    assert.ok(h.projectScope.store.getState().sessions.histories[historyIdentity(target)]);
    fail = false;
    await run();
    assert.equal(h.projectScope.store.getState().sessions.histories[historyIdentity(target)], undefined);
    assert.ok(h.projectScope.store.getState().sessions.histories[historyIdentity(other)]);
  });
}

for (const initialization of ["initializing", "failed", "ready"] as const) {
  test(`普通发送、方案修改及首条消息复核相同Host初始化事实：${initialization}`, async () => {
    const h = harness();
    h.model.agentMetadata.initializationStates = { codex: initialization };
    h.model.agentMetadata.conversationAvailable = { codex: false };
    h.model.agentMetadata.modelDiscovery = { codex: { state: initialization === "initializing" ? "loading" : initialization, detail: null } };
    const session = agentSessionFixture({ id: "target", projectId: "project", adapter: "codex", status: "disconnected" });
    h.model.selectedChatSession = session;
    h.selectedSession.current = session.id;
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    mockIPC((command, payload) => {
      if (["enqueue_session_message", "send_agent_message", "start_and_send_agent_message"].includes(command)) {
        calls.push({ command, args: payload as Record<string, unknown> });
        return command === "enqueue_session_message" ? null : response("A");
      }
      throw new Error(`Unexpected ${command}`);
    });
    const actions = await h.render();
    const draft = actions.openPendingSession({ adapter: "codex", sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
    const ordinary = await actions.submitAgentMessage("原草稿", [], selection);
    const revision = await actions.submitAgentMessage("方案草稿", [], selection, true);
    const first = await actions.submitPendingAgentMessage("首条草稿", [], selection, draft);
    assert.deepEqual([ordinary.kind, revision.kind, first.kind], Array(3).fill(initialization === "ready" ? "accepted" : "admission-failed"));
    assert.equal(calls.length, initialization === "ready" ? 3 : 0, "目录就绪时未连接不能阻断Host连接准备；准备中和失败不得提交");
    if (initialization !== "ready") {
      assert.deepEqual(h.projectScope.store.getState().sessions.queueFeedback, {});
      assert.deepEqual(h.projectScope.store.getState().sessions.adjustments, {});
    }
  });
}

test("普通发送与首条发送结果携带来源异常，查询失败不改写主错误", async () => {
  const { AppResponseError } = await import("../../lib/errors");
  const h = harness();
  h.model.selectedChatSession = agentSessionFixture({ id: "target", projectId: "project", adapter: "codex", status: "connected" });
  const source = new AppResponseError({ code: 30003, message: "probe failed", data: { errorId: "source-result", context: { stage: "read" } } });
  mockIPC(command => {
    if (["enqueue_session_message", "start_and_send_agent_message"].includes(command)) throw source;
    if (command === "list_agent_sessions" || command === "list_session_messages") throw new Error("readback failed");
    throw new Error(`Unexpected ${command}`);
  });
  const actions = await h.render();
  const queued = await actions.submitAgentMessage("普通草稿", [], selection);
  h.model.agentMetadata.initializationStates = { codex: "failed" };
  const unresolved = await actions.submitAgentMessage("普通草稿", [], selection);
  assert.equal(unresolved.kind, "execution-failed", "初始化失败不应把尚未确认的原提交重新判为未接纳");
  h.model.agentMetadata.initializationStates = { codex: "ready" };
  const draft = actions.openPendingSession({ adapter: "codex", sessionSpace: "changes", subject: null, trigger: "changesNewSession" })!;
  const first = await actions.submitPendingAgentMessage("新草稿", [], selection, draft);
  assert.notEqual(queued.kind, "accepted");
  assert.notEqual(first.kind, "accepted");
  if (queued.kind !== "accepted" && first.kind !== "accepted") {
    assert.equal(queued.error, source);
    assert.equal(first.error, source);
  }
});

test("opening a Change discussion ignores a late result after a different Change was selected", async () => {
  const h = harness();
  h.model.workspaceView = "detail";
  h.workspace.selectView("project", "detail");
  const change = changeFixture({ id: "A", projectId: "project", stage: "Running" });
  let complete!: (value: unknown) => void;
  mockIPC((command, args) => {
    assert.equal(command, "get_project_related_projection");
    assert.deepEqual(args, { projectId: "project", domain: "session", sessionChangeId: "A" });
    return new Promise(resolve => { complete = resolve; });
  });
  const opening = (await h.render()).openChangeChatWorkspace({ ...change, hasDescription: true });
  await h.act(() => {});
  h.workspace.selectChange("project", "B");
  complete({ sessions: [{ session: response("A").session, sessionViews: [], eventCount: 0, unreadCount: 0, activeTurn: false }] });
  await opening;
  assert.equal(h.workspace.read("project").selectedChangeId, "B");
  assert.equal(h.workspace.read("project").route.view, "detail");
  assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "closed" });
});

test("preview selects only its own experiment conversation without leaving the workspace", async () => {
  const h = harness();
  h.model.workspaceView = "exploration";
  h.workspace.selectView("project", "exploration");
  const session = agentSessionFixture({id: "linked", projectId: "project", status:"connected", adapter:"codex",
    trigger:"changesNewSession", sessionSpace:"changes", subject:null, parentSessionId: null });
  mockIPC(command => {
    assert.equal(command, "get_session_navigation_projection");
    return { session, eventCount: 2, sessionViews: [] };
  });
  const actions = await h.render();
  assert.equal(await actions.openPreviewSession("other", () => true), false);
  assert.equal(await actions.openPreviewSession("linked", () => false), false);
  assert.equal(h.workspace.read("project").chatSurface.kind, "closed");
  assert.equal(await actions.openPreviewSession("linked", () => true), true);
  assert.equal(h.workspace.read("project").route.view, "exploration");
  assert.deepEqual(h.workspace.read("project").chatSurface, { kind: "established", sessionId: "linked" });
});

test.each([true, false])("preview can open a change discussion in place (existing %s)", async existing => {
  const h = harness();
  h.model.workspaceView = "preview";
  h.workspace.selectView("project", "preview");
  h.model.intentState = { ...h.model.intentState, projection: intent };
  h.model.chatRailSessionOrder = {};
  const change = changeFixture({ id: "A", projectId: "project", stage: "Running" });
  mockIPC(command => {
    assert.equal(command, "get_project_related_projection");
    return { sessions: ["B", ...(existing ? ["A"] : [])].map(id => ({
      session: response(id).session, eventCount: 1, sessionViews: [], unreadCount: 0, activeTurn: false,
    })) };
  });
  const actions = await h.render();
  assert.equal(await actions.openChangeChatWorkspace({ ...change, hasDescription: true }, () => true), true);
  const current = h.workspace.read("project");
  assert.equal(current.route.view, "preview");
  assert.equal(current.selectedChangeId, "A");
  if (existing) assert.deepEqual(current.chatSurface, { kind: "established", sessionId: "session:A" });
  else {
    assert.equal(current.chatSurface.kind, "draft");
    if (current.chatSurface.kind === "draft") assert.deepEqual(current.chatSurface.draft.subject, {kind:"change",changeId:"A"});
  }
});
