import assert from "node:assert/strict";
import { test } from "vitest";
import { CHANGE_STAGES, MAIN_STAGES, TERMINAL_STAGES, capabilityIsAllowed, capabilityIsApplicable } from "../../../apps/desktop/src/features/projects/changeLifecycle.ts";

test("one lifecycle catalog owns stage order and terminal classification", () => {
  assert.deepEqual(CHANGE_STAGES, ["Draft", "Running", "Ready", "Done", "Cancelled"]);
  assert.deepEqual(MAIN_STAGES, ["Draft", "Running", "Ready", "Done"]);
  assert.deepEqual(TERMINAL_STAGES, ["Done", "Cancelled"]);
});

test("frontend capability helpers preserve Core decision semantics", () => {
  assert.equal(capabilityIsAllowed({ status: "allowed" }), true);
  assert.equal(capabilityIsApplicable({ status: "allowed" }), true);
  assert.equal(capabilityIsAllowed({ status: "busy", reason: "acceptInProgress" }), false);
  assert.equal(capabilityIsApplicable({ status: "busy", reason: "acceptInProgress" }), true);
  assert.equal(capabilityIsAllowed({ status: "blocked", reason: "inconsistentRuntime" }), false);
  assert.equal(capabilityIsApplicable({ status: "blocked", reason: "inconsistentRuntime" }), true);
  assert.equal(capabilityIsAllowed({ status: "notApplicable" }), false);
  assert.equal(capabilityIsApplicable({ status: "notApplicable" }), false);
  assert.equal(capabilityIsAllowed({ status: "satisfied" }), false);
  assert.equal(capabilityIsApplicable({ status: "satisfied" }), false);
});
