import assert from "node:assert/strict";
import { test } from "vitest";
import { projectEntryErrorTarget } from "../../../apps/desktop/src/features/projects/useProjectEntryErrors.ts";

test("Change Detail and Chat failures stay inside their Change workspace", () => {
  assert.equal(projectEntryErrorTarget({ changeId: "change:stale", workspaceView: "detail" }), "change");
  assert.equal(projectEntryErrorTarget({ changeId: "change:stale", workspaceView: "chat" }), "change");
  assert.equal(projectEntryErrorTarget({ changeId: "change:stale", workspaceView: "preview" }), "change");
});

test("Board and project-level failures keep project ownership", () => {
  assert.equal(projectEntryErrorTarget({ changeId: "change:previous", workspaceView: "creation" }), "project");
  for (const workspaceView of ["board", "allChanges", "cancelled"] as const) {
    assert.equal(projectEntryErrorTarget({ changeId: "change:stale", workspaceView }), "project");
  }
  assert.equal(projectEntryErrorTarget({ changeId: null, workspaceView: "chat" }), "project");
});
