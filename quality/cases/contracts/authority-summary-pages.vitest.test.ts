import assert from "node:assert/strict";
import { test } from "vitest";
import { createProjectScopes } from "../../../apps/desktop/src/state/project/projectScopes.ts";

test("Project scopes preserve each workspace independently", () => {
  const scopes = createProjectScopes();
  const first = scopes.scope("A");
  const second = scopes.scope("B");
  assert.equal(scopes.scope("A"), first);
  assert.notEqual(first.store, second.store);
  assert.equal(first.projectId, "A");
  assert.equal(second.projectId, "B");
});
