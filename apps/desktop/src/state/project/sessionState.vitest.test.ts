import assert from "node:assert/strict";
import { test } from "vitest";
import { createProjectScopes } from "./projectScopes";
import { createProjectStore } from "./projectStore";
import { publishSessionTurn, readSessionTurns, retainSessionTurnRead } from "./sessionState";
import { agentTurnFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { AgentTurn } from "../../types/session";

function deferred() {
  let resolve!: (turns: AgentTurn[]) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<AgentTurn[]>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const turn = (revision: number) => agentTurnFixture({
  id: "turn", sessionId: "session", eventId: "event:turn", revision,
  status: "completed", phase: "terminal", outcome: "completed", finishedAtMs: 2,
});

test("Turn reads drain an update that arrived before the previous read failed", async () => {
  const scope = createProjectStore("project");
  const release = retainSessionTurnRead(scope, "session");
  const first = deferred();
  const latest = [turn(2)];
  let calls = 0;
  const read = () => ++calls === 1 ? first.promise : Promise.resolve(latest);
  const pending = readSessionTurns(scope, "session", read);
  const joined = readSessionTurns(scope, "session", read);
  const result = Promise.allSettled([pending, joined]);
  assert.equal(joined, pending);
  first.reject(new Error("old read failed after an update"));
  await result;
  assert.equal(calls, 2);
  assert.deepEqual(await result, [{ status: "fulfilled", value: latest }, { status: "fulfilled", value: latest }]);
  release();
  assert.equal(scope.canRelease(), true);
});

test("the latest failed Turn read preserves facts and its error, then a new read recovers", async () => {
  const scope = createProjectStore("project");
  const release = retainSessionTurnRead(scope, "session");
  const known = turn(1);
  publishSessionTurn(scope, known);
  const first = deferred();
  const failure = new Error("latest read failed");
  let calls = 0;
  const read = () => ++calls === 1 ? first.promise : Promise.reject(failure);
  const pending = readSessionTurns(scope, "session", read);
  readSessionTurns(scope, "session", read);
  const rejected = assert.rejects(pending, reason => reason === failure);
  first.resolve([known]);
  await rejected;
  assert.equal(calls, 2);
  assert.equal(scope.store.getState().sessions.turns.session!.latest, known);
  const latest = turn(2);
  assert.deepEqual(await readSessionTurns(scope, "session", async () => [latest]), [latest]);
  publishSessionTurn(scope, latest);
  release();
  assert.equal(scope.canRelease(), true);
  assert.equal(scope.store.getState().sessions.turns.session, undefined);
});

for (const outcome of ["success", "failure"] as const) {
  test(`unmounted pending Turn reads survive Project eviction and reentry: ${outcome}`, async () => {
    const collection = createProjectScopes();
    const scope = collection.scope("project");
    const release = retainSessionTurnRead(scope, "session");
    const known = turn(1);
    publishSessionTurn(scope, known);
    const first = deferred();
    const latest = [turn(2)];
    let calls = 0;
    const read = () => ++calls === 1 ? first.promise : Promise.resolve(latest);
    const pending = readSessionTurns(scope, "session", read);
    release();
    assert.equal(scope.canRelease(), false);
    assert.equal(scope.store.getState().sessions.turns.session!.latest, known);
    for (let index = 0; index < 12; index++) collection.scope(`other:${index}`);
    const reopened = collection.scope("project");
    assert.equal(reopened, scope);
    const releaseAgain = retainSessionTurnRead(reopened, "session");
    const joined = readSessionTurns(reopened, "session", read);
    assert.equal(joined, pending);
    assert.equal(calls, 1, "Reentry must share the still-pending query");
    if (outcome === "success") first.resolve([known]);
    else first.reject(new Error("old read failed"));
    assert.deepEqual(await joined, latest);
    assert.equal(calls, 2, "The joined update is reconciled after the original query settles");
    assert.equal(scope.store.getState().sessions.turns.session!.latest, known);
    publishSessionTurn(scope, latest[0]!);
    releaseAgain();
    assert.equal(scope.canRelease(), true);
    assert.equal(scope.store.getState().sessions.turns.session, undefined);
    for (let index = 0; index < 12; index++) collection.scope(`later:${index}`);
    const fresh = collection.scope("project");
    assert.notEqual(fresh, scope);
    const releaseFresh = retainSessionTurnRead(fresh, "session");
    assert.deepEqual(await readSessionTurns(fresh, "session", read), latest);
    assert.equal(calls, 3);
    releaseFresh();
  });
}

test("an unmounted failed Turn read releases its Project only after settlement", async () => {
  const scope = createProjectStore("project");
  const release = retainSessionTurnRead(scope, "session");
  publishSessionTurn(scope, turn(1));
  const read = deferred();
  const pending = readSessionTurns(scope, "session", () => read.promise);
  const failure = new Error("read failed");
  const rejected = assert.rejects(pending, reason => reason === failure);
  release();
  assert.equal(scope.canRelease(), false);
  read.reject(failure);
  await rejected;
  assert.equal(scope.canRelease(), true);
  assert.equal(scope.store.getState().sessions.turns.session, undefined);
});

test("准备启动绑定已有精确Turn，终态清除active与错误更新保留归属，完成清除", async () => {
  const { setSessionPreparation, setSessionFeedbackError, updateSessionData } = await import("./sessionState");
  const scope = createProjectStore("preparation");
  updateSessionData(scope, current => ({ ...current, activeTurns: { local: {
    streamSessionId: "local", sessionId: "session", requestedTurnId: "turn", startedAtMs: 1,
  } } }));
  setSessionPreparation(scope, "session", true);
  assert.equal(scope.store.getState().sessions.feedback.session?.preparationTurnId, "turn");
  publishSessionTurn(scope, turn(2));
  assert.deepEqual(scope.store.getState().sessions.activeTurns, {});
  setSessionFeedbackError(scope, "session", "diagnostic");
  assert.equal(scope.store.getState().sessions.feedback.session?.preparationTurnId, "turn");
  assert.equal(scope.store.getState().sessions.feedback.session?.preparing, true);
  setSessionPreparation(scope, "session", false);
  assert.deepEqual(scope.store.getState().sessions.feedback.session, {
    preparing: false, preparationTurnId: null, error: "diagnostic",
  });
  setSessionPreparation(scope, "session", true);
  assert.equal(scope.store.getState().sessions.feedback.session?.preparationTurnId, null,
    "旧终态不形成恢复准备的执行归属");
});

test("只有durable活动Turn时准备沿其ID归属，无归属准备不会事后绑定新Turn", async () => {
  const { setSessionPreparation } = await import("./sessionState");
  const scope = createProjectStore("preparation-durable");
  setSessionPreparation(scope, "session", true);
  publishSessionTurn(scope, { ...turn(1), phase: "streaming", status: "running", outcome: null, finishedAtMs: null });
  assert.equal(scope.store.getState().sessions.feedback.session?.preparationTurnId, null);
  setSessionPreparation(scope, "session", false);
  setSessionPreparation(scope, "session", true);
  assert.equal(scope.store.getState().sessions.feedback.session?.preparationTurnId, "turn");
});
