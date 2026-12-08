import { emitProjectionSignal, hooks, harness, assistant, user, page } from "./useAgentHistory.fixture.test";
import { assert, expect } from "vitest";
import { test } from "vitest";
import type { ProjectionSignal } from "../../actions/subscriptions";
import type { AgentEventPage, AgentSession, DefinitionQualification, SessionEvent } from "../../types/session.ts";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { withSessionTranscript } from "./history/historyReader.ts";

test("governance owner reads materials on visibility and Definition facts without rereading Provider prose", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    for (const request of h.requests.splice(0)) request(page("initial")); await h.act(() => {});
    const emit = emitProjectionSignal;
    const base = { sequence: 2, revision: 2, projectId: "project", reason: "invalidation" as const };
    for (const signal of [
      { ...base, domain: "session", resourceId: "other" },
      { ...base, domain: "session", resourceId: "session" },
      { ...base, domain: "change", resourceId: "other" },
      { ...base, domain: "preview", resourceId: null },
      { ...base, projectId: "other", domain: "session", resourceId: "session" },
    ] as ProjectionSignal[]) emit(signal);
    await h.definition({ sessionId: "other" }); await h.act(() => {});
    assert.equal(h.calls.length, 2);
    for (const signal of [
      { ...base, domain: null, resourceId: null, reason: "visibility" },
    ] as ProjectionSignal[]) {
      await emit(signal); await h.act(() => {});
      assert.equal(h.calls.at(-1)![5], undefined);
      h.requests.shift()!(page("material")); await h.act(() => {});
    }
    await h.definition(); await h.act(() => {}); h.requests.shift()!(page("material")); await h.act(() => {});
    assert.equal(h.calls.filter(call => call[5] === false).length, 1);
    assert.equal((await h.read()).events[0]!.content, "initial");
  } finally { await h.dispose(); }
});

test("material owner drains a Definition publication during a pending read and returns its actual error", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    for (const request of h.requests.splice(0)) request(page("initial"));
    await h.act(() => {});
    const result = (await h.read()).refreshMaterials(); await h.act(() => {});
    const first = h.requests.shift()!;
    await h.definition(); await h.act(() => {});
    first(page("obsolete")); await h.act(() => {});
    assert.equal(h.calls.filter(call => call[5] !== false).length, 3, "The dirty publication produces one material follow-up");
    const failure = new Error("material unavailable");
    h.failures.at(-1)!(failure);
    const error = await result; await h.act(() => {});
    assert.ok(error);
    assert.equal((await h.read()).materialRead.error, error);
    assert.equal(h.calls.length, 4, "Failure without another publication does not retry");
  } finally { await h.dispose(); }
});

test("active material refresh fences a pending snapshot and waits for its follow-up", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    const old = h.requests.shift()!, history = h.requests.shift()!;
    const pending = (await h.read()).refreshMaterials();
    history(page("prose")); old({ ...page("old"), definitionPlans: [planRecord("plan", "old")] }); await h.act(() => {});
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), null);
    assert.equal(h.calls.length, 3);
    h.requests.shift()!({ ...page("new"), definitionPlans: [planRecord("plan", "new")] });
    assert.equal(await pending, null);
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "new");
  } finally { await h.dispose(); }
});

test("refreshes before the material request starts share its new snapshot", async () => {
  const h = harness(undefined, true);
  try {
    const refreshed: Promise<unknown>[] = [];
    await h.render(view => {
      refreshed.push(view.refreshMaterials(), view.refreshMaterials());
    });
    const [first, second] = refreshed;
    await h.act(() => {});
    for (const request of h.requests.splice(0)) request(page("current"));
    assert.equal(await first, null);
    assert.equal(await second, null);
    await h.act(() => {});
    assert.equal(h.calls.length, 2);
  } finally { await h.dispose(); }
});

test("independent governance events arrive without a prose recovery", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("materials"), definitionPlans: [planRecord("plan", "proposal")] });
    h.requests.shift()!(page("initial")); await h.act(() => {});
    const before = h.calls.length;
    await emitProjectionSignal({ reason: "visibility", projectId: null,
      sequence: 2, revision: 2, domain: null, resourceId: null });
    await h.act(() => {});
    const answer: SessionEvent = { eventId: "user-input:answer", sequence: 4, kind: "systemNotice", source: "sdable", content: "answer", parts: [] };
    h.requests.shift()!({ ...page("material"), governanceEvents: [answer], definitionPlans: [planRecord("plan", "proposal")] }); await h.act(() => {});
    assert.equal((await h.read()).governanceEvents.some(event => event.eventId === answer.eventId), true);
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal");
    assert.equal(h.calls.length, before + 1);
    assert.equal(h.calls.filter(call => call[5] === false).length, 1);
  } finally { await h.dispose(); }
});

test("a late material page retains an ordinary answer observed by a newer prose read", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, prose = h.requests.shift()!;
    const answer: SessionEvent = { eventId: "user-input:answer", sequence: 4, kind: "systemNotice", source: "sdable", content: "answer", parts: [] };
    prose({ ...page("prose"), governanceEvents: [answer] }); await h.act(() => {});
    material({ ...page("material"), definitionPlans: [planRecord("plan", "proposal")] }); await h.act(() => {});
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal");
    assert.equal((await h.read()).governanceEvents.some(event => event.eventId === answer.eventId), true);
  } finally { await h.dispose(); }
});

test("delegated result enrichment survives a late older material page", async () => {
  const h = harness(undefined, true);
  const result = (digest: string | null): SessionEvent => ({ eventId: "delegation-result:child-turn", sequence: 4,
    kind: "systemNotice", source: "delegated", parts: [], content: JSON.stringify({ id: "delegation-result:child-turn",
      sequence: 4, sourceSessionId: "child", sourceTurnId: "child-turn", targetSessionId: "session",
      kind: { result: { parent_turn_id: "parent-turn", child_turn_id: "child-turn", status: "completed", error: null, delivery_digest: digest } } }) });
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, initial = h.requests.shift()!;
    material({ ...page("material"), governanceEvents: [result(null)] }); initial(page("initial")); await h.act(() => {});
    await hooks.subagent({ parentSessionId: "other", sessionId: "other-child" });
    await h.act(() => {}); assert.equal(h.calls.length, 2);
    await hooks.subagent({ parentSessionId: "session", sessionId: "child" });
    await h.act(() => {});
    assert.deepEqual(h.calls.at(-1), ["session", null, 50, false, false, false]);
    h.requests.shift()!({ ...page("material"), governanceEvents: [result("sha256:abc")] }); await h.act(() => {});
    const stale = (await h.read()).refreshMaterials(); await h.act(() => {});
    h.requests.shift()!({ ...page("stale material"), governanceEvents: [result(null)] }); await stale;
    assert.equal(h.calls.filter(call => call[4] !== false).length, 1, "Only the initial request restores Provider history");
    assert.equal((await h.read()).governanceEvents.find(event => event.eventId === "delegation-result:child-turn")?.content, result("sha256:abc").content);
  } finally { await h.dispose(); }
});

test("earlier prose page restores an answer without replacing proposal state", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal")] });
    h.requests.shift()!({ ...page("latest"), hasMore: true, beforeCursor: "older" }); await h.act(() => {});
    const pending = (await h.read()).loadEarlier();
    const answer: SessionEvent = { eventId: "user-input:older", sequence: 0, kind: "systemNotice", source: "sdable", content: "answer", parts: [] };
    h.requests.shift()!({ ...page("older"), messages: [user("older", 0)], steeringBoundaries: [], governanceEvents: [answer] }); await pending;
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal");
    assert.equal((await h.read()).governanceEvents.some(event => event.eventId === answer.eventId), true);
    assert.equal(h.calls.at(-1)![5], false);
  } finally { await h.dispose(); }
});

function exactProposal(proposalEventId = "proposal:1") {
  return planRecord("plan:" + proposalEventId, proposalEventId, { fingerprint: "fingerprint:" + proposalEventId,
    review: { version: 1, locale: "en-US", title: "Proposal", description: "exact proposal text",
      documents: { proposal: "Proposal", design: "Design", tasks: "Tasks", specs: [] } } });
}

test("exact material renders before qualification and a revision publication keeps the prior target qualification marked stale", async () => {
  const h = harness(undefined, true);
  let qualifyCalls = 0;
  let resolveQualification!: (qualification: DefinitionQualification) => void;
  hooks.qualify = async (_sessionId: string, _proposalEventId: string) => {
    qualifyCalls += 1;
    return new Promise<DefinitionQualification>(resolve => { resolveQualification = resolve; });
  };
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, history = h.requests.shift()!;
    history(page("history"));
    material({ ...page("material"), definitionPlans: [exactProposal()] });
    await h.act(() => {});
    const pending = await h.render();
    assert.equal(pending.definitionPlans[0]!.review!.description, "exact proposal text", "Exact text is readable before qualification");
    assert.equal(pending.definitionPlans[0]!.reviewReason, "qualification-checking");
    assert.equal(qualifyCalls, 1);
    resolveQualification({ proposalEventId: "proposal:1", fingerprint: "fingerprint:proposal:1", state: "eligible", reason: null, basis: "basis:1", diagnostics: [] });
    await h.act(() => {});
    const settled = await h.render();
    assert.equal(settled.definitionPlans[0]!.review!.description, "exact proposal text");
    assert.equal(settled.definitionPlans[0]!.reviewReason, null);
    await h.definition({ cause: "revisionProjection" }); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [exactProposal()] });
    await h.act(() => {});
    const cached = await h.render();
    assert.equal(qualifyCalls, 1, "The revision publication does not requalify the cached project target");
    assert.equal(cached.definitionPlans[0]!.qualificationStale, true);
    assert.equal(cached.definitionPlans[0]!.review!.description, "exact proposal text");
  } finally { await h.dispose(); }
});

test("explicit material refresh re-verifies the exact proposal and restores a recovered target", async () => {
  const h = harness(undefined, true);
  let qualifyCalls = 0;
  hooks.qualify = async (_sessionId: string, proposalEventId: string): Promise<DefinitionQualification> => {
    qualifyCalls += 1;
    return qualifyCalls === 1
      ? { proposalEventId, fingerprint: "fingerprint:proposal:1", state: "unavailable", reason: "target-conflict", basis: "basis:1", diagnostics: [{ message: "target changed" }] }
      : { proposalEventId, fingerprint: "fingerprint:proposal:1", state: "eligible", reason: null, basis: "basis:1", diagnostics: [] };
  };
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, history = h.requests.shift()!;
    history(page("history"));
    material({ ...page("material"), definitionPlans: [exactProposal()] });
    await h.act(() => {}); await h.act(() => {});
    const blocked = await h.render();
    assert.equal(blocked.definitionPlans[0]!.review!.description, "exact proposal text");
    assert.equal(blocked.definitionPlans[0]!.reviewReason, "target-conflict");
    assert.equal(qualifyCalls, 1);
    void (await h.read()).refreshMaterials();
    await h.act(() => {});
    const reread = h.requests.shift()!;
    reread({ ...page("material"), definitionPlans: [exactProposal()] });
    await h.act(() => {}); await h.act(() => {});
    const recovered = await h.render();
    assert.equal(qualifyCalls, 2, "An explicit refresh rechecks the exact proposal");
    assert.equal(recovered.definitionPlans[0]!.review!.description, "exact proposal text", "Recheck never replaces the opened text");
    assert.equal(recovered.definitionPlans[0]!.reviewReason, null);
  } finally { await h.dispose(); }
});

test("缺失登记、已失效和资格读取失败保留精确原因，显式复检恢复资格", async () => {
  const h = harness(undefined, true);
  let reads = 0;
  hooks.qualify = async (_projectId, proposalEventId): Promise<DefinitionQualification> => {
    reads++;
    const base = { proposalEventId, fingerprint: "fingerprint:proposal:1", basis: "basis:1", diagnostics: [] };
    if (reads === 1) return { ...base, fingerprint: null, state: "notApplicable", reason: "proposal-unavailable" };
    if (reads === 2) return { ...base, state: "notApplicable", reason: "not-current" };
    if (reads === 3) throw new Error("资格核对读失败");
    return { ...base, state: "eligible", reason: null };
  };
  try {
    await h.render(); await h.act(() => {});
    const material = { ...page("material"), definitionPlans: [exactProposal()] };
    const initial = h.requests.shift()!;
    h.requests.shift()!(page("history")); initial(material); await h.act(() => {});
    for (const reason of ["proposal-unavailable", "not-current", "qualification-read-failed", null]) {
      if (reason !== "proposal-unavailable") {
        const read = (await h.read()).refreshMaterials(); await h.act(() => {});
        h.requests.shift()!(material); await read; await h.act(() => {});
      }
      const plan = (await h.read()).definitionPlans[0]!;
      expect(plan.reviewReason).toBe(reason);
      expect(plan.review?.description).toBe("exact proposal text");
      if (reason === "qualification-read-failed") expect(plan.diagnostics).toHaveLength(1);
    }
    expect(reads).toBe(4);
  } finally { await h.dispose(); }
});

test("an in-flight qualification never swallows a new proposal or an explicit recheck", async () => {
  const h = harness(undefined, true);
  const pending: { proposal: string; resolve: (qualification: DefinitionQualification) => void }[] = [];
  hooks.qualify = async (_sessionId: string, proposalEventId: string) =>
    new Promise(resolve => pending.push({ proposal: proposalEventId, resolve }));
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, history = h.requests.shift()!;
    history(page("history"));
    material({ ...page("material"), definitionPlans: [exactProposal("proposal:A")] });
    await h.act(() => {}); await h.act(() => {});
    assert.deepEqual(pending.map(item => item.proposal), ["proposal:A"]);
    await h.definition(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [exactProposal("proposal:B")] });
    await h.act(() => {}); await h.act(() => {});
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:B");
    assert.deepEqual(pending.map(item => item.proposal), ["proposal:A"], "The new proposal waits instead of being dropped");
    pending[0]!.resolve({ proposalEventId: "proposal:A", fingerprint: "fingerprint:proposal:A", state: "eligible", reason: null, basis: "basis:A", diagnostics: [] });
    await h.act(() => {}); await h.act(() => {});
    assert.deepEqual(pending.map(item => item.proposal), ["proposal:A", "proposal:B"], "The queued proposal is checked after the in-flight request");
    void (await h.read()).refreshMaterials(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [exactProposal("proposal:B")] });
    await h.act(() => {}); await h.act(() => {});
    pending[1]!.resolve({ proposalEventId: "proposal:B", fingerprint: "fingerprint:proposal:B", state: "eligible", reason: null, basis: "basis:B", diagnostics: [] });
    await h.act(() => {}); await h.act(() => {});
    assert.deepEqual(pending.map(item => item.proposal), ["proposal:A", "proposal:B", "proposal:B"], "The explicit recheck is not swallowed");
    pending[2]!.resolve({ proposalEventId: "proposal:B", fingerprint: "fingerprint:proposal:B", state: "eligible", reason: null, basis: "basis:B", diagnostics: [] });
    await h.act(() => {}); await h.act(() => {});
    const review = (await h.read()).definitionPlans.find(item => item.currentProposalEventId === "proposal:B")!;
    assert.equal(review.reviewReason, null);
  } finally { await h.dispose(); }
});

test("visible material consumer refreshes once for a matching Definition publication and ignores another Session", async () => {
  const h = harness(undefined, true);
  let release: (() => void) | undefined;
  try {
    await h.render(); await h.act(() => {});
    for (const request of h.requests.splice(0)) request(page("initial"));
    await h.act(() => {});
    release = (await h.read()).retainMaterials(); await h.act(() => {});
    h.requests.shift()!(page("retained")); await h.act(() => {});
    const before = h.calls.length;
    await h.definition({ sessionId: "other" }); await h.act(() => {});
    assert.equal(h.calls.length, before, "Another Session's material does not read this one");
    await h.definition(); await h.act(() => {});
    assert.equal(h.calls.filter(call => call[5] !== false).length, 3, "One matching publication produces one material read");
    h.requests.shift()!(page("updated")); await h.act(() => {});
    assert.equal(h.calls.length, before + 1);
  } finally { release?.(); await h.dispose(); }
});

test("Changes state and visibility preserve prose while materials remain independent", async () => {
  const h = harness(undefined, true);
  let release: (() => void) | undefined;
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] });
    h.requests.shift()!(page("initial")); await h.act(() => {});
    release = (await h.read()).retainMaterials(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] }); await h.act(() => {});
    for (const trigger of ["notification", "refresh", "visibility"] as const) {
      const proseCalls = h.calls.filter(call => call[5] === false).length;
      if (trigger === "notification") await emitProjectionSignal({ reason: "visibility", projectId: null, sequence: 2, revision: 2, domain: null, resourceId: null });
      if (trigger === "refresh") { h.args.refreshKey = "new event count"; await h.render(); }
      if (trigger === "visibility") hooks.visibility();
      await h.act(() => {});
      assert.equal(h.calls.filter(call => call[5] === false).length, proseCalls);
      if (trigger === "visibility") { h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] }); await h.act(() => {}); }
      assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:1");
    }
  } finally { release?.(); await h.dispose(); }
});

test("Changes recovery notification flushes pending stream without rereading materials", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] });
    h.requests.shift()!(page("A")); await h.act(() => {});
    const materialCount = h.calls.filter(call => call[5] !== false).length;
    await emitProjectionSignal({ reason: "visibility", projectId: null,
      sequence: 2, revision: 2, domain: null, resourceId: null });
    await h.act(() => {});
    assert.equal(h.calls.at(-1)![5], undefined);
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] }); await h.act(() => {});
    await hooks.update({ sessionId: "session", streamSessionId: "stream", historySnapshotGeneration: 1, eventId: "assistant",
      sequence: 1, revision: 1, partCount: 1, parts: [{ index: 0, part: assistant("B").parts[0]!, appendText: true }] });
    h.frame(); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "AB");
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:1");
    assert.equal(h.calls.filter(call => call[5] !== false).length, materialCount + 1);
  } finally { await h.dispose(); }
});

test("a Definition publication and a shared history invalidation each refresh only their own read", async () => {
  const h = harness(undefined, true);
  let release: (() => void) | undefined;
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] });
    h.requests.shift()!(page("initial")); await h.act(() => {});
    release = (await h.read()).retainMaterials(); await h.act(() => {});
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] }); await h.act(() => {});
    const before = h.calls.length;
    await h.definition(); await h.act(() => {});
    await emitProjectionSignal({ reason: "visibility", projectId: null,
      sequence: 2, revision: 2, domain: null, resourceId: null });
    await h.act(() => {});
    const calls = h.calls.slice(before);
    assert.equal(calls.length, 1);
    assert.equal(calls.filter(call => call[5] === false).length, 0);
    assert.equal(calls.filter(call => call[5] !== false).length, 1, "The Definition publication reads material only");
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] });
    await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "initial");
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:1");
    assert.equal(h.calls.length, before + 2);
    h.requests.shift()!({ ...page("material"), definitionPlans: [planRecord("plan", "proposal:1")] }); await h.act(() => {});
  } finally { release?.(); await h.dispose(); }
});

test.each(["materials-first", "history-first"] as const)("entry reads do not trigger an extra material read: %s", async order => {
  const h = harness(undefined, true);
  let release: (() => void) | undefined;
  try {
    await h.render(); await h.act(() => {});
    release = (await h.read()).retainMaterials();
    assert.equal(h.calls.length, 2);
    const materials = h.requests.shift()!, history = h.requests.shift()!;
    if (order === "materials-first") { materials(page("materials")); await h.act(() => {}); history(page("history")); }
    else { history(page("history")); await h.act(() => {}); materials(page("materials")); }
    await h.act(() => {});
    assert.equal(h.calls.length, 2);
  } finally { release?.(); await h.dispose(); }
});

test("non-Changes history preserves prose on recovery notification and refresh-key changes", async () => {
  const h = harness();
  try {
    h.args.session = { ...h.args.session, sessionSpace: "principles" };
    await h.render(); await h.act(() => {});
    assert.equal(h.calls.length, 1, "No independent proposal read");
    h.requests.shift()!(page("initial")); await h.act(() => {});
    await emitProjectionSignal({ reason: "visibility", projectId: null,
      sequence: 2, revision: 2, domain: null, resourceId: null });
    await h.act(() => {});
    assert.equal(h.calls.length, 2);
    h.requests.shift()!(page("governance")); await h.act(() => {});
    h.args.refreshKey = "changed"; await h.render(); await h.act(() => {});
    assert.equal(h.calls.length, 2);
    assert.equal((await h.read()).events[0]!.content, "initial");
  } finally { await h.dispose(); }
});

test("a command reserves material ownership before an older history read settles", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("initial"), definitionPlans: [planRecord("plan", "proposal:initial")] }); await h.act(() => {});
    const oldRead = h.requests.shift()!;
    let resolve!: (value: { session: AgentSession; transcript: AgentEventPage }) => void;
    const command = withSessionTranscript(h.args.projectScope, h.args.session,
      () => new Promise<{ session: AgentSession; transcript: AgentEventPage }>(done => { resolve = done; }));
    oldRead({ ...page("old prose"), definitionPlans: [planRecord("plan", "proposal:obsolete")] }); await h.act(() => {});
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:initial");
    resolve({ session: h.args.session, transcript: { ...page("command prose"), definitionPlans: [planRecord("plan", "proposal:command")] } });
    await command;
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:initial", "A Turn transcript never supplies Definition material");
    assert.equal((await h.read()).events[0]!.content, "command prose");
    assert.equal(h.calls.length, 2);
  } finally { await h.dispose(); }
});

test("a first-message command cannot replace materials read after its Session becomes visible", async () => {
  const h = harness(undefined, true);
  let resolve!: (value: { session: AgentSession; transcript: AgentEventPage }) => void;
  const command = withSessionTranscript(h.args.projectScope, null,
    () => new Promise<{ session: AgentSession; transcript: AgentEventPage }>(done => { resolve = done; }));
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!({ ...page("current"), definitionPlans: [planRecord("plan", "proposal:current")] }); await h.act(() => {});
    h.requests.shift()!(page("current")); await h.act(() => {});
    resolve({ session: h.args.session, transcript: { ...page("old command"), definitionPlans: [planRecord("plan", "proposal:obsolete")] } });
    await command;
    assert.equal(((await h.read()).definitionPlans[0]?.currentProposalEventId ?? null), "proposal:current");
    assert.equal(h.calls.length, 2, "A command without a material consumer does not start an extra read");
  } finally { await h.dispose(); }
});

test("an unsettled command retains its history owner after unmount and releases it on failure", async () => {
  const h = harness();
  try {
    await h.render(); await h.act(() => {}); h.requests.shift()!(page("initial")); await h.act(() => {});
    const failure = new Error("command failed");
    let reject!: (reason: unknown) => void;
    const command = withSessionTranscript(h.args.projectScope, h.args.session,
      () => new Promise<{ session: AgentSession; transcript: AgentEventPage }>((_resolve, fail) => { reject = fail; }));
    const failed = expect(command).rejects.toBe(failure);
    await h.release();
    assert.equal(h.args.projectScope.canRelease(), false);
    await emitProjectionSignal({ reason: "invalidation", projectId: "project", sequence: 2, revision: 2, domain: "session", resourceId: "session" });
    assert.equal(h.calls.length, 1);
    reject(failure); await failed; await h.act(() => {});
    assert.equal(h.args.projectScope.canRelease(), true);
    assert.equal(h.calls.length, 1);
  } finally { await h.dispose(); }
});

test("material failure survives the pending first Provider page until explicit material retry", async () => {
  const h = harness(undefined, true);
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, firstPage = h.requests.shift()!;
    material(page("initial governance")); await h.act(() => {});
    (await h.read()).retryMaterials(); await h.act(() => {});
    h.failures.at(-1)!(new Error("current material read failed")); h.requests.shift(); await h.act(() => {});
    const failure = (await h.read()).materialRead.error;
    assert.ok(failure);
    firstPage(page("first prose")); await h.act(() => {});
    assert.equal((await h.read()).events[0]!.content, "first prose");
    assert.equal((await h.read()).materialRead.error, failure);
    assert.equal(h.calls.length, 3);
    (await h.read()).retryMaterials(); await h.act(() => {});
    assert.equal((await h.read()).materialRead.error, failure);
    h.requests.shift()!(page("current")); await h.act(() => {});
    assert.equal((await h.read()).materialRead.error, null);
    assert.equal((await h.read()).materialRead.loading, false);
  } finally { await h.dispose(); }

});

for (const sessionSpace of ["changes", "principles", "specs"] as const) test(`Core interaction facts arrive while a prose increment belongs to another snapshot in ${sessionSpace}`, async () => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, sessionSpace };
  let readThrough: number | null = null;
  h.args.onGovernanceRead = async (_session, sequence) => { readThrough = sequence; };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("initial governance")); h.requests.shift()!(page("readable")); await h.act(() => {});
    const before = (await h.read()).events;
    await hooks.update({ sessionId: "session", streamSessionId: "stream", historySnapshotGeneration: 2, eventId: "assistant",
      sequence: 1, revision: 5, partCount: 1, parts: [{ index: 0, part: assistant("ignored").parts[0]!, appendText: true }] }); h.frame();
    const notify = (sessionId: string) => {
      return hooks.realtime({ epoch: "e", sequence: 2, kind: "interaction", projectId: "project",
        sessionId, changeId: null, entityId: "interaction", payload: {} });
    };
    await notify("other"); await h.act(() => {}); assert.equal(h.calls.length, 2);
    await notify("session"); await h.act(() => {});
    assert.deepEqual(h.calls.at(-1), ["session", null, 50, false, false, false], "Only the ordinary Core governance projection runs");
    const answer: SessionEvent = { eventId: "user-input:answer", sequence: 4, kind: "systemNotice", source: "sdable", content: "answer", parts: [] };
    h.requests.shift()!({ ...page("governance"), governanceEvents: [answer], governanceReadThroughSequence: 4 }); await h.act(() => {});
    assert.equal((await h.read()).visibleGovernanceEvents.find(event => event.eventId === answer.eventId)?.content, "answer");
    assert.equal(readThrough, 4);
    assert.equal((await h.read()).events, before);
    assert.equal(h.calls.filter(call => call[4] !== false).length, 1, "Only the initial request restores Provider history");
    assert.equal(h.calls.filter(call => call[5] !== false).length, 1, "Only the initial request reads Definition material");
  } finally { await h.dispose(); }
});

test("global child interaction matches its Core payload when the envelope belongs to the parent", async () => {
  const h = harness(undefined, true);
  h.args.session = { ...h.args.session, sessionSpace: null, parentSessionId: "parent" };
  try {
    await h.render(); await h.act(() => {});
    h.requests.shift()!(page("initial governance")); h.requests.shift()!(page("child prose")); await h.act(() => {});
    const before = (await h.read()).events;
    const notify = (target: string) => {
      return hooks.realtime({ epoch: "e", sequence: 3, kind: "interaction", projectId: "project",
        sessionId: "parent", changeId: null, entityId: "interaction", payload: { sessionId: target, processed: true } });
    };
    await notify("other-child"); await h.act(() => {}); assert.equal(h.calls.length, 2);
    await notify("session"); await h.act(() => {});
    assert.equal(h.calls.length, 3);
    assert.equal(h.calls.at(-1)![0], "session");
    assert.deepEqual(h.calls.at(-1), ["session", null, 50, false, false, false]);
    const answer: SessionEvent = { eventId: "user-input:child-answer", sequence: 4, kind: "systemNotice", source: "sdable", content: "child answer", parts: [] };
    h.requests.shift()!({ ...page("material"), governanceEvents: [answer] }); await h.act(() => {});
    assert.equal((await h.read()).visibleGovernanceEvents.find(event => event.eventId === answer.eventId)?.content, "child answer");
    assert.equal((await h.read()).events, before);
    assert.equal(h.calls.filter(call => call[4] !== false).length, 1, "Only the initial request restores Provider history");
    assert.equal(h.calls.filter(call => call[5] !== false).length, 1, "Only the initial request reads Definition material");
  } finally { await h.dispose(); }
});


test("two independent plan qualifications survive one in-flight check and late A cannot replace B", async () => {
  const h = harness(undefined, true);
  const checks: { proposal: string; resolve: (qualification: DefinitionQualification) => void }[] = [];
  hooks.qualify = async (_sessionId, proposal) => new Promise(resolve => checks.push({ proposal, resolve }));
  const record = (id: string) => planRecord(`plan:${id}`, `proposal:${id}`, { fingerprint: `fingerprint:proposal:${id}`, submissionEventId: `proposal:${id}` });
  try {
    await h.render(); await h.act(() => {});
    const material = h.requests.shift()!, history = h.requests.shift()!;
    history(page("history"));
    material({ ...page("material"), definitionPlans: [record("A"), record("B")] });
    await h.act(() => {}); await h.act(() => {});
    assert.deepEqual(checks.map(check => check.proposal), ["proposal:A"]);
    assert.equal((await h.read()).definitionPlans.length, 2);
    checks[0]!.resolve({ proposalEventId: "proposal:A", fingerprint: "fingerprint:proposal:A", state: "eligible", reason: null, basis: "basis:A", diagnostics: [] });
    await h.act(() => {}); await h.act(() => {});
    assert.deepEqual(checks.map(check => check.proposal), ["proposal:A", "proposal:B"]);
    checks[1]!.resolve({ proposalEventId: "proposal:B", fingerprint: "fingerprint:proposal:B", state: "unavailable", reason: "target-conflict", basis: "basis:B", diagnostics: [] });
    await h.act(() => {}); await h.act(() => {});
    const plans = (await h.read()).definitionPlans;
    assert.equal(plans[0]!.reviewReason, null);
    assert.equal(plans[1]!.reviewReason, "target-conflict");
  } finally { await h.dispose(); }
});
