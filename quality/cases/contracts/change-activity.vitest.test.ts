import assert from "node:assert/strict";
import { test } from "vitest";
import { changeActivityPresentation } from "../../../apps/desktop/src/features/projects/changeActivityPresentation.ts";
import type { ChangeRuntimeView } from "../../../apps/desktop/src/types/projection.ts";

function runtime(kind: string, notices: ("attention" | "running")[], reason: string | null = null): ChangeRuntimeView {
  return { integrity: { status: "healthy" }, state: { stage: "running", activity: { kind }, attention: reason ? { interactionIds: [reason] } : null, notices } } as ChangeRuntimeView;
}
test("presentation consumes Core ordering without recombining activity and attention", () => {
  assert.equal(changeActivityPresentation(runtime("executing", ["running"])), "running");
  assert.equal(changeActivityPresentation(runtime("executing", ["attention", "running"], "Decision required")), "attention");
  assert.equal(changeActivityPresentation(runtime("idle", ["attention"], "Decision required")), "attention");
  for (const kind of ["idle", "inconsistent"]) assert.equal(changeActivityPresentation(runtime(kind, [])), null);
  assert.equal(changeActivityPresentation(runtime("executing", [])), null);
  assert.equal(changeActivityPresentation(undefined), null);
  assert.equal(changeActivityPresentation({ ...runtime("executing", ["running"]), integrity: { status: "inconsistent" } } as ChangeRuntimeView), null);
});
test("idle attention uses durable interaction identity and disappears after processing", () => {
  const pending=runtime("idle",["attention"],"question");
  assert.equal(changeActivityPresentation(pending),"attention");
  assert.deepEqual(pending.state.stage==="running"?pending.state.attention:null,{interactionIds:["question"]});
  assert.equal(changeActivityPresentation(runtime("idle",[])),null);
});
