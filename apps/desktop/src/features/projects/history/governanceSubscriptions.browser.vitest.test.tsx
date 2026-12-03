import { planRecord } from "../../chat/definitionPlanTestFixtures.ts";
import { emitProjectionSignal, hooks, harness, page } from "../useAgentHistory.fixture.test";
import { assert } from "vitest";
import { test, vi } from "vitest";
import type { transformCallback } from "@tauri-apps/api/core";
import type { ProjectionSignal } from "../../../actions/subscriptions";
import type { SessionRealtimeEvent } from "../../../types/sessionRealtime";
import type { SessionEvent } from "../../../types/session";

const invalidation: ProjectionSignal = { sequence: 2, revision: 2, projectId: "project",
  reason: "invalidation", domain: "session", resourceId: "session" };
const signal = (patch: Partial<ProjectionSignal>) => {
  return emitProjectionSignal({ ...invalidation, ...patch });
};
const realtime = (patch: Partial<SessionRealtimeEvent>) => {
  return hooks.realtime({ epoch: "e", sequence: 2,
    kind: "interaction", projectId: "project", sessionId: "other", changeId: "change",
    entityId: "interaction", payload: { sessionId: "other" }, ...patch });
};

test.each([
  ["普通 Session invalidation", () => signal({})],
  ["Change coordinator-only", () => signal({ domain: "change", resourceId: "change", coordinatorOnly: true })],
  ["Change 目标状态更新", () => signal({ domain: "change", resourceId: "change" })],
  ["未知范围高水位对账", () => signal({ domain: null, projectId: null, resourceId: null })],
  ["同 Change 其他 Session interaction", () => realtime({})],
  ["父 envelope 中其他 child interaction", () => realtime({ sessionId: "session", payload: { sessionId: "other-child" } })],
  ["同 Change 其他 Session definition", () => realtime({ kind: "definition" })],
  ["无关 child 更新", () => {
    return hooks.subagent({ parentSessionId: "other", sessionId: "other-child" });
  }],
] as const)("无关通知保持材料、资格及正文请求计数：%s", async (_name, notify) => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, subject: { kind: "change", changeId: "change" } };
  let qualifications = 0;
  const previous = hooks.qualify;
  hooks.qualify = async (_sessionId, proposalEventId) => {
    qualifications += 1;
    return { proposalEventId, fingerprint: `fingerprint:${proposalEventId}`, state: "eligible",
      reason: null, basis: "basis", diagnostics: [] };
  };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })] });
    h.requests.shift()!(page("prose")); await h.act(() => {});
    assert.equal(qualifications, 1);
    const before = await h.render();
    await notify(); await h.act(() => {});
    assert.equal(h.calls.length, 2, "只保留进入会话时的材料读取与正文读取");
    assert.equal(qualifications, 1);
    assert.equal((await h.read()).events, before.events);
    assert.equal((await h.read()).definitionPlans, before.definitionPlans);
    assert.equal((await h.read()).materialRead, before.materialRead);
  } finally { hooks.qualify = previous; await h.dispose(); }
});

test.each([
  ["本 Session 精确发布", { sessionId: "session" }],
  ["本 Change 独立材料发布", { sessionId: null }],
] as const)("所属材料发布继续更新最新方案：%s", async (_name, scope) => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, subject: { kind: "change", changeId: "change" } };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "old", { fingerprint: "fingerprint:" + "old" })] });
    h.requests.shift()!(page("prose")); await h.act(() => {});
    realtime({ kind: "definition", ...scope, entityId: "proposal:new", payload: {
      sessionRevision: 2, changeRevision: 2, cause: "revisionProjection", materialRef: "proposal:new",
    } });
    await h.act(() => {});
    assert.equal(h.calls.length, 3);
    assert.equal(h.calls.at(-1)![0], "session");
    assert.equal(h.calls.at(-1)![5], undefined);
    h.requests.shift()!({ ...page("updated"), definitionPlans: [planRecord("plan:fixture", "new", { fingerprint: "fingerprint:" + "new" })] }); await h.act(() => {});
    assert.equal((await h.read()).definitionPlans?.[0]?.currentProposalEventId, "new");
    assert.equal((await h.read()).events[0]!.content, "prose");
    realtime({ kind: "definition", sessionId: null, changeId: "other-change" }); await h.act(() => {});
    assert.equal(h.calls.length, 3);
  } finally { await h.dispose(); }
});

test("忽略通知不污染在途读取，多次所属材料发布只合并一次后续读取", async () => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, subject: { kind: "change", changeId: "change" } };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("initial materials")); h.requests.shift()!(page("prose")); await h.act(() => {});
    const pending = (await h.read()).refreshMaterials(); await h.act(() => {});
    const first = h.requests.shift()!;
    signal({});
    signal({ domain: "change", resourceId: "change", coordinatorOnly: true });
    realtime({});
    first({ ...page("current"), definitionPlans: [planRecord("plan:fixture", "current", { fingerprint: "fingerprint:" + "current" })] });
    assert.equal(await pending, null); await h.act(() => {});
    assert.equal(h.calls.length, 3);
    assert.equal((await h.read()).definitionPlans?.[0]?.currentProposalEventId, "current");

    const refreshed = (await h.read()).refreshMaterials(); await h.act(() => {});
    const superseded = h.requests.shift()!;
    await h.definition({ changeId: "change", sessionRevision: 2 });
    await h.definition({ changeId: "change", sessionRevision: 3 });
    superseded({ ...page("superseded"), definitionPlans: [planRecord("plan:fixture", "obsolete", { fingerprint: "fingerprint:" + "obsolete" })] }); await h.act(() => {});
    assert.equal(h.calls.length, 5);
    assert.equal((await h.read()).definitionPlans?.[0]?.currentProposalEventId, "current");
    h.requests.shift()!({ ...page("latest"), definitionPlans: [planRecord("plan:fixture", "latest", { fingerprint: "fingerprint:" + "latest" })] });
    assert.equal(await refreshed, null); await h.act(() => {});
    assert.equal((await h.read()).definitionPlans?.[0]?.currentProposalEventId, "latest");
    assert.equal(h.calls.filter(call => call[5] === false).length, 1);
  } finally { await h.dispose(); }
});

test.each([
  ["本 Session 普通 interaction", () => realtime({ sessionId: "session", payload: { sessionId: "session" } })],
  ["直接 child 状态", () => {
    return hooks.subagent({ parentSessionId: "session", sessionId: "child" });
  }],
] as const)("普通治理更新在可读方案存在时独立读取且合并事实：%s", async (_name, notify) => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, subject: { kind: "change", changeId: "change" } };
  let qualifications = 0;
  const previous = hooks.qualify;
  hooks.qualify = async (_sessionId, proposalEventId) => {
    qualifications += 1;
    return { proposalEventId, fingerprint: `fingerprint:${proposalEventId}`, state: "eligible",
      reason: null, basis: "basis", diagnostics: [] };
  };
  let readThrough: number | null = null;
  h.args.onGovernanceRead = async (_session, sequence) => { readThrough = sequence; };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })] });
    h.requests.shift()!(page("prose")); await h.act(() => {});
    const before = await h.render();
    await notify(); await h.act(() => {});
    assert.equal(h.calls.filter(call => call[5] !== false).length, 1, "普通治理通知不补读方案材料");
    assert.deepEqual(h.calls.at(-1), ["session", null, 50, false, false, false]);
    const answer: SessionEvent = { eventId: "user-input:answer", sequence: 4, kind: "systemNotice", source: "sdable", content: "answer", parts: [] };
    h.requests.shift()!({ ...page("ignored cached prose"), definitionPlans: [planRecord("plan:fixture", "unrelated", { fingerprint: "fingerprint:" + "unrelated" })], governanceEvents: [answer], governanceReadThroughSequence: 4 });
    await h.act(() => {});
    const after = await h.render();
    assert.equal(qualifications, 1);
    assert.equal(after.definitionPlans, before.definitionPlans);
    assert.equal(after.materialRead, before.materialRead);
    assert.equal(after.definitionPlans?.[0]?.currentProposalEventId, "proposal");
    assert.equal(after.governanceEvents.find(event => event.eventId === answer.eventId)?.content, "answer");
    assert.equal(after.events, before.events);
    assert.equal(readThrough, 4);
  } finally { hooks.qualify = previous; await h.dispose(); }
});

test("普通治理并发通知合并在途读取，独立材料请求仍接受自己的精确结果", async () => {
  const h = harness(undefined, true);
  const answer = (id: string): SessionEvent => ({ eventId: `user-input:${id}`, sequence: id === "first" ? 3 : 4,
    kind: "systemNotice", source: "sdable", content: id, parts: [] });
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })] });
    h.requests.shift()!(page("prose")); await h.act(() => {});
    const pending = (await h.read()).refreshMaterials(); await h.act(() => {});
    const material = h.requests.shift()!;
    realtime({ sessionId: "session", payload: { sessionId: "session" } }); await h.act(() => {});
    const ordinary = h.requests.shift()!;
    realtime({ sessionId: "session", payload: { sessionId: "session" } });
    realtime({ sessionId: "session", payload: { sessionId: "session" } });
    ordinary({ ...page("ignored prose"), governanceEvents: [answer("first")] }); await h.act(() => {});
    assert.equal(h.calls.length, 5, "多次在途通知只增加一个 ordinary 后续请求");
    material({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })] });
    assert.equal(await pending, null); await h.act(() => {});
    h.requests.shift()!({ ...page("ignored prose"), governanceEvents: [answer("second")] }); await h.act(() => {});
    const current = await h.render();
    assert.equal(current.definitionPlans?.[0]?.currentProposalEventId, "proposal");
    assert.equal(current.events[0]!.content, "prose");
    assert.equal(current.governanceEvents.filter(event => event.eventId.startsWith("user-input:")).length, 2);
    assert.equal(h.calls.filter(call => call[5] !== false).length, 2, "ordinary 通知不使材料请求追加读取");
  } finally { await h.dispose(); }
});

test("普通治理读取失败沿已有诊断和显式恢复结算，保留可读方案", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan:fixture", "proposal", { fingerprint: "fingerprint:" + "proposal" })] });
    h.requests.shift()!(page("prose")); await h.act(() => {});
    const before = await h.render();
    realtime({ sessionId: "session", payload: { sessionId: "session" } }); await h.act(() => {});
    h.requests.shift();
    h.failures.at(-1)!(new Error("ordinary governance unavailable")); await h.act(() => {});
    assert.ok((await h.read()).readError);
    assert.equal((await h.read()).events, before.events);
    assert.equal((await h.read()).definitionPlans, before.definitionPlans);
    assert.equal((await h.read()).materialRead, before.materialRead);
    await h.act(() => {}); assert.equal(h.calls.length, 3, "失败不自动重试");
    (await h.read()).retry(); await h.act(() => {});
    assert.equal(h.calls.length, 4);
    h.requests.shift()!(page("explicitly recovered prose", 2)); await h.act(() => {});
    assert.equal((await h.read()).readError, null);
    assert.equal((await h.read()).history?.kind, "loaded");
    assert.equal((await h.read()).definitionPlans, before.definitionPlans);
    assert.equal(h.calls.filter(call => call[5] !== false).length, 1);
  } finally { await h.dispose(); }
});

test("普通治理在途读取持有原 owner，停止后通知不继续读取", async () => {
  const h = harness(undefined, true);
  const { __TAURI_INTERNALS__: tauri } = window as unknown as {
    __TAURI_INTERNALS__: { transformCallback: typeof transformCallback };
  };
  const register = tauri.transformCallback;
  let takeDelivery!: (resume: () => void) => void;
  const delivery = new Promise<() => void>(resolve => { takeDelivery = resolve; });
  vi.spyOn(tauri, "transformCallback").mockImplementation((callback, once) => register((event: unknown) => {
    const payload = (event as { payload?: SessionRealtimeEvent } | undefined)?.payload;
    if (payload?.entityId === "late-interaction") takeDelivery(() => callback?.(event));
    else callback?.(event);
  }, once));
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("materials")); h.requests.shift()!(page("prose")); await h.act(() => {});
    await realtime({ sessionId: "session", payload: { sessionId: "session" } }); await h.act(() => {});
    const pending = h.requests.shift()!;
    await realtime({ sequence: 3, sessionId: "session", changeId: null, entityId: "late-interaction", payload: { sessionId: "session" } });
    const resume = await delivery;
    await h.release();
    assert.equal(h.args.projectScope.canRelease(), false);
    resume();
    pending(page("ordinary facts")); await h.act(() => {});
    assert.equal(h.args.projectScope.canRelease(), true);
    assert.equal(h.calls.length, 3);
  } finally { await h.dispose(); }
});
