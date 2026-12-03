import assert from "node:assert/strict";
import { test } from "vitest";
import { definitionSaveCommandId, selectDefinitionSaveResult, submitDefinitionSave, type DefinitionSaveRequest } from "./definitionSaveSubmission.ts";
import type { DefinitionSaveResult } from "../../types/session";
import { AppResponseError } from "../../lib/errors";

const saved: DefinitionSaveResult = { command: { eventId: "event", commandId: "save", lastError: null, proposal: { eventId: "review", fingerprint: "exact-fingerprint", review: { version: 1, locale: "zh-CN", description: "目标", documents: { proposal: "", specs: [], design: "", tasks: "" } } }, basis: { changeRevision: 1, workspaceHead: "head" }, actionExecutionId: "action", changeId: null }, action: null, result: null, createdChange: null, error: null };

test("receipt success wins and newer Action revision advances unfinished results", () => {
  const receipt: DefinitionSaveResult = { ...saved, result: { status: "completed", actionExecutionId: "action", changeRevision: 1, definitionFingerprint: "exact", requirements: [], valid: true } };
  const older = { ...saved, action: { revision: 1 } as NonNullable<DefinitionSaveResult["action"]> };
  const later = { ...saved, action: { revision: 2 } as NonNullable<DefinitionSaveResult["action"]> };
  assert.equal(selectDefinitionSaveResult(receipt, later), receipt);
  assert.equal(selectDefinitionSaveResult(older, receipt), receipt);
  assert.equal(selectDefinitionSaveResult(older, later), later);
  assert.equal(selectDefinitionSaveResult(later, older), later);
  assert.equal(selectDefinitionSaveResult(older, { ...older }), older);
});

const request = (): DefinitionSaveRequest => ({ projectId: "project", planId: "plan", proposalEventId: "review", fingerprint: "exact-fingerprint", commandId: "save", uncertain: false });

test("the durable confirmation intent reconstructs the original command without in-memory state", () => {
  const input = request();
  const command = definitionSaveCommandId(input);
  assert.equal(command, definitionSaveCommandId({ ...input }));
  assert.notEqual(command, definitionSaveCommandId({ ...input, fingerprint: "another-proposal" }));
  assert.notEqual(command, definitionSaveCommandId({ ...input, proposalEventId: "another-event" }));
  assert.ok(command.startsWith("definition-save:"));
});

test("normal state change is returned without a command read or save admission", async () => {
  const input = request();
  const result = await submitDefinitionSave(input, {
    confirm: async () => ({ kind: "stateChanged", planId: "plan", proposalEventId: "review", reason: "superseded" }),
    read: async () => { throw new Error("unexpected command read"); },
  });
  assert.equal(result.kind, "stateChanged");
  assert.equal(input.uncertain, false);
});

test("failed reconciliation retains the original failure and uncertain command identity", async () => {
  const input = request();
  const primary = new AppResponseError({ code: 101, message: "confirm failed", data: { errorId: "confirm-id" } });
  const secondary = new AppResponseError({ code: 102, message: "read failed", data: { errorId: "read-id" } });
  await assert.rejects(submitDefinitionSave(input, { confirm: async () => { throw primary; }, read: async () => { throw secondary; } }), error => error === primary);
  assert.equal(input.uncertain, true);
  assert.equal(input.commandId, "save");
  assert.equal(primary.diagnostic.handlingErrors[0]?.errorId, "read-id");
});

test("admission refusal can retry exact intent; unknown read prevents another submission", async () => {
  const input = request();
  let confirms = 0;
  let reads = 0;
  const failure = new Error("admission refused");
  const boundary = {
    confirm: async () => { confirms++; throw failure; },
    read: async () => { reads++; return null; },
  };
  await assert.rejects(submitDefinitionSave(input, boundary), error => error === failure);
  assert.equal(input.uncertain, false);
  await assert.rejects(submitDefinitionSave(input, boundary));
  assert.equal(confirms, 2);
  input.uncertain = true;
  await assert.rejects(submitDefinitionSave(input, { ...boundary, read: async () => { throw new Error("read unavailable"); } }));
  assert.equal(confirms, 2);
  assert.equal(input.uncertain, true);
  await submitDefinitionSave(input, { ...boundary, read: async () => saved });
  assert.equal(confirms, 2);
  assert.equal(reads, 2);
});
