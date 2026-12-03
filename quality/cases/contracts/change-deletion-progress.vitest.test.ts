import assert from "node:assert/strict";
import { test } from "vitest";
import { deletionSteps, cleanupSteps, deletionProgressCopy } from "../../../apps/desktop/src/features/projects/changeDeletionProgress.ts";
import type { CleanupProgress } from "../../../apps/desktop/src/types/cleanup.ts";
import { required } from "../../fixtures/assertions.ts";
const progress: CleanupProgress = { projectId: "p", changeId: "c", expectedRevision: 2, kind: "delete", completed: ["sessionsStopped", "runtimeBindings"], failure: null };

test("ordered progress only marks durable acknowledgements complete, including final save", () => {
  const rows = deletionSteps(progress, "deleting");
  assert.deepEqual(rows.map(r => r.status), ["completed", "completed", "active", ...Array(cleanupSteps.length - 3).fill("pending")]);
  assert.equal(required(rows[2]).step, "workspace");
  const all = { ...progress, completed: cleanupSteps.slice(0, -1) as CleanupProgress["completed"] };
  assert.equal(deletionSteps(all, "deleting").at(-1)!.status, "active");
  assert.ok(deletionSteps(undefined, "deleted").every(r => r.status === "completed"));
});
test("failure and recovery preserve the completed prefix without restarting earlier steps", () => {
  const failed = { ...progress, failure: "workspace locked" };
  assert.equal(required(deletionSteps(failed, "failed")[2]).status, "failed");
  assert.equal(required(deletionSteps(failed, "deleting")[2]).status, "active");
  assert.deepEqual(deletionSteps(failed, "confirming").slice(0, 2).map(r => r.status), ["completed", "completed"]);
});
test("business retirement and the outstanding resource remain independently visible", () => {
  const partial: CleanupProgress = {
    ...progress,
    completed: ["sessionsStopped", "runtimeBindings", "sessions", "materials"],
    workspaceCleanup: { remainingFailure: { code: 1, data: null, message: "Reference transaction interrupted" } },
  };
  const running = deletionSteps(partial, "deleting");
  assert.equal(running.find(row => row.step === "workspace")?.status, "failed");
  assert.equal(running.find(row => row.step === "sessions")?.status, "completed");
  assert.equal(running.find(row => row.step === "finish")?.status, "active");
  const retired = deletionSteps(undefined, "deleted", true);
  assert.equal(retired.find(row => row.step === "finish")?.status, "completed");
  assert.equal(retired.find(row => row.step === "workspace")?.status, "failed");
});

test("every cleanup step has readable bilingual copy", () => {
  for (const english of [true, false]) {
    const copy = deletionProgressCopy(english);
    for (const step of cleanupSteps) assert.ok(copy[step]);
    assert.doesNotMatch(Object.values(copy).join(" "), /Attempt|Evidence|Candidate|ActionExecution/);
  }
});
