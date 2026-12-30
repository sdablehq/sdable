import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import type { InvokeArgs, InvokeOptions } from "@tauri-apps/api/core";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { createProjectStore } from "../../../state/project/projectStore";
import { assert, expect } from "vitest";
import { afterEach, beforeEach, test, vi } from "vitest";
import { getProjectionSignal } from "../../../actions/subscriptions";
import type { AgentEventPage, AgentMessageUpdate, AgentTurn, SessionEvent } from "../../../types/session.ts";
import { agentSessionFixture, agentTurnFixture } from "../../../../../../quality/fixtures/data/domain-data.ts";
import { sessionRealtimeSnapshot } from "../../../../../../quality/fixtures/data/session-realtime";
import { historyIdentity } from "../../../state/project/sessionState";
import { feedbackFor, retainSubmissionFeedback } from "../../../state/project/sessionQueueFeedback";
import type { SessionMessageInput } from "../../../lib/desktop";
import { clearRetainedHistories } from "../../../state/project/historyRetention";
import { useAgentHistory } from "../useAgentHistory.ts";
import { adoptEstablishedSessionPage, withSessionTranscript } from "./historyReader.ts";
import { AppResponseError, toAppResponseError } from "../../../lib/errors";
import { ERROR_CODES } from "../../../lib/errorCatalog";
import { mergeEarlierPage } from "./earlierPageMerge";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "../../chat/presentation/workMetrics.ts";

const hooks = vi.hoisted(() => ({
  read: (..._args: unknown[]): Promise<AgentEventPage> => Promise.reject(new Error("Unconfigured read")),
  update: (update: AgentMessageUpdate) => emit("sdable-agent-message-updated", update),
  turn: (turn: AgentTurn) => emit("sdable-agent-turn-updated", turn),
  focus: () => { window.dispatchEvent(new Event("focus")); },
  visibility: () => { document.dispatchEvent(new Event("visibilitychange")); },
  failSubscription: false,
}));
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
  mockIPC((command, payload) => {
    const args = payload as Record<string, any>;
    if (command === "get_projection_invalidation_revision") return getProjectionSignal().revision;
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: args.sessionId, changeId: args.changeId });
    if (command === "list_agent_events") return hooks.read(args.sessionId, args.beforeCursor, args.limit, args.retryHistory, args.restoreAgentHistory, args.includeDefinitionMaterials);
    if (command === "read_definition_materials") return { governanceEvents: [], governanceReadThroughSequence: null,
      definitionSaveCommands: [], definitionSaveResults: [] };
    if (command === "read_definition_qualification") return { proposalEventId: args.proposalEventId, fingerprint: null,
      state: "notApplicable", reason: "no-proposal", basis: "", diagnostics: [] };
    throw new Error("Unexpected command: " + command);
  }, { shouldMockEvents: true });
  const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke(command: string, payload?: InvokeArgs, options?: InvokeOptions): Promise<unknown> } }).__TAURI_INTERNALS__;
  const invoke = tauri.invoke;
  tauri.invoke = (command, payload, options) => {
    if (command === "plugin:event|listen" && hooks.failSubscription
      && (payload as { event?: string } | undefined)?.event !== "sdable-session-realtime") {
      hooks.failSubscription = false;
      return Promise.reject(new Error("subscription unavailable"));
    }
    return invoke(command, payload, options);
  };
});
afterEach(async () => {
  await cleanup();
  clearMocks();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function harness(projectScope = createProjectStore("project")) {
  const requests: ((page: AgentEventPage) => void)[] = [];
  const failures: ((reason: unknown) => void)[] = [];
  const calls: unknown[][] = [];
  hooks.read = (...args) => {
    calls.push(args);
    return new Promise((resolve, reject) => { requests.push(resolve); failures.push(reject); });
  };
  const frame = () => vi.advanceTimersToNextFrame();
  const args = { projectScope, session: agentSessionFixture({ id: "session", projectId: "project", adapter: "codex", status: "connected",
    providerSessionId: "provider", providerWorkspace: "/workspace", sessionSpace: "principles" }), enabled: true, refreshKey: "initial",
  visibleSessionId: (): string | null => args.session.id, onGovernanceRead: async () => {} };
  let view: RenderHookResult<ReturnType<typeof useAgentHistory>, undefined> | undefined;
  let act!: RenderHookResult<unknown, unknown>["act"];
  const render = async () => {
    if (view) await view.rerender();
    else view = await renderHook<undefined, ReturnType<typeof useAgentHistory>>(() => useAgentHistory(args));
    act = view.act;
    return view.result.current;
  };
  const read = async () => { await view!.act(() => {}); return view!.result.current; };
  const release = async () => {
    const current = view;
    view = undefined;
    await current?.unmount();
  };
  return { args, requests, failures, calls, render, read, frame, act(callback: () => unknown) { return act(callback); }, release, dispose: release };
}
function assistant(text: string): SessionEvent {
  return { eventId: "assistant", sequence: 1, kind: "assistantMessage", content: text, parts: [{ id: "p", kind: "text", text,
    status: "running", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
}
function user(id = "S", sequence = 2): SessionEvent {
  return { eventId: id, sequence, kind: "userMessage", content: id, parts: [] };
}
function page(text: string, generation = 1, offset = 1): AgentEventPage {
  return { messages: [assistant(text), user()], messageRevisions: {}, historySnapshotGeneration: generation,
    steeringBoundaries: [{ userEventId: "S", assistantEventId: "assistant", parts: [{ partId: "p", textOffsetUtf16: offset }] }],
    beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [] };
}

const restores = (call: unknown[]) => call[4] !== false;

test("established页接纳真实代次并保留同代次先到live", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    await hooks.update({ ...append("live", 0), parts: [{ index: 0, part: assistant("live").parts[0]!, appendText: false }] }); h.frame();
    adoptEstablishedSessionPage(h.args.projectScope, h.args.session, { ...page("established"),
      messages: [user("accepted-input", 0)], messageRevisions: { "accepted-input": 1 } });
    assert.equal((await h.read()).history?.kind, "loaded");
    const live = (await h.read()).events.find(event => event.eventId === "assistant")!;
    assert.equal(live.content, "live");
    assert.equal((await h.read()).events.find(event => event.eventId === "assistant"), live);
    h.requests.shift()!({ ...page("opening"), messages: [] }); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).events.find(event => event.eventId === "assistant"), live);
  } finally { await h.dispose(); }
});

test("完整回放命中的普通输入随同一快照撤下本地预览，迟到回执与补页不复活", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const turnId = "turn:replayed";
    const submitted: SessionMessageInput = { content: "重放命中", images: [], model: "model", reasoningEffort: null,
      serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval" };
    const retain = () => h.act(() => { retainSubmissionFeedback(h.args.projectScope, "session", { turnId, input: submitted, phase: "accepted", error: null, timeline: true }); });
    retain();
    const latest = () => ({ ...page("latest"), beforeCursor: "native:earlier", hasMore: true, matchedInputTurnIds: [turnId] });
    h.requests.shift()!(latest()); await h.act(() => {});
    assert.equal(feedbackFor(h.args.projectScope, "session").submissions[turnId], undefined);
    assert.equal(feedbackFor(h.args.projectScope, "session").positions.has(turnId), true);
    retain();
    (await h.read()).retry();
    h.requests.shift()!(latest()); await h.act(() => {});
    assert.equal(feedbackFor(h.args.projectScope, "session").submissions[turnId], undefined, "迟到回执不得重建预览");
    const earlier = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("earlier"), messages: [user("older", 0)], beforeCursor: null, hasMore: false });
    assert.equal(await earlier, true);
    assert.equal(feedbackFor(h.args.projectScope, "session").submissions[turnId], undefined, "补页不得重建预览");
    assert.equal(feedbackFor(h.args.projectScope, "session").positions.has(turnId), true);
  } finally { await h.dispose(); }
});

for (const cached of [false, true]) {
  test(`连续两次原生补页后snapshot保持相同位置（Host已有旧页：${cached}）`, async () => {
    const h = harness();
    try {
      await h.render(); await h.act(() => {});
      h.requests.shift()!({ ...page("latest"), messages: [user("A", cached ? 2 : 0), user("B", cached ? 3 : 1)],
        beforeCursor: "native:YZ", hasMore: true }); await h.act(() => {});
      const first = (await h.read()).loadEarlier();
      h.requests.shift()!({ ...page("YZ"), messages: [user("Y", 0), user("Z", 1)], beforeCursor: "native:X", hasMore: true });
      assert.equal(await first, true);
      assert.deepEqual((await h.read()).events.map(event => [event.eventId, event.sequence]), [["Y", 0], ["Z", 1], ["A", 2], ["B", 3]]);
      const second = (await h.read()).loadEarlier();
      assert.equal(h.calls.at(-1)![1], "native:X");
      h.requests.shift()!({ ...page("X"), messages: [user("X", 0)], beforeCursor: null, hasMore: false });
      assert.equal(await second, true);
      const expected = [["X", 0], ["Y", 1], ["Z", 2], ["A", 3], ["B", 4]];
      assert.deepEqual((await h.read()).events.map(event => [event.eventId, event.sequence]), expected);
      await withSessionTranscript(h.args.projectScope, h.args.session, async () => ({ session: h.args.session,
        transcript: { ...page("latest"), messages: [user("A", 3), user("B", 4)] } }));
      assert.deepEqual((await h.read()).events.map(event => [event.eventId, event.sequence]), expected);
    } finally { await h.dispose(); }
  });
}

test("旧页合并错误在owner生成一次并沿错误边界保留身份和诊断", () => {
  let failure: unknown;
  try { mergeEarlierPage([user("A", 0)], [user("A", 0)], [user("invalid", 0), user("back", -1)], {}); }
  catch (error) { failure = error; }
  expect(failure).toBeInstanceOf(AppResponseError);
  const error = failure as AppResponseError;
  assert.equal(error.code, ERROR_CODES.list_agent_events);
  assert.deepEqual(error.data, { module: "session-history", phase: "merge-earlier-page", reason: "invalid-page-position",
    eventId: "back", sequence: -1, previousSequence: 0, duplicateIdentity: false });
  assert.equal(toAppResponseError(error, "Unable to read earlier Agent history"), error);
  assert.ok(error.incidentId);
  assert.equal(error.diagnostic.id, error.incidentId);
});

test("原生旧页重排sequence后保留窗口顺序，后续命令页不会把新旧内容错排", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest"), messages: [user("recent", 0), user("tail", 1)], beforeCursor: "native:older", hasMore: true }); await h.act(() => {});
    const read = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("old"), messages: [user("old", 0)], beforeCursor: null, hasMore: false });
    assert.equal(await read, true);
    assert.deepEqual((await h.read()).events.map(event => [event.eventId, event.sequence]), [["old", 0], ["recent", 1], ["tail", 2]]);
    await withSessionTranscript(h.args.projectScope, h.args.session, async () => ({ session: h.args.session,
      transcript: { ...page("current"), messages: [user("tail", 2)] } }));
    assert.deepEqual((await h.read()).events.map(event => event.eventId), ["old", "recent", "tail"]);
  } finally { await h.dispose(); }
});

test("原生旧页扩充共享Core输出，合并revision并保留并发live及其它消息", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("late native"), messages: [assistant("late native"), user("tail", 2)],
      messageRevisions: { assistant: 1 }, beforeCursor: "native:older", hasMore: true }); await h.act(() => {});
    const read = (await h.read()).loadEarlier();
    const live = append(" live", 1);
    const providerTurns = [{ providerTurnId: "native-turn", startedAtMs: 1000, completedAtMs: null, durationMs: null }];
    await hooks.update({ ...live, providerTurns, parts: live.parts.map(update => ({ ...update,
      part: { ...update.part, providerTurnId: "native-turn", providerItemId: "native-item" } })) }); h.frame();
    const latest = (await h.read()).events[0]!;
    const retainedTail = (await h.read()).events[1]!;
    const earlier = assistant("early native");
    h.requests.shift()!({ ...page("old"), messages: [user("old", 0), { ...earlier,
      providerTurns,
      parts: [{ ...earlier.parts[0]!, id: "early" }, ...latest.parts], content: "early nativelate native live" }],
      messageRevisions: { assistant: 3 }, beforeCursor: null, hasMore: false });
    assert.equal(await read, true);
    assert.deepEqual((await h.read()).events.map(event => event.eventId), ["old", "assistant", "tail"]);
    assert.deepEqual((await h.read()).events[1]!.parts.map(part => part.id), ["early", "p"]);
    assert.match((await h.read()).events[1]!.content, /live/);
    assert.deepEqual((await h.read()).events[1]!.providerTurns, providerTurns);
    assert.equal((await h.read()).events[1]!.parts[1]!.providerItemId, "native-item");
    assert.equal((await h.read()).events[2], retainedTail);
  } finally { await h.dispose(); }
});

test("重复游标不推进窗口；迟到旧revision仍保留最新live和已知顺序", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest"), beforeCursor: "native:older", hasMore: true, messageRevisions: { assistant: 1 } }); await h.act(() => {});
    const repeat = (await h.read()).loadEarlier();
    const original = (await h.read()).events;
    h.requests.shift()!({ ...page("duplicate"), beforeCursor: "native:older", hasMore: true });
    assert.equal(await repeat, false);
    assert.equal((await h.read()).events, original);
    assert.equal((await h.read()).loadingEarlier, false);
    const next = (await h.read()).loadEarlier();
    await hooks.update(append(" live", 1)); h.frame();
    const live = (await h.read()).events[0]!;
    h.requests.shift()!({ ...page("stale payload"), messages: [assistant("stale payload")],
      messageRevisions: { assistant: 1 }, beforeCursor: null, hasMore: false });
    assert.equal(await next, true);
    assert.equal((await h.read()).events[0], live);
    assert.equal((await h.read()).events[0]!.content, "latest live");
  } finally { await h.dispose(); }
});

test("最新窗口已替代请求时，晚到旧页只结算自己的读取，不覆盖新窗口", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!({ ...page("initial"), beforeCursor: "native:older", hasMore: true }); await h.act(() => {});
    const earlier = (await h.read()).loadEarlier();
    const oldPage = h.requests.shift()!;
    (await h.read()).retry();
    h.requests.shift()!(page("new authoritative")); await h.act(() => {});
    const current = (await h.read()).events;
    oldPage({ ...page("obsolete"), messages: [user("obsolete", 0)] });
    assert.equal(await earlier, false);
    assert.equal((await h.read()).events, current);
    assert.equal((await h.read()).loadingEarlier, false);
    assert.ok((await h.read()).earlierError);
    assert.equal((await h.read()).hasMore, true, "The retained earlier boundary survives the same-snapshot latest read");
  } finally { await h.dispose(); }
});

test("原 Provider 不可用时仍能向前翻阅本机消息并保留连接诊断", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const cached: AgentEventPage = { ...page("cached"), history: { kind: "unavailable", reason: "offline", retryable: false } };
    h.requests.shift()!({ ...cached, beforeCursor: "1:1", hasMore: true }); await h.act(() => {});
    const earlier = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...cached, messages: [user("offline-previous", 0)], steeringBoundaries: [] });
    assert.equal(await earlier, true);
    const current = await h.read();
    assert.equal(current.events[0]!.eventId, "offline-previous");
    assert.equal(current.hasMore, false);
    assert.equal(current.earlierError, null);
    assert.deepEqual(current.history, cached.history);
  } finally { await h.dispose(); }
});

test("旧游标失败后只在下一自然读取开启retry，不自动循环或跳游标", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!({ ...page("latest"), beforeCursor: "native:older", hasMore: true }); await h.act(() => {});
    const read = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("failed"), messages: [], history: { kind: "unavailable", reason: "native failure", retryable: true } });
    assert.equal(await read, false);
    assert.match((await h.read()).earlierError!, /native failure/);
    const calls = h.calls.length; await h.act(() => {}); assert.equal(h.calls.length, calls);
    const retry = (await h.read()).loadEarlier();
    assert.deepEqual(h.calls.at(-1), ["session", "native:older", 50, true, true, false]);
    h.requests.shift()!({ ...page("old"), messages: [user("old", 0)], beforeCursor: null, hasMore: false });
    assert.equal(await retry, true);
    assert.equal((await h.read()).earlierError, null);
  } finally { await h.dispose(); }
});

function append(text: string, previousRevision: number, overrides: Partial<AgentMessageUpdate> = {}): AgentMessageUpdate {
  return { sessionId: "session", streamSessionId: "stream", eventId: "assistant", sequence: 1,
    historySnapshotGeneration: 1, revision: previousRevision + 1, partCount: 1,
    parts: [{ index: 0, part: assistant(text).parts[0]!, appendText: true }], ...overrides };
}

test("the first nonempty text bypasses the frame and drains older increments in order", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("")); await h.act(() => {});
    await hooks.update(append(" ", 0));
    assert.equal(vi.getTimerCount(), 1);
    await hooks.update(append("stale", 1, { historySnapshotGeneration: 0 }));
    assert.equal((await h.read()).events[0]!.content, "");
    await hooks.update(append("first", 1));
    assert.equal(vi.getTimerCount(), 0);
    assert.equal((await h.read()).events[0]!.content, " first");
    await hooks.update(append(" continuation", 2));
    assert.equal(vi.getTimerCount(), 1);
    assert.equal((await h.read()).events[0]!.content, " first");
    h.frame();
    assert.equal((await h.read()).events[0]!.content, " first continuation");
  } finally { await h.dispose(); }
});

test("a frame publishes a burst once while duplicate and unrelated updates publish nothing", async () => {
  const h = harness();
  let unsubscribe = () => {};
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("A")); await h.act(() => {});
    let publications = 0;
    unsubscribe = h.args.projectScope.store.subscribe(() => { publications += 1; });
    resetPresentationWorkMetrics();
    for (let revision = 0; revision < 100; revision += 1) await hooks.update(append("🌿", revision));
    assert.equal((await h.read()).events[0]!.content, "A");
    assert.equal(vi.getTimerCount(), 1);
    h.frame();
    assert.equal((await h.read()).events[0]!.content, "A" + "🌿".repeat(100));
    assert.equal((await h.read()).events[0]!.liveRevision, 100);
    assert.equal(publications, 1);
    assert.equal(presentationWorkMetrics.batchReceived, 100);
    assert.equal(presentationWorkMetrics.batchFolded, 99);
    assert.equal(presentationWorkMetrics.batchPublished, 1);
    await hooks.update(append("wrong route", 100, { sessionId: "other", streamSessionId: "other" }));
    assert.equal(vi.getTimerCount(), 0);
    await hooks.update(append("duplicate", 99));
    await hooks.update(append("old generation", 100, { historySnapshotGeneration: 0 }));
    h.frame();
    assert.equal(publications, 1);
    assert.equal(h.calls.length, 1);
  } finally { unsubscribe(); await h.dispose(); }
});

test("reentry paints the retained window immediately and always reads a bounded latest page", async () => {
  const project = createProjectStore("project");
  const first = harness(project);
  await first.render(); await first.act(() => {});
  first.requests.shift()!({ ...page("observed", 8), beforeCursor: "old", hasMore: true }); await first.act(() => {});
  const before = (await first.render()).events;
  await first.dispose();
  const second = harness(project);
  try {
    await second.render(); await second.act(() => {});
    assert.equal(second.calls.length, 1, "Reentry always reads the latest page");
    assert.equal(second.calls[0]![3], false, "Reentry reads the local window without forcing a provider retry");
    assert.equal((await second.render()).events, before, "The retained window paints before the read returns");
    second.requests.shift()!({ ...page("latest", 8), beforeCursor: "old", hasMore: true }); await second.act(() => {});
    assert.equal((await second.render()).events[0]!.content, "latest");
    await hooks.update(append("B", 0, { historySnapshotGeneration: 8 })); second.frame();
    assert.equal((await second.render()).events[0]!.content, "latestB");
  } finally { await second.dispose(); }
});

test("an empty retained snapshot still forces the authoritative reentry read", async () => {
  const project = createProjectStore("project");
  const first = harness(project);
  await first.render(); await first.act(() => {});
  first.requests.shift()!({ ...page("empty", 8), messages: [] }); await first.act(() => {});
  assert.equal((await first.render()).events.length, 0);
  await first.dispose();
  const second = harness(project);
  try {
    await second.render(); await second.act(() => {});
    assert.equal(second.calls.length, 1);
    assert.equal(second.calls[0]![3], true, "an empty retained snapshot still forces a native read");
  } finally { await second.dispose(); }
});

test("unloaded Sessions start with distinct stable presentation scopes even if subscription fails", async () => {
  const project = createProjectStore("project");
  const first = harness(project);
  hooks.failSubscription = true;
  const initial = (await first.render()).presentationScope;
  await first.act(() => {});
  assert.equal((await first.render()).presentationScope, initial);
  await first.dispose();
  const second = harness(project);
  second.args.session = { ...second.args.session, id: "other", providerSessionId: "other" };
  try {
    assert.notEqual((await second.render()).presentationScope, initial);
    await second.act(() => {});
    second.requests.shift()!(page("new")); await second.act(() => {});
    assert.notEqual((await second.render()).presentationScope, initial);
  } finally { hooks.failSubscription = false; await second.dispose(); }
});

test("reentry reads a bounded latest page and resumes earlier pagination from its boundary", async () => {
  const project = createProjectStore("project");
  const first = harness(project);
  await first.render(); await first.act(() => {});
  first.requests.shift()!({ ...page("latest", 3), beforeCursor: "older", hasMore: true }); await first.act(() => {});
  const earlier = (await first.render()).loadEarlier();
  first.requests.shift()!({ ...page("older", 3), messages: [user("older", 0)], beforeCursor: "oldest", hasMore: true });
  await earlier;
  await first.dispose();
  const second = harness(project);
  try {
    await second.render(); await second.act(() => {});
    assert.equal(second.calls.length, 1);
    assert.equal(second.calls[0]![3], false, "Reentry reads the local window without forcing a provider retry");
    assert.equal((await second.render()).events[0]!.eventId, "older", "The retained window paints before the read returns");
    second.requests.shift()!({ ...page("latest", 3), beforeCursor: "older", hasMore: true }); await second.act(() => {});
    const next = (await second.render()).loadEarlier();
    assert.equal(second.calls.at(-1)![1], "oldest",
      "The retained window's earlier boundary survives the latest-page merge");
    second.requests.shift()!({ ...page("oldest", 3), messages: [user("oldest", -1)], hasMore: false, beforeCursor: null });
    await next;
    assert.equal((await second.render()).events[0]!.eventId, "oldest");
  } finally { await second.dispose(); }
});

test("本地窗口已读完时，显式补缺可继续使用同一快照的原生游标", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const local: AgentEventPage = { ...page("local", 2), history: { kind: "partial" } };
    h.requests.shift()!(local); await h.act(() => {});
    const initial = await h.read();
    assert.equal(initial.hasMore, false);
    assert.equal(initial.history?.kind, "partial");
    initial.retry(); await h.act(() => {});
    assert.deepEqual(h.calls.at(-1)?.slice(1, 5), [null, 50, true, true]);
    h.requests.shift()!({ ...local, beforeCursor: "native:second", hasMore: true });
    const restored = await h.read();
    assert.equal(restored.hasMore, true);
    const earlier = restored.loadEarlier();
    assert.equal(h.calls.at(-1)![1], "native:second");
    h.requests.shift()!({ ...page("earlier", 2), messages: [user("earlier", 0)], steeringBoundaries: [] });
    assert.equal(await earlier, true);
    const complete = await h.read();
    assert.deepEqual(complete.events.map(event => event.eventId), ["earlier", "assistant", "S"]);
    assert.equal(complete.history?.kind, "loaded");
    assert.equal(complete.hasMore, false);
  } finally { await h.dispose(); }
});

test("a same-snapshot latest read keeps an exhausted retained boundary", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest", 2), beforeCursor: "older", hasMore: true }); await h.act(() => {});
    const earlier = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("earlier", 2), messages: [user("earlier", 0)], beforeCursor: null, hasMore: false });
    await earlier; await h.act(() => {});
    assert.equal((await h.read()).hasMore, false);
    (await h.read()).retry(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest", 2), beforeCursor: "older", hasMore: true }); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.eventId, "earlier");
    assert.equal((await h.read()).hasMore, false, "The exhausted retained boundary is not reopened");
    const calls = h.calls.length;
    await (await h.read()).loadEarlier();
    assert.equal(h.calls.length, calls, "No earlier page is requested past the retained boundary");
  } finally { await h.dispose(); }
});

test("a same-snapshot command transcript keeps the retained earlier boundary", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest", 1), beforeCursor: "older", hasMore: true }); await h.act(() => {});
    const earlier = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("earlier", 1), messages: [user("earlier", 0)], beforeCursor: "oldest", hasMore: true });
    await earlier; await h.act(() => {});
    await withSessionTranscript(h.args.projectScope, h.args.session,
      async () => ({ session: h.args.session, transcript: { ...page("latest", 1), beforeCursor: "older", hasMore: true } }));
    assert.equal((await h.read()).events[0]!.eventId, "earlier");
    const next = (await h.read()).loadEarlier();
    assert.equal(h.calls.at(-1)![1], "oldest", "The command transcript must not move the retained boundary");
    h.requests.shift()!({ ...page("oldest", 1), messages: [user("oldest", -1)], beforeCursor: null, hasMore: false });
    await next; await h.act(() => {});
    assert.equal((await h.read()).events[0]!.eventId, "oldest");
  } finally { await h.dispose(); }
});

test("Project close fences an active pending reader and a new reader never sees its scope or late page", async () => {
  const project = createProjectStore("project");
  const first = harness(project);
  await first.render(); await first.act(() => {});
  const oldScope = (await first.render()).presentationScope;
  const late = first.requests.shift()!;
  await first.release();
  clearRetainedHistories(project);
  const second = harness(project);
  try {
    const opening = await second.render();
    assert.notEqual(opening.presentationScope, oldScope);
    assert.deepEqual(opening.events, []);
    await second.act(() => {});
    second.requests.shift()!(page("new", 1)); await second.act(() => {});
    late(page("obsolete", 4)); await second.act(() => {});
    assert.equal((await second.render()).events[0]!.content, "new");
    assert.notEqual((await second.render()).presentationScope, oldScope);
  } finally { await first.release(); await second.dispose(); }
});

test("a changed Provider binding fences the old read while retaining the Session display", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("retained", 1)); await h.act(() => {});
    const scope = (await h.read()).presentationScope;
    const retry = (await h.read()).retry();
    await h.act(() => {});
    const obsolete = h.requests.shift()!;
    h.args.session = { ...h.args.session, providerSessionId: "new-provider" };
    const opening = await h.render();
    assert.equal(opening.presentationScope, scope);
    assert.equal(opening.events[0]?.content, "retained");
    obsolete(page("obsolete", 4)); await retry; await h.act(() => {});
    assert.equal((await h.read()).events[0]?.content, "retained");
    h.requests.shift()!(page("new", 3)); await h.act(() => {});
    assert.equal((await h.read()).events[0]?.content, "new");
    assert.equal((await h.read()).presentationScope, scope);
  } finally { await h.dispose(); }
});

test("increments that arrive before the first page apply only revisions above the returned page", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const pending = h.requests.shift()!;
    await hooks.update(append("in flight", 0)); h.frame(); await h.act(() => {});
    assert.deepEqual((await h.read()).events, [], "No content is applied before the page baseline");
    pending(page("A")); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "Ain flight");
    await hooks.update(append("B", 1)); h.frame(); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "Ain flightB");
    assert.equal(h.calls.length, 1);
  } finally { await h.dispose(); }
});

test("an attach page drops in-flight increments it already contains and applies newer ones", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const pending = h.requests.shift()!;
    await hooks.update(append("covered", 0)); h.frame();
    pending({ ...page("A"), messageRevisions: { assistant: 1, S: 0 } }); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "A", "A revision at or below the page is discarded");
    await hooks.update(append("next", 1)); h.frame(); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "Anext");
  } finally { await h.dispose(); }
});

test("duplicate, stale and other-snapshot increments never change the displayed window", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("A")); await h.act(() => {});
    await hooks.update(append("applied", 0)); h.frame(); await h.act(() => {});
    const before = (await h.read()).events;
    await hooks.update(append("duplicate", 0));
    await hooks.update(append("stale", 0, { revision: 1 }));
    await hooks.update(append("other snapshot", 0, { historySnapshotGeneration: 2 }));
    h.frame(); await h.act(() => {});
    assert.equal((await h.read()).events, before);
    assert.equal((await h.read()).events[0]!.content, "Aapplied");
    assert.equal(h.calls.length, 1);
  } finally { await h.dispose(); }
});

test("terminal notification and last-consumer departure drain a pending frame", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("A")); await h.act(() => {});
    await hooks.update(append("B", 0));
    await hooks.turn(agentTurnFixture({ id: "turn", sessionId: "session", eventId: "assistant", status: "completed", phase: "terminal" }));
    assert.equal((await h.read()).events[0]!.content, "AB");
    assert.equal(vi.getTimerCount(), 0);
    assert.equal(h.calls.length, 1);
    await hooks.update(append("C", 1));
    const key = historyIdentity(h.args.session);
    await h.release();
    assert.equal(h.args.projectScope.store.getState().sessions.histories[key]!.events[0]!.content, "ABC");
    assert.equal(vi.getTimerCount(), 0);
    const next = harness(h.args.projectScope);
    next.args.session = { ...h.args.session, id: "next", providerSessionId: "next-provider" };
    assert.deepEqual((await next.render()).events, []);
    await h.act(() => {});
    next.requests.shift()!(page("next Session")); await h.act(() => {});
    assert.equal((await next.render()).events[0]!.content, "next Session");
  } finally { await h.dispose(); }
});

test("hidden views drain accepted content without leaving a suspended animation queue", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("A")); await h.act(() => {});
    await hooks.update(append("B", 0));
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden"); hooks.visibility();
    assert.equal((await h.read()).events[0]!.content, "AB");
    await hooks.update(append("C", 1));
    assert.equal((await h.read()).events[0]!.content, "ABC");
    assert.equal(vi.getTimerCount(), 0);
    assert.equal(h.calls.length, 1);
  } finally { await h.dispose(); }
});

test("ordinary state, terminal, visibility and invalidation never reload prose", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    assert.equal(restores(h.calls[0]!), true);
    h.requests.shift()!(page("cached history")); await h.act(() => {});
    const before = (await h.read()).events;
    h.args.session = { ...h.args.session, status: "disconnected" };
    h.args.refreshKey = "connection-reclaimed"; await h.render(); await h.act(() => {});
    hooks.focus(); hooks.visibility();
    await hooks.turn(agentTurnFixture({ id: "turn", sessionId: "session", eventId: "assistant", phase: "terminal", status: "completed" }));
    await emit("sdable-projection-invalidated", { projectId: "project", revision: getProjectionSignal().revision + 1, domain: "session", resourceId: "session" });
    await h.act(() => {});
    assert.equal(h.calls.length, 1);
    assert.equal((await h.read()).events, before);
  } finally { await h.dispose(); }
});

test("failed opening retains its reason until explicit retry", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("cached"), history: { kind: "unavailable", reason: "offline", retryable: true } }); await h.act(() => {});
    hooks.focus(); hooks.visibility(); await h.act(() => {});
    assert.equal(h.calls.length, 1);
    assert.equal((await h.read()).history?.kind, "unavailable");
    (await h.read()).retry(); await h.act(() => {});
    assert.equal(restores(h.calls.at(-1)!), true);
    h.requests.shift()!(page("same conversation")); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
  } finally { await h.dispose(); }
});

test("stale or invalid native positions leave the window and cursor untouched", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest"), hasMore: true, beforeCursor: "1:earlier" }); await h.act(() => {});
    const stale = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("stale", 2), messages: [user("stale", 0)] }); await stale; await h.act(() => {});
    assert.equal((await h.read()).events.length, 2);
    assert.equal((await h.read()).events[0]!.content, "latest");
    assert.equal((await h.read()).hasMore, true);
    assert.ok((await h.read()).earlierError, "A stale generation is reported for retry");

    const discontinuous = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("gap"), messages: [user("gap", 0), user("back", -1)] }); await discontinuous; await h.act(() => {});
    assert.equal((await h.read()).events.length, 2);
    assert.ok((await h.read()).earlierError, "An invalid non-increasing native position is reported for retry");
    assert.deepEqual(h.calls.at(-1), ["session", "1:earlier", 50, true, true, false]);

    const retry = (await h.read()).loadEarlier();
    h.requests.shift()!({ ...page("earlier"), messages: [user("earlier", 0)], steeringBoundaries: [], hasMore: false, beforeCursor: null });
    await retry; await h.act(() => {});
    assert.equal((await h.read()).earlierError, null);
    assert.equal((await h.read()).hasMore, false);
    assert.equal((await h.read()).events[0]!.eventId, "earlier");
  } finally { await h.dispose(); }
});

test("a late earlier page from the previous Session never enters the new Session", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("latest"), hasMore: true, beforeCursor: "1:earlier" }); await h.act(() => {});
    const pending = (await h.read()).loadEarlier();
    const earlier = h.requests.shift()!;
    h.args.session = { ...h.args.session, id: "next", providerSessionId: "next-provider" };
    assert.deepEqual((await h.read()).events, []);
    await h.act(() => {});
    h.requests.shift()!({ ...page("next Session"), hasMore: false, beforeCursor: null }); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "next Session");
    earlier({ ...page("obsolete"), messages: [user("obsolete", 0)], hasMore: false, beforeCursor: null });
    await pending; await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "next Session");
    assert.equal((await h.read()).earlierError, null);
  } finally { await h.dispose(); }
});

test("a rejected restore remains failed through cached pages and command transcripts until explicit recovery succeeds", async () => {
  const h = harness();
  const cached = { ...page("cached original"), beforeCursor: "older", hasMore: true };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(cached); await h.act(() => {});
    (await h.read()).retry(); await h.act(() => {});
    h.failures.at(-1)!(new Error("original connection close still failed"));
    h.requests.shift(); await h.act(() => {});
    const failure = (await h.read()).history;
    const error = (await h.read()).readError;
    assert.equal(failure?.kind, "unavailable");
    assert.ok(error);

    hooks.focus(); await h.act(() => {});
    assert.equal(h.requests.length, 0);
    assert.deepEqual((await h.read()).history, failure);
    assert.equal((await h.read()).readError, error);

    await emit("sdable-projection-invalidated", { projectId: "project", revision: getProjectionSignal().revision + 1, domain: "session", resourceId: "session" });
    await h.act(() => {});
    assert.equal(h.requests.length, 0);
    assert.deepEqual((await h.read()).history, failure);

    await withSessionTranscript(h.args.projectScope, h.args.session,
      async () => ({ session: h.args.session, transcript: cached }));
    assert.deepEqual((await h.read()).history, failure);
    assert.equal((await h.read()).readError, error);

    const earlier = (await h.read()).loadEarlier(); await h.act(() => {});
    assert.equal(h.calls.at(-1)![1], "older");
    h.requests.shift()!({ ...cached, messages: [user("old", 0)], beforeCursor: null, hasMore: false });
    await earlier;
    assert.deepEqual((await h.read()).history, failure);
    assert.equal((await h.read()).readError, error);
    assert.equal((await h.read()).events[0]!.eventId, "old");

    (await h.read()).retry(); await h.act(() => {});
    assert.equal(restores(h.calls.at(-1)!), true);
    h.requests.shift()!(page("restored original", 2)); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
    assert.ok(h.calls.every(([id]) => id === "session"));
  } finally { await h.dispose(); }
});

test("an explicit restore failure page outranks a concurrent cached command transcript", async () => {
  const h = harness();
  const cached = page("cached original");
  const failed: AgentEventPage = { ...cached, history: { kind: "unavailable", reason: "original close refused", retryable: true } };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(cached); await h.act(() => {});
    (await h.read()).retry(); await h.act(() => {});
    await withSessionTranscript(h.args.projectScope, h.args.session,
      async () => ({ session: h.args.session, transcript: cached }));
    h.requests.shift()!(failed); await h.act(() => {});
    assert.deepEqual((await h.read()).history, failed.history);
    hooks.focus(); await h.act(() => {});
    assert.equal(h.requests.length, 0);
    assert.deepEqual((await h.read()).history, failed.history);
    (await h.read()).retry(); await h.act(() => {});
    h.requests.shift()!(page("original recovered", 2)); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
  } finally { await h.dispose(); }
});

test("queue admission without a transcript preserves the existing history", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("existing history")); await h.act(() => {});
    const before = (await h.read()).events;
    const result = await withSessionTranscript(h.args.projectScope, h.args.session,
      async () => ({ session: h.args.session, eventCount: 1 }));
    assert.equal(result.eventCount, 1);
    assert.deepEqual((await h.read()).events, before);
  } finally { await h.dispose(); }
});

test.each([false, true])("准入拒绝结算历史请求并保留原窗口：cached=%s", async cached => {
  const h = harness();
  const rejection = { kind: "notAdmitted", reason: "applicationClosing" } as const;
  try {
    await h.render(); await h.act(() => {});
    if (cached) {
      h.requests.shift()!(page("有效窗口")); await h.act(() => {});
      const before = (await h.read()).events;
      (await h.read()).retry();
      assert.equal((await h.read()).history?.kind, "loaded");
      assert.equal((await h.read()).events, before);
    }
    h.requests.shift(); h.failures.at(-1)!(rejection); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "unavailable");
    assert.equal((await h.read()).readError, rejection, "准入拒绝保留原身份，不转换为系统失败");
    if (cached) assert.equal((await h.read()).events[0]?.content, "有效窗口");
    const calls = h.calls.length;
    hooks.focus(); hooks.visibility(); await h.act(() => {});
    assert.equal(h.calls.length, calls, "拒绝不产生自动重试");
    (await h.read()).retry();
    h.requests.shift()!(page("显式恢复", 2)); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
  } finally { await h.dispose(); }
});

test.each([false, true])("过期代次结算读取并保留已观察内容：cached=%s", async cached => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    if (cached) {
      h.requests.shift()!({ ...page("有效窗口", 3), beforeCursor: "older", hasMore: true }); await h.act(() => {});
      (await h.read()).retry();
    } else {
      await hooks.update(append("实时内容", 0, { historySnapshotGeneration: 3 })); h.frame();
    }
    const before = (await h.read()).events;
    h.requests.shift()!(page("过期内容", 2)); await h.act(() => {});
    if (cached) {
      assert.equal((await h.read()).events, before, "A page older than the current snapshot keeps the observed window");
      assert.equal((await h.read()).hasMore, true);
    } else {
      assert.equal((await h.read()).events[0]?.content, "过期内容", "The page is the authoritative baseline for its generation");
      assert.equal((await h.read()).hasMore, false);
    }
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
    (await h.read()).retry(); h.requests.shift()!(page("当前内容", 3)); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
  } finally { await h.dispose(); }
});

test.each(["stale", "notAdmitted"] as const)("旧请求先结算不撤销新请求等待或流式缓冲：%s", async outcome => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const oldPage = h.requests.shift()!, oldFailure = h.failures.at(-1)!;
    (await h.read()).retry();
    await hooks.update(append("增量", 0, { historySnapshotGeneration: 3 })); h.frame();
    if (outcome === "stale") oldPage(page("旧请求", 1));
    else oldFailure({ kind: "notAdmitted", reason: "applicationClosing" });
    await h.act(() => {});
    assert.equal((await h.read()).readError, null);
    assert.equal((await h.read()).history, null, "新请求仍在途，不由旧请求结算");
    h.requests.shift()!(page("新请求", 3)); await h.act(() => {});
    assert.equal((await h.read()).events[0]?.content, "新请求增量");
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
  } finally { await h.dispose(); }
});

test("结构化占用保留原会话可读内容，焦点不回读，显式读取成功才清除当前诊断", async () => {
  const h = harness();
  const cached = page("已读内容");
  const blocked: AgentEventPage = { ...cached, history: { kind: "unavailable", reason: "Provider rejection", retryable: true },
    historyError: { code: 30101, message: "Provider rejection", data: { errorId: "occupied-history", sessionAccessBlocked: { reason: "inUse" }, reportable: false } } };
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(cached); await h.act(() => {});
    (await h.read()).retry(); await h.act(() => {}); h.requests.shift()!(blocked); await h.act(() => {});
    const diagnostic = (await h.read()).readError;
    assert.ok(diagnostic);
    assert.equal((await h.read()).events[0]?.content, "已读内容");
    const callsBeforeFocus = h.calls.length;
    hooks.focus(); await h.act(() => {});
    assert.equal(h.calls.length, callsBeforeFocus);
    assert.equal(h.requests.length, 0);
    assert.equal((await h.read()).readError, diagnostic);
    assert.equal((await h.read()).history?.kind, "unavailable");
    assert.equal((await h.read()).events[0]?.content, "已读内容");
    (await h.read()).retry(); await h.act(() => {});
    assert.equal(restores(h.calls.at(-1)!), true);
    h.requests.shift()!(page("释放后的原会话", 2)); await h.act(() => {});
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).readError, null);
    assert.equal((await h.read()).events[0]?.content, "释放后的原会话");
    assert.ok(h.calls.every(([id]) => id === "session"));
  } finally { await h.dispose(); }
});
