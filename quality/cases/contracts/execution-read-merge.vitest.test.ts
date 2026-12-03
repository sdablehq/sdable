import { test } from "vitest";
import assert from "node:assert/strict";
import type { ActionExecution } from "../../../apps/desktop/src/types/action.ts";
import { mergeExactExecution, mergeExecutionEventList, mergeExecutionSnapshot } from "../../../apps/desktop/src/features/actions/executionReadMerge.ts";
import { required } from "../../fixtures/assertions.ts";

const scope = { projectId: "p", changeId: "c" };
function execution(id: string, revision: number, patch: Partial<ActionExecution> = {}): ActionExecution {
  return { id, projectId: "p", changeId: "c", domain: "change", actor: { kind: "human" }, kind: "implementChange", title: "Implement Change", presentation: "dialog", status: "active", startedAtMs: 100, updatedAtMs: 100, deadlineAtMs: 200, resultSourceTurnId: null, steps: [], outputs: [], recoverable: false, revision, ...patch };
}

test("events reject foreign ownership and older same-ID revisions", () => {
  const current = execution("a", 3);
  assert.deepEqual(mergeExecutionEventList([current], execution("a", 2), scope), [current]);
  assert.deepEqual(mergeExecutionEventList([current], execution("a", 4, {projectId:"other"}), scope), [current]);
  assert.deepEqual(mergeExecutionEventList([current], execution("a", 4, {changeId:"other"}), scope), [current]);
  assert.equal(required(mergeExecutionEventList([current], execution("a", 4), scope)[0]).revision, 4);
});

test("complete snapshot keeps newer same-ID events but deletes absent IDs", () => {
  const result = mergeExecutionSnapshot([execution("kept", 5), execution("deleted", 8)], [execution("kept", 4), execution("new", 1)], scope);
  assert.deepEqual(result.map(item => [item.id, item.revision]), [["kept",5],["new",1]]);
});

test("exact detail never switches identities", () => {
  const first = execution("first", 2);
  const later = execution("later", 1, {startedAtMs:200});
  assert.equal(mergeExactExecution(first, later, scope), first);
  assert.equal(mergeExactExecution(first, execution("first", 1), scope), first);
  assert.equal(mergeExactExecution(first, execution("first", 3), scope)?.revision, 3);
});
