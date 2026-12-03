import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentSession, AgentTurn, SessionEvent, SessionMessagePart } from "../../types/session.ts";
import { directDelegatedSessions, relatedSubagentSessions, subagentTaskRecords, subagentDelegationCalls, subagentDelegationState, subagentResultFacts } from "./subagentDelegationPresentation.ts";

function session(id: string, parentSessionId: string | null = "parent"): AgentSession {
  return {
    id, parentSessionId, trigger: "run", projectId: "project", sessionSpace: "changes",
    subject: { kind: "change", changeId: "change" }, contextChangeIds: [], createdStage: null,
    attemptId: null, adapter: "codex", title: null, model: null, reasoningEffort: null,
    serviceTier: null, status: "connected", revision: 1, lastError: null, providerSessionId: null,
    providerWorkspace: null, lastReadSequence: null,
  };
}

function callPart(id: string, tool: string, input: unknown, output: unknown, options: {
  argumentsTruncated?: boolean; resultTruncated?: boolean; status?: SessionMessagePart["status"];
} = {}): SessionMessagePart {
  return {
    id, kind: "toolCall", text: "", toolName: null,
    arguments: JSON.stringify({ server: "sdable", tool, arguments: input }),
    argumentsTruncated: options.argumentsTruncated ?? false,
    result: JSON.stringify(output), resultTruncated: options.resultTruncated ?? false,
    actionExecutionId: null, status: options.status ?? "complete",
  };
}

function event(eventId: string, ...parts: SessionMessagePart[]): SessionEvent {
  return { eventId, sequence: 1, kind: "assistantMessage", source: "composer", content: "", parts };
}

const createReceipt = (sessionId: string, turnId: string) => ({ accepted: true, sessionId, turnId });
const followupReceipt = (sessionId: string, turnId: string) => ({ accepted: true, sessionId, turnId });

test("complete create and follow-up receipts preserve each admitted child Turn and call source", () => {
  const child = session("child");
  const create = event("assistant:create", callPart("part:create", "sdable_create_subagent",
    { task: "Inspect the implementation" }, createReceipt(child.id, "turn:1")));
  const followup = event("assistant:followup", callPart("part:followup", "sdable_followup_subagent",
    { sessionId: child.id, message: "Check the failing case" }, followupReceipt(child.id, "turn:2")));
  assert.deepEqual(subagentDelegationCalls("parent", [child], [create, followup]), [
    { id: JSON.stringify([child.id, "turn:1"]), anchor: { assistantEventId: create.eventId, afterPartId: "part:create" }, sessionId: child.id, turnId: "turn:1", task: "Inspect the implementation", kind: "create" },
    { id: JSON.stringify([child.id, "turn:2"]), anchor: { assistantEventId: followup.eventId, afterPartId: "part:followup" }, sessionId: child.id, turnId: "turn:2", task: "Check the failing case", kind: "followup" },
  ]);
});

test("call provenance fails closed for missing, partial, mismatched, and non-child receipts", () => {
  const child = session("child");
  const good = callPart("good", "sdable_create_subagent", { task: "Do work" }, createReceipt(child.id, "turn:1"));
  const cases = [
    event("old-receipt", callPart("p", "sdable_create_subagent", { task: "Do work" }, { accepted: true, sessionId: child.id })),
    event("truncated-input", callPart("p", "sdable_create_subagent", { task: "Do work" }, createReceipt(child.id, "turn:1"), { argumentsTruncated: true })),
    event("truncated-output", callPart("p", "sdable_create_subagent", { task: "Do work" }, createReceipt(child.id, "turn:1"), { resultTruncated: true })),
    event("incomplete-call", callPart("p", "sdable_create_subagent", { task: "Do work" }, createReceipt(child.id, "turn:1"), { status: "incomplete" })),
    event("ordinary-json", { ...good, id: "p", toolName: "read", arguments: JSON.stringify({ task: "Do work" }) }),
    event("wrong-followup", callPart("p", "sdable_followup_subagent", { sessionId: "other", message: "Do work" }, followupReceipt(child.id, "turn:1"))),
    event("no-task", callPart("p", "sdable_create_subagent", { task: "  " }, createReceipt(child.id, "turn:1"))),
  ];
  assert.deepEqual(subagentDelegationCalls("parent", [child], cases), []);
  assert.deepEqual(subagentDelegationCalls("parent", [session(child.id, "other")], [event("not-child", good)]), []);
  assert.deepEqual(subagentDelegationCalls("parent", [{ ...child, trigger: "evidenceReview" }], [event("review", good)]), []);
  assert.deepEqual(subagentDelegationCalls("parent", [child], []), []);
  assert.deepEqual(subagentDelegationCalls("parent", [child], [event("duplicate", good), event("duplicate", good)]), []);
  assert.deepEqual(subagentDelegationCalls("parent", [child], [event("duplicate-part", good, { ...good, kind: "text" })]), []);
  assert.equal(subagentDelegationCalls("parent", [child], [event("repeat", good,
    callPart("second", "sdable_create_subagent", { task: "Do work" }, createReceipt(child.id, "turn:1")))]).length, 2);
});

test("each placement reads only its exact child Turn, with Core startup-failure fact as fallback", () => {
  const placement = { id: "key", anchor: { assistantEventId: "a", afterPartId: "p" }, sessionId: "child", turnId: "turn:2", task: "Do work", kind: "create" as const };
  const turn = (id: string, sessionId: string, status: AgentTurn["status"], outcome: AgentTurn["outcome"]): AgentTurn => ({
    id, sessionId, model: null, reasoningEffort: null, serviceTier: null, actionExecutionId: null,
    permissionMode: null, inputFingerprint: null, eventId: `event:${id}`, status,
    phase: status === "running" ? "streaming" : "terminal", outcome,
    providerTurnId: null, startedAtMs: 1, finishedAtMs: status === "running" ? null : 2, error: null, revision: 1,
  });
  const firstPlacement = { ...placement, id: "turn:1-key", turnId: "turn:1" };
  const completedTurn = turn("turn:1", "child", "completed", "completed");
  const runningTurn = turn("turn:2", "child", "running", null);
  assert.deepEqual(subagentDelegationState("parent", firstPlacement, [completedTurn, runningTurn], []),
    { status: "completed", outcome: "completed", error: null });
  assert.deepEqual(subagentDelegationState("parent", placement, [completedTurn, runningTurn], []),
    { status: "running", outcome: null, error: null });
  assert.deepEqual(subagentDelegationState("parent", placement, [turn("turn:2", "child", "interrupted", "unknown")], []),
    { status: "interrupted", outcome: "unknown", error: null });
  assert.deepEqual(subagentDelegationState("parent", placement, [turn("turn:2", "child", "failed", "failed")], []),
    { status: "failed", outcome: "failed", error: null });
  assert.deepEqual(subagentDelegationState("parent", placement, [turn("turn:1", "child", "completed", "completed")], []),
    { status: null, outcome: null, error: null });

  const fact = {
    id: "delegation-result:turn:2", sequence: 2, sourceSessionId: "child", targetSessionId: "parent",
    sourceTurnId: "turn:2", kind: { result: { parent_turn_id: "parent-turn", child_turn_id: "turn:2", status: null, error: "Provider unavailable", delivery_digest: null } },
  };
  const governance: SessionEvent = { eventId: fact.id, sequence: 2, kind: "systemNotice", source: "delegated", content: JSON.stringify(fact), parts: [] };
  assert.deepEqual(subagentDelegationState("parent", placement, [], [governance]),
    { status: null, outcome: null, error: "Provider unavailable" });

  const forged = { ...governance, source: "composer" as const };
  const wrongParent = { ...governance, content: JSON.stringify({ ...fact, targetSessionId: "other" }) };
  const wrongTurn = { ...governance, content: JSON.stringify({ ...fact, sourceTurnId: "other", kind: { result: { ...fact.kind.result, child_turn_id: "other" } } }) };
  const ordinaryText = { ...governance, content: "Provider unavailable" };
  assert.deepEqual(subagentDelegationState("parent", placement, [], [forged, wrongParent, wrongTurn, ordinaryText]),
    { status: null, outcome: null, error: null });
});


test("one panel child identity retains separate task rounds and duplicate call provenance", () => {
  const child = session("child");
  const first = callPart("one", "sdable_create_subagent", { task: "First" }, createReceipt(child.id, "one"));
  const repeated = { ...first, id: "repeated" };
  const followup = callPart("two", "sdable_followup_subagent", { sessionId: child.id, message: "Second" }, followupReceipt(child.id, "two"));
  const events = [event("message", first, repeated, followup)];
  const records = subagentTaskRecords("parent", [child], events, [], []);
  assert.equal(records.length, 2);
  assert.equal(records[0]?.calls.length, 2);
  assert.equal(records[0]?.turnId, "one");
  assert.equal(records[1]?.turnId, "two");
  assert.equal(records[1]?.calls[0]?.task, "Second");
  assert.deepEqual(subagentTaskRecords("other-parent", [child], events, [], []), []);
  const unavailablePage = subagentTaskRecords("parent", [child], [], [], []);
  assert.equal(unavailablePage.length, 0);
  assert.equal(relatedSubagentSessions(session("parent", null), [child]).length, 1);
});

test("panel includes only real delegated Sessions and excludes Reviewer", () => {
  const parent = session("parent", null);
  const child = { ...session("child"), delegatedOrder: 2 };
  const first = { ...session("first"), delegatedOrder: 1 };
  const reviewer = { ...session("reviewer", null), trigger: "evidenceReview" as const };
  const another = { ...reviewer, id: "another" };
  const candidates = [reviewer, child, another, first, session("wrong-parent", "other"), { ...session("wrong-project"), projectId: "elsewhere" }, { ...session("archived"), status: "archived" as const }];
  assert.deepEqual(relatedSubagentSessions(parent, candidates).map(item => item.id), ["first", "child"]);
  assert.deepEqual(relatedSubagentSessions(parent, candidates.toReversed()).map(item => item.id), ["first", "child"]);
  assert.equal(relatedSubagentSessions(parent, [...candidates, { ...child, revision: 2 }]).filter(item => item.id === child.id).length, 1);
  assert.deepEqual(relatedSubagentSessions(null, candidates), []);
  assert.deepEqual(relatedSubagentSessions({ ...parent, status: "archived" }, candidates), []);
});

test("panel rounds retain exact readback and startup diagnostics without a calling history page", () => {
  const child = { ...session("child"), lastError: "Newer session failure" };
  const old: AgentTurn = {
    id: "old", sessionId: child.id, model: "old-model", reasoningEffort: null, serviceTier: null,
    actionExecutionId: null, permissionMode: null, inputFingerprint: null, eventId: "event:old",
    status: "completed", phase: "terminal", outcome: "completed", providerTurnId: null,
    startedAtMs: 1, finishedAtMs: 2, error: null, revision: 1,
  };
  const newer = { ...old, id: "newer", status: "running" as const, phase: "streaming" as const, outcome: null, startedAtMs: 3, finishedAtMs: null };
  const fact = { id: "delegation-result:failed-start", sequence: 4, sourceSessionId: child.id,
    sourceTurnId: "failed-start", targetSessionId: "parent", kind: { result: { child_turn_id: "failed-start",
      parent_turn_id: "parent-turn", status: null, error: "Startup failed", delivery_digest: null } } };
  const notice: SessionEvent = { eventId: fact.id, sequence: fact.sequence, kind: "systemNotice", source: "delegated", content: JSON.stringify(fact), parts: [] };
  const records = subagentTaskRecords("parent", [child], [], [notice, notice], [newer, old]);
  assert.equal(records.length, 3);
  assert.deepEqual(records.find(item => item.turnId === "old")?.state, { status: "completed", outcome: "completed", error: null });
  assert.deepEqual(records.find(item => item.turnId === "newer")?.state, { status: "running", outcome: null, error: null });
  assert.equal(records.find(item => item.turnId === "failed-start")?.state.error, "Startup failed");
  assert.deepEqual(records.find(item => item.turnId === "failed-start")?.diagnostics, ["Startup failed"]);
  assert.ok(records.every(item => item.calls.length === 0));
  assert.deepEqual(subagentTaskRecords("other", [child], [], [notice], [old, newer]), []);
  const call = event("call", callPart("original", "sdable_create_subagent", { task: "Original task" }, createReceipt(child.id, "old")));
  const afterPage = subagentTaskRecords("parent", [child], [call], [notice], [old, newer]);
  assert.equal(afterPage.length, 3);
  assert.equal(afterPage.find(item => item.turnId === "old")?.calls[0]?.task, "Original task");
});

test("an exact stop request remains a request rather than a completed task", () => {
  const child = session("child");
  const fact = { id: "stop", sequence: 1, sourceSessionId: "parent", sourceTurnId: "parent-turn", targetSessionId: child.id,
    kind: { stopRequested: { target_turn_id: "child-turn" } } };
  const notice: SessionEvent = { eventId: fact.id, sequence: 1, kind: "systemNotice", source: "delegated", content: JSON.stringify(fact), parts: [] };
  const records = subagentTaskRecords("parent", [child], [], [notice, notice], []);
  assert.equal(records.length, 1);
  assert.equal(records[0]?.stopRequested, true);
  assert.deepEqual(records[0]?.state, { status: null, outcome: null, error: null });
  assert.deepEqual(subagentTaskRecords("other", [child], [], [notice], []), []);
});

test("an unplaced failure remains distinct from another placed Turn of the same child", () => {
  const child = session("child");
  const fact = {id:"delegation-result:two",sequence:2,sourceSessionId:"child",sourceTurnId:"two",targetSessionId:"parent",kind:{result:{child_turn_id:"two",parent_turn_id:"parent-turn",status:null,error:"Startup failed",delivery_digest:null}}};
  const governance: SessionEvent = {eventId:fact.id,sequence:2,kind:"systemNotice",source:"delegated",content:JSON.stringify(fact),parts:[]};
  assert.equal(subagentResultFacts("parent",[child],[governance])[0]?.error,"Startup failed");
  assert.deepEqual(subagentResultFacts("other",[child],[governance]),[]);
  assert.equal(subagentResultFacts("parent",[child],[governance,governance]).length,1);
  const conflict = {...governance,content:JSON.stringify({...fact,kind:{result:{...fact.kind.result,error:"Another failure"}}})};
  assert.equal(subagentResultFacts("parent",[child],[governance,conflict]).length,2);
  assert.deepEqual(directDelegatedSessions(null,[child,session("top",null)]),[]);
});
