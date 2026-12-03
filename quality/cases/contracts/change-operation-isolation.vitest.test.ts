import assert from "node:assert/strict";
import { test } from "vitest";
import {
  changeLifecycleOperationFor,
  type ChangeLifecycleOperationMap,
} from "../../../apps/desktop/src/features/projects/changeLifecycle.ts";

test("a pending operation projects only onto its owning Change", () => {
  const operations: ChangeLifecycleOperationMap = {
    "change-a": "stop",
    "change-c": "rework",
  };

  assert.equal(changeLifecycleOperationFor(operations, "change-a"), "stop");
  assert.equal(changeLifecycleOperationFor(operations, "change-b"), null);
  assert.equal(changeLifecycleOperationFor(operations, "change-c"), "rework");
});
