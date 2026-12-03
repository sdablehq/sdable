import { planRecord } from "../chat/definitionPlanTestFixtures.ts";
import { emitProjectionSignal, hooks, harness, assistant, user, page, reading, deliverTranscript } from "./useAgentHistory.fixture.test";
import { createProjectStore } from "../../state/project/projectStore";
import { assert } from "vitest";
import { test } from "vitest";
import type { AgentEventPage, AgentSession, DefinitionSaveCommand } from "../../types/session.ts";
import { emptyQueueFeedback, retainSubmissionFeedback, updateSubmission } from "../../state/project/sessionQueueFeedback";
import { projectQueueTranscript } from "../chat/useQueueTranscript";

test("Host 确认追加后，打开的聊天用已提交的正文和边界接替临时气泡", async () => {
  const h = harness();
  const turnId = "follow-up";
  const eventId = `user:${turnId}`;
  const queue = { paused: false, error: null, messages: [] };
  const timeline = async () => projectQueueTranscript(h.args.projectScope.store.getState().sessions.queueFeedback.session ?? emptyQueueFeedback,
    queue, (await h.read()).events, "zh-CN", []);
  try {
    await h.render(); await h.act(() => {});
    const initial = { ...page("A"), messages: [assistant("A")], steeringBoundaries: [] };
    h.requests.shift()!(initial); await h.act(() => {});
    retainSubmissionFeedback(h.args.projectScope, "session", {
      turnId, input: { content: "S", images: [], model: "model", reasoningEffort: null, serviceTier: null,
        outputLocale: "zh-CN", permissionMode: "requestApproval" },
      phase: "accepted", error: null, timeline: true, steering: true,
      steeringPosition: { userEventId: eventId, assistantEventId: "assistant", parts: [{ partId: "p", textOffsetUtf16: 1 }] },
    });
    assert.equal((await timeline()).statuses.has(eventId), false);
    assert.equal((await timeline()).provisionalInputs[0]?.eventId, eventId);
    updateSubmission(h.args.projectScope, "session", turnId, item => ({ ...item, phase: "unknown" }));
    assert.equal((await timeline()).statuses.get(eventId), "追加结果待确认");
    updateSubmission(h.args.projectScope, "session", turnId, item => ({ ...item, phase: "accepted" }));
    await hooks.steeringCommitted("another-session");
    assert.equal(h.calls.length, 1);

    await hooks.steeringCommitted("session");
    assert.deepEqual(h.calls[1], ["session", null, 50, false, false, false]);
    await hooks.steeringCommitted("session");
    const confirmed = page("AB");
    confirmed.messages[1] = { ...user(eventId), content: "S" };
    confirmed.steeringBoundaries![0]!.userEventId = eventId;
    h.requests.shift()!(confirmed); await h.act(() => {});
    assert.equal((await timeline()).provisionalInputs.length, 0);
    assert.deepEqual(reading((await timeline()).events), ["A", "S", "B"]);
    assert.deepEqual(h.calls[2], ["session", null, 50, false, false, false]);
    h.requests.shift()!(structuredClone(confirmed)); await h.act(() => {});
    assert.equal((await timeline()).events.filter(event => event.eventId === eventId).length, 1);
    assert.equal(h.calls.length, 3);
  } finally { await h.dispose(); }
});

test("accepted page boundaries survive ordinary deltas, stale reads and same-page rereads", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); await h.render();
    h.requests.shift()!(page("A")); await h.act(() => {});
    const initial = (await h.read()).events;
    await hooks.update({ sessionId: "session", streamSessionId: "stream", historySnapshotGeneration: 1, eventId: "assistant",
      sequence: 1, revision: 1, partCount: 1, parts: [{ index: 0, part: assistant("B").parts[0]!, appendText: true }] });
    h.frame();
    assert.deepEqual(reading((await h.read()).events), ["A", "S", "B"]);
    assert.deepEqual((await h.read()).events[1]!.steeringBoundary, initial[1]!.steeringBoundary);
    const newer = page("ABC", 2, 2);
    await deliverTranscript(h, newer);
    assert.deepEqual(reading((await h.read()).events), ["AB", "S", "C"]);
    await deliverTranscript(h, structuredClone(newer));
    assert.deepEqual(reading((await h.read()).events), ["AB", "S", "C"]);
    assert.equal((await h.read()).events.filter(event => event.eventId === "S").length, 1);
  } finally { await h.dispose(); }
});

test("new snapshot generations clear old boundaries and switching Sessions fences late pages", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); await h.render();
    h.requests.shift()!(page("AB")); await h.act(() => {});
    const cold = { ...page("AB", 2), steeringBoundaries: [] };
    await deliverTranscript(h, cold);
    assert.equal((await h.read()).events[1]!.steeringBoundary, undefined);
    const sourceSession: AgentSession = h.args.session;
    h.args.session = { ...sourceSession, id: "other-session", providerSessionId: "other-provider" };
    assert.deepEqual((await h.render()).events, []);
    await deliverTranscript(h, page("foreign", 99), sourceSession);
    assert.deepEqual((await h.read()).events, []);
    await deliverTranscript(h, page("XY", 1));
    assert.deepEqual(reading((await h.read()).events), ["X", "S", "Y"]);

  } finally { await h.dispose(); }
});

test("pagination attaches only its own user boundaries while preserving already accepted ones", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); await h.render();
    const latest = page("ABC", 1, 2);
    latest.messages[1] = user("S2", 3);
    latest.steeringBoundaries![0]!.userEventId = "S2";
    latest.hasMore = true;
    latest.beforeCursor = "earlier";
    h.requests.shift()!(latest); await h.act(() => {});
    const loading = (await h.read()).loadEarlier();
    const earlier = page("ABC", 1, 1);
    earlier.messages = [user("S1", 0)];
    earlier.steeringBoundaries![0]!.userEventId = "S1";
    h.requests.shift()!(earlier); await loading;
    const events = (await h.read()).events;
    assert.deepEqual(reading(events), ["A", "S1", "B", "S2", "C"]);
    assert.equal(events.find(event => event.eventId === "S2")!.steeringBoundary!.parts[0]!.textOffsetUtf16, 2);
  } finally { await h.dispose(); }
});

test("同一Provider历史范围多消费者共享完整快照，在途读取结算后释放占用并保留窗口", async () => {
  const project = createProjectStore("project");
  const first = harness(project, true);
  let second: ReturnType<typeof harness> | undefined;
  const publications: ReturnType<typeof project.store.getState>["sessions"]["histories"][] = [];
  const unsubscribe = project.store.subscribe(state => publications.push(state.sessions.histories));
  try {
    await first.render(); await first.act(() => {});
    second = harness(project);
    await second.render(); await second.act(() => {});
    assert.equal(first.requests.length + second.requests.length, 2);
    const accepted = page("shared", 1, 3);
    accepted.definitionPlans = [planRecord("plan", "proposal")];
    (first.requests.shift() ?? second.requests.shift())!(accepted);
    (first.requests.shift() ?? second.requests.shift())!(page("shared", 1, 3));
    await second.act(() => {});
    assert.equal((await first.render()).events[0]!.content, "shared");
    assert.equal((await second.render()).events[0]!.content, "shared");
    const shared = (await second.render()).events;
    (await first.render()).reset();
    assert.equal((await second.render()).events, shared, "Navigation reset must not erase another Session consumer's snapshot");
    for (const histories of publications) for (const value of Object.values(histories)) {
      if (value.events.length) assert.equal(value.definitionPlans?.[0]?.currentProposalEventId, "proposal", "One page cannot publish partial new/old metadata");
    }
    await first.release();
    assert.equal(Object.keys(project.store.getState().sessions.histories).length, 1);
    await second.release();
    assert.equal(project.store.getState().sessions.retainedHistories.length, 1);
    assert.equal(project.canRelease(), true);
  } finally { unsubscribe(); await first.release(); await (second ?? first).dispose(); }
});

for (const outcome of ["success", "failure"] as const) for (const invalidation of ["none", "detached", "rejoined"] as const) {
  test(`pending latest history survives unmount and reentry: ${outcome}, invalidation=${invalidation}`, async () => {
    const project = createProjectStore("project");
    const first = harness(project);
    first.args.session = { ...first.args.session, sessionSpace: "principles" };
    const invalidate = () => {
      void emitProjectionSignal({
        reason: "invalidation", projectId: "project", sequence: 2, revision: 2, domain: "change", resourceId: null,
      });
    };
    let second: ReturnType<typeof harness> | undefined;
    try {
      await first.render(); await first.act(() => {});
      assert.equal(first.calls.length, 1);
      const response = first.requests.shift()!;
      await first.release();
      assert.equal(project.canRelease(), false, "The original pending read must keep its Project alive");
      if (invalidation === "detached") invalidate();
      second = harness(project);
      second.args.session = { ...second.args.session, sessionSpace: "principles" };
      await second.render(); await second.act(() => {});
      assert.equal(first.calls.length + second.calls.length, 1, "Reentry must reuse the pending read");
      if (invalidation === "rejoined") invalidate();
      assert.equal(first.calls.length + second.calls.length, 1, "Invalidation must join the pending read");
      if (outcome === "failure") first.failures.at(-1)!(new Error("history read locked"));
      else response(page("first"));
      await second.act(() => {});
      assert.equal(first.calls.length + second.calls.length, 2,
        "The attachment's own bounded latest read follows the joined read");
      if (outcome === "failure") {
        assert.equal((await second.render()).history?.kind, "unavailable");
        assert.ok((await second.render()).readError, "A queued reconciliation must not hide the original failure");
      } else assert.equal((await second.render()).events[0]!.content, "first");
      assert.equal(second.requests.length, 1);
      second.requests.shift()!(page("current", 2)); await second.act(() => {});
      assert.equal((await second.render()).events[0]!.content, "current");
      assert.equal((await second.render()).readError, null);
      assert.ok([...first.calls, ...second.calls].every(([sessionId]) => sessionId === "session"));
      await second.release();
      assert.equal(project.canRelease(), true);
      assert.equal(project.store.getState().sessions.retainedHistories.length, 1);
    } finally { await first.release(); await (second ?? first).dispose(); }
  });
}

for (const outcome of ["success", "failure"] as const) {
  test(`reentry supersedes an in-flight earlier query with its bounded latest read: ${outcome}`, async () => {
    const project = createProjectStore("project");
    const first = harness(project);
    let second: ReturnType<typeof harness> | undefined;
    try {
      await first.render(); await first.act(() => {});
      first.requests.shift()!({ ...page("latest"), hasMore: true, beforeCursor: "earlier" }); await first.act(() => {});
      const pending = (await first.render()).loadEarlier();
      const response = first.requests.shift()!;
      assert.deepEqual(first.calls[1], ["session", "earlier", 50, false, true, false]);
      await first.release();
      assert.equal(project.canRelease(), false);
      second = harness(project);
      await second.render(); await second.act(() => {});
      await (await second.render()).loadEarlier();
      assert.equal(first.calls.length + second.calls.length, 3,
        "Reentry issues its own latest read while the old cursor query is still in flight");
      assert.equal((await second.render()).loadingEarlier, true);
      if (outcome === "failure") first.failures.at(-1)!(new Error("earlier history locked"));
      else response({ ...page("earlier"), messages: [user("earlier", 0)], steeringBoundaries: [] });
      await pending; await second.act(() => {});
      assert.equal((await second.render()).loadingEarlier, false);
      second.requests.shift()!({ ...page("latest"), hasMore: true, beforeCursor: "earlier" }); await second.act(() => {});
      assert.equal((await second.render()).history?.kind, "loaded");
      assert.equal((await second.render()).readError, null);
      assert.equal((await second.render()).hasMore, true);
      assert.equal((await second.render()).earlierError, null);
      assert.deepEqual((await second.render()).events.map(event => event.eventId), ["assistant", "S"]);
      const retry = (await second.render()).loadEarlier();
      assert.deepEqual(second.calls.at(-1), ["session", "earlier", 50, false, true, false]);
      second.requests.shift()!({ ...page("earlier"), messages: [user("earlier", 0)], steeringBoundaries: [], hasMore: false, beforeCursor: null });
      await retry; await second.act(() => {});
      assert.equal((await second.render()).hasMore, false);
      assert.deepEqual((await second.render()).events.map(event => event.eventId), ["earlier", "assistant", "S"]);
      await second.release();
      assert.equal(project.canRelease(), true);
    } finally { await first.release(); await (second ?? first).dispose(); }
  });
}

test.each(["success", "failure"] as const)("related notifications never schedule prose recovery after %s", async outcome => {
  const h = harness();
  h.args.session = { ...h.args.session, sessionSpace: "principles" };
  try {
    await h.render(); await h.act(() => {});
    const first = h.requests.shift()!, reject = h.failures.at(-1)!;
    for (let revision = 1; revision <= 3; revision++) {
      void emitProjectionSignal({ reason: "invalidation", projectId: "project", sequence: revision,
        revision, domain: "session", resourceId: "session" });
    }
    assert.deepEqual(h.calls, [["session", null, 50, false, true, false]], "Ordinary updates must not replace an identical pending query");
    if (outcome === "success") first(page("old"));
    else reject(new Error("old latest read failed"));
    await h.act(() => {});
    assert.equal(h.calls.filter(call => call[5] === false).length, 1);
    for (const response of h.requests.splice(0)) response(page("governance")); await h.act(() => {});
    if (outcome === "failure") assert.ok((await h.read()).readError);
    else assert.equal((await h.read()).events[0]!.content, "old");
  } finally { await h.dispose(); }
});

test.each(["success", "failure"] as const)("explicit history retry isolates the superseded latest %s", async outcome => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {});
    const older = h.requests.shift()!, reject = h.failures.at(-1)!;
    (await h.read()).retry();
    assert.deepEqual(h.calls, [["session", null, 50, false, true, false], ["session", null, 50, true, true, false]]);
    h.requests.shift()!(page("retry", 2)); await h.act(() => {});
    if (outcome === "success") older(page("stale"));
    else reject(new Error("superseded latest read failed"));
    await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "retry");
    assert.equal((await h.read()).readError, null);
    assert.equal(h.calls.length, 2);
  } finally { await h.dispose(); }
});

for (const read of ["cursor"] as const) {
  test.each(["success", "failure"] as const)(`${read} preserves newer command metadata after an older read %s`, async outcome => {
    const h = harness();
    try {
      await h.render(); await h.act(() => {});
      const latest = { ...page("initial"), messages: [{ ...assistant("initial"), sequence: 10 }, user("S", 20)], hasMore: true, beforeCursor: "earlier:1" };
      h.requests.shift()!(latest); await h.act(() => {});
      const view = await h.render();
      const pending = view.loadEarlier();
      const resolve = h.requests.shift()!, reject = h.failures.at(-1)!;
      const command: DefinitionSaveCommand = {
        commandId: "save", eventId: "human", actionExecutionId: "action", changeId: null,
        lastError: null, basis: { changeRevision: 1, workspaceHead: "head" },
        proposal: { eventId: "proposal:new", fingerprint: "proposal:fixture",
          review: { version: 1, locale: "en-US", description: "Original proposal", documents: { proposal: "", design: "", tasks: "", specs: [] } } },
      };
      const commandPage: AgentEventPage = {
        ...latest, messages: [{ ...assistant("command"), sequence: 10 }, user("S", 20)], governanceEvents: [user("saved", 30)],
        definitionPlans: [planRecord("plan:fixture", "proposal:new", { fingerprint: "fingerprint:" + "proposal:new" })], definitionSaveCommands: [command],
        definitionSaveResults: [{ command, action: null, result: null, createdChange: null, error: null }],
      };
      await deliverTranscript(h, commandPage);
      if (read === "cursor") {
        void (await h.read()).loadEarlier();
        assert.equal(h.calls.length, 2, "Command publication must not release an unsettled physical cursor read");
        assert.equal((await h.read()).loadingEarlier, true);
      }
      if (outcome === "success") resolve({ ...page("obsolete"), messages: [user("earlier", 9)],
        definitionPlans: [planRecord("plan:fixture", "proposal:old", { fingerprint: "fingerprint:" + "proposal:old" })], hasMore: true, beforeCursor: "earlier:2" });
      else reject(new Error("obsolete history read failed"));
      await pending; await h.act(() => {});
      const state = await h.render();
      assert.equal(state.history?.kind, "loaded");
      assert.equal(state.readError, null);
      assert.equal(state.definitionPlans?.[0]?.currentProposalEventId ?? null, null, "A command transcript never supplies Definition material");
      assert.deepEqual(state.definitionSaveCommands, []);
      assert.deepEqual(state.definitionSaveResults, []);
      assert.deepEqual(state.governanceEvents, []);
      assert.equal(state.loadingEarlier, false);
      assert.equal(state.hasMore, true);
      assert.equal(state.events.find(event => event.eventId === "assistant")?.content, "command");
      if (outcome === "success") assert.equal(state.events[0]!.eventId, "earlier");
      const next = state.loadEarlier();
      const cursor = read === "cursor" && outcome === "success" ? "earlier:2" : "earlier:1";
      assert.deepEqual(h.calls.at(-1), ["session", cursor, 50, false, true, false]);
      h.requests.shift()!({ ...commandPage, messages: [user("oldest", outcome === "success" ? 8 : 9)], hasMore: false, beforeCursor: null });
      await next;
      assert.equal((await h.read()).loadingEarlier, false);
      assert.equal((await h.read()).hasMore, false);
      assert.equal((await h.read()).events[0]!.eventId, "oldest");
    } finally { await h.dispose(); }
  });
}
