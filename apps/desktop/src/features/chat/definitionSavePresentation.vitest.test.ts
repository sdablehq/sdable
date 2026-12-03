import assert from "node:assert/strict";
import { test } from "vitest";
import { definitionSaveObservation, canResumeDefinitionSave } from "./definitionSavePresentation.ts";
import { actionExecutionFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { DefinitionSaveCommand, DefinitionSaveResult } from "../../types/session.ts";
import type { ActionExecution } from "../../types/action.ts";

const command = { commandId: "command", actionExecutionId: "action" } as DefinitionSaveCommand;
const action = (status: ActionExecution["status"]) => actionExecutionFixture({ id: "action", projectId: "project", kind: "defineChange", status });

test("recovery projects each durable command independently of ordinary Turn activity", () => {
  const interrupted: DefinitionSaveResult = { command, ownerActive: false, action: null, result: null, createdChange: null, error: null };
  assert.equal(canResumeDefinitionSave(undefined), false);
  assert.equal(canResumeDefinitionSave(interrupted), true);
  for (const status of ["failed", "active", "needsInput"] as const) {
    assert.equal(canResumeDefinitionSave(interrupted, action(status)), true);
    assert.equal(canResumeDefinitionSave({ ...interrupted, ownerActive: true }, action(status)), false);
  }
  for (const status of ["completed", "cancelled"] as const) assert.equal(canResumeDefinitionSave(interrupted, action(status)), false);
});

test("a failed Draft creation stays reachable from its durable command result", () => {
  const unbound = { ...command, changeId: null, proposal: { eventId: "proposal" } } as DefinitionSaveCommand;
  const failedAction = actionExecutionFixture({
    id: "action", status: "failed", projectId: "project", kind: "defineChange",
    sourceCommandId: "command", steps: [{ key: "createDraft", status: "failed", dependsOn: [] }],
  });
  const failure: DefinitionSaveResult = { command: unbound, action: failedAction, createdChange: null, result: null, error: { code: 40007, message: "保存失败", data: null }, ownerActive: false };
  const observation = definitionSaveObservation("project", "session", unbound, [failedAction], [failure], "zh-CN")!;
  assert.equal(observation.execution?.steps[0]?.key, "createDraft");
  assert.equal(observation.execution?.steps[0]?.status, "failed");
});

test("full-plan results preserve partial creation and only the exact saved receipt proves completion", () => {
  const original = { ...command, changeId: "created", proposal: { eventId: "proposal" } } as DefinitionSaveCommand;
  const receipt = { id: "created", projectId: "project", title: "真实 Change", description: "介绍", stage: "Draft" as const };
  const partial: DefinitionSaveResult = { command: original, createdChange: receipt, action: null, result: null, error: null };
  const observed = definitionSaveObservation("project", "session", original, [], [partial], "zh-CN")!;
  const historical = { ...original, canResume: false };
  const archivedSave = definitionSaveObservation("project", "session", historical, [], [partial], "zh-CN")!;
  assert.equal(archivedSave.created, receipt);
  assert.equal(archivedSave.saved, false);
  assert.equal(canResumeDefinitionSave({ ...partial, ownerActive: false, command: historical }), false);
  assert.equal(observed.created, receipt);
  assert.equal(observed.saved, false);
  const unbound = { ...original, changeId: null };
  const beforeBinding: DefinitionSaveResult = { ...partial, command: unbound, ownerActive: false };
  const unboundObservation = definitionSaveObservation("project", "session", unbound, [], [beforeBinding], "zh-CN");
  assert.equal(unboundObservation.created, receipt);
  assert.equal(unboundObservation.saved, false);
  assert.equal(canResumeDefinitionSave(beforeBinding), true);
  assert.match(observed.status, /保存命令已接纳/);
  const completed = { ...action("completed"), projectId: "project", sessionId: "session" } as ActionExecution;
  assert.equal(definitionSaveObservation("project", "session", original, [completed], [partial], "zh-CN")!.saved, false);
  assert.match(definitionSaveObservation("project", "session", original, [completed], [partial], "zh-CN")!.status, /回执尚未读取/);
  const saved: DefinitionSaveResult = { ...partial,
    result: { status: "completed", actionExecutionId: "action", changeRevision: 1, definitionFingerprint: "saved", requirements: [], valid: true } };
  assert.equal(definitionSaveObservation("project", "session", original, [], [saved], "zh-CN")!.saved, true);
  for (const invalid of [
    { ...partial, createdChange: { ...receipt, projectId: "foreign" } },
    { ...partial, createdChange: { ...receipt, id: "foreign" } },
    { ...partial, createdChange: null },
  ]) assert.equal(definitionSaveObservation("project", "session", original, [], [invalid], "zh-CN")!.created, null);
  assert.equal(definitionSaveObservation("project", "session", original, [], [{ ...saved, command: { ...original, commandId: "foreign" } }], "zh-CN")!.saved, false);
  assert.equal(definitionSaveObservation("project", "session", original, [], [{ ...saved, result: { ...saved.result!, actionExecutionId: "foreign" } }], "zh-CN")!.saved, false);
  const running = { ...action("active"), projectId: "project", sessionId: "session" } as ActionExecution;
  const interrupted: DefinitionSaveResult = { ...partial, action: running, ownerActive: false };
  assert.match(definitionSaveObservation("project", "session", original, [running], [interrupted], "zh-CN")!.status, /保存已中断/);
  assert.doesNotMatch(definitionSaveObservation("project", "session", original, [running], [{ ...interrupted, ownerActive: true }], "zh-CN")!.status, /中断/);
});
