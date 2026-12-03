import assert from "node:assert/strict";
import { test } from "vitest";
import { resolveApproveAndRun } from "../../../apps/desktop/src/actions/resolveApproveAndRun.ts";
import { newSessionTriggerForSpace } from "../../../apps/desktop/src/features/projects/agentIntents.ts";
import { selectionForTrigger, type IntentProjection } from "../../../apps/desktop/src/types/agentIntent.ts";

test("entry triggers do not derive an Agent or intent from a Change stage", () => {
  assert.equal(newSessionTriggerForSpace("changes"), "changesNewSession");
  assert.equal(newSessionTriggerForSpace("changes", true), "changeNewSession");
  assert.equal(newSessionTriggerForSpace("specs"), "specsNewSession");
  assert.equal(selectionForTrigger(null, "run"), null);
  const selection = { agent: "custom-agent", model: "model", reasoningEffort: null, serviceTier: null };
  const projection = { triggerIntents: { run: "execute" }, resolutions: { execute: { selection } } } as unknown as IntentProjection;
  assert.equal(selectionForTrigger(projection, "run"), selection);
  assert.equal(selectionForTrigger(projection, "changesNewSession"), null);
});

test("Approve & Run delegates exact Session creation to Core", () => {
  assert.deepEqual(resolveApproveAndRun({ executionIntentReady: true }), { kind: "execute" });
});

test("Approve & Run routes only a missing Agent prerequisite to intake", () => {
  assert.deepEqual(resolveApproveAndRun({ executionIntentReady: false }), { kind: "agentIntake" });
});
