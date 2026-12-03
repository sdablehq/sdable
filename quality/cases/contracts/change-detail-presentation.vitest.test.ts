import assert from "node:assert/strict";
import { test } from "vitest";
import {
  CHANGE_DETAIL_SECTION_ORDER,
  CHANGE_DETAIL_TAB_ORDER,
  groupChangeDetailSections,
  initialChangeDetailTab,
  orderChangeDetailSections,
  type ChangeDetailSectionId,
} from "../../../apps/desktop/src/features/projects/changeDetailPresentation.ts";
import { chatWorkspaceHeading } from "../../../apps/desktop/src/features/projects/workspaceHeaderPresentation.ts";
import { changeDetailStatus, changeDetailTerminal } from "../../../apps/desktop/src/features/projects/changeDetailStatusPresentation.ts";
import type { ChangeReadProjection, ChangeRuntimeView, RunningRuntimeActivity } from "../../../apps/desktop/src/types/projection.ts";
import type { Change, DefinitionRevision, Requirement } from "../../../apps/desktop/src/types/change.ts";

const allSections: ChangeDetailSectionId[] = [
  "definition",
  "requirements",
  "runtime",
  "history",
];

test("every Stage keeps the same Detail information architecture", () => {
  for (const stage of ["Draft", "Running", "Ready", "Done", "Cancelled"] as const) {
    assert.deepEqual(CHANGE_DETAIL_SECTION_ORDER[stage], ["definition", "requirements", "runtime", "history"]);
    assert.deepEqual(CHANGE_DETAIL_TAB_ORDER[stage], ["definition", "requirements", "runtime", "history"]);
  }
});

test("presentation policy keeps definition, review, runtime and history stable", () => {
  const available = allSections.map((id) => ({ id, content: id }));
  for (const stage of ["Draft", "Running", "Ready", "Done", "Cancelled"] as const) {
    assert.deepEqual(orderChangeDetailSections(stage, available).map((section) => section.id), CHANGE_DETAIL_SECTION_ORDER[stage]);
    assert.deepEqual(groupChangeDetailSections(stage, available).map((tab) => tab.id), CHANGE_DETAIL_TAB_ORDER[stage]);
  }
});

test("Draft omits runtime when no runtime content exists", () => {
  const available = allSections
    .filter((id) => ["history", "definition", "requirements"].includes(id))
    .map((id) => ({ id, content: id }));
  const draft = groupChangeDetailSections("Draft", available);

  assert.deepEqual(draft.map((tab) => tab.id), ["definition", "requirements", "history"]);
  assert.deepEqual(draft.find((tab) => tab.id === "history")?.sections.map((section) => section.id), ["history"]);
  assert.deepEqual(draft.find((tab) => tab.id === "definition")?.sections.map((section) => section.id), ["definition"]);
  assert.deepEqual(draft.find((tab) => tab.id === "requirements")?.sections.map((section) => section.id), ["requirements"]);
});


test("Discussion heading derives its title and context", () => {
  assert.deepEqual(
    chatWorkspaceHeading(
      { title: "Ship governed preview" },
      "Investigate the failing preview lifecycle",
      "Chat",
      "Changes overall context",
    ),
    {
      title: "Ship governed preview",
      context: "Investigate the failing preview lifecycle",
      contextTitle: "Investigate the failing preview lifecycle",
    },
  );
});

test("Changes overall Session and Draft headers have no queue subtitle", () => {
  assert.deepEqual(
    chatWorkspaceHeading(null, "Explore project semantics", "Discussion", null),
    { title: "Explore project semantics", context: null },
  );
  assert.deepEqual(chatWorkspaceHeading(null, "New session", "Discussion", null), { title: "New session", context: null });
});

test("other independent Session headers keep their scope context", () => {
  assert.deepEqual(
    chatWorkspaceHeading(null, "Explore project semantics", "Discussion", "All Specs"),
    { title: "Explore project semantics", context: "All Specs" },
  );
});

const requirement = (id: string): Requirement => ({ id, changeId: "change:summary", kind: "openSpec", spec: "summary",
  operation: "added", content: id, scenarios: [], contentFingerprint: `fingerprint:${id}` });
const summaryChange: Pick<Change, "definitionRevision" | "requirements"> = {
  requirements: [requirement("r1"), requirement("r2")], definitionRevision: null,
};
const revision = (approved: boolean, withProposal: boolean): DefinitionRevision => ({
  revision: 1, baseFrozenRevision: 0, approved,
  proposal: withProposal ? { description: "proposal", documents: { proposal: "", design: "", specs: [], tasks: "" } } : null,
});
const allowed = { status: "allowed" } as const;
function summaryRuntime(state: ChangeRuntimeView["state"]): ChangeRuntimeView {
  return { state, integrity: { status: "healthy" }, workspacePath: null, acceptProgress: null, acceptExecution: null,
    capabilities: { editDraft: allowed, editRuntimeSelection: allowed, materializeDefinition: allowed, approveAndRun: allowed, stop: allowed, resume: allowed,
      remove: allowed, rework: allowed, accept: allowed, recoverAccept: allowed, completeAccept: allowed, delete: allowed,
      beginImplementation: allowed, requestReady: allowed, reportBlocker: allowed},
    attempt: null };
}

const proof: ChangeReadProjection = { attempt: null, recordedBasis: null, candidate: null, gateResult: null, evidence: [], evidenceBindings: [],
      requirementEvidence: [
        { requirementKey: "r1", status: "approved", evidenceIds: [], bindingIds: [], reviewSummary: "Observed", reviewReason: "Observed", evidenceFeedback: [] },
        { requirementKey: "unrelated", status: "approved", evidenceIds: [], bindingIds: [], reviewSummary: "Observed", reviewReason: "Observed", evidenceFeedback: [] },
      ], bindings: [] };

test("first entry uses the stage default and preserves an explicit selection", () => {
  const expected = { Draft: "definition", Running: "runtime", Ready: "requirements", Done: "requirements", Cancelled: "history" };
  for (const stage of Object.keys(expected) as Array<keyof typeof expected>) {
    assert.equal(initialChangeDetailTab(stage), expected[stage]);
    assert.equal(initialChangeDetailTab(stage, "history"), "history");
  }
});

test("summary counts current requirement identities without inferring Accept or total completion", () => {
  const runtime = summaryRuntime({ stage: "ready", acceptance: { kind: "awaitingHuman" } });
  const status = changeDetailStatus(summaryChange, runtime, "zh-CN", null, proof)!;
  assert.equal(status.text, "等待验收");
  assert.equal(status.proof, "1 已通过 · 1 未验证");
  assert.equal(status.tab, "requirements");
  assert.equal(changeDetailStatus({ ...summaryChange, requirements: [] }, runtime, "zh-CN")!.proof, "");
  assert.equal(changeDetailStatus(summaryChange, null, "zh-CN"), null);
});

test("summary follows failure, recovery and integrity before normal status", () => {
  const runtime = summaryRuntime({ stage: "running", activity: { kind: "executing" }, attention: { interactionIds: ["interaction:fixture"] }, notices: ["attention"] });
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN")?.text, "有待处理事项");
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN", false), null);
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN")?.reason, null);
  runtime.state = { stage: "ready", acceptance: { kind: "recoverable", commandId: "c" } };
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN")?.text, "验收过程需要恢复");
  runtime.state = { stage: "done" };
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN"), null);
  runtime.integrity = { status: "inconsistent", violations: [] };
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN")?.text, "运行状态不一致");
  assert.equal(changeDetailStatus(summaryChange, runtime, "zh-CN")!.proof, "");
});

test("summary hides ordinary states and unconfirmed work without a human proposal", () => {
  for (const state of [
    { stage: "draft", activity: "editable" }, { stage: "done" }, { stage: "cancelled" },
    { stage: "running", activity: { kind: "executing" }, attention: null, notices: [] },
    { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] },
  ] satisfies ChangeRuntimeView["state"][]) assert.equal(changeDetailStatus(summaryChange, summaryRuntime(state), "zh-CN"), null);
  const runtime = summaryRuntime({ stage: "running", activity: { kind: "idle" }, attention: null, notices: [] });
  for (const pending of [null, revision(true, true)]) {
    assert.equal(changeDetailStatus({ ...summaryChange, definitionRevision: pending }, runtime, "zh-CN"), null);
  }
  const change = { ...summaryChange, definitionRevision: revision(false, true) };
  assert.equal(changeDetailStatus(change, runtime, "zh-CN")?.text, "等待确认定义修改");
  assert.equal(changeDetailStatus(change, runtime, "zh-CN")?.tab, "runtime");
  runtime.state = { stage: "running", activity: { kind: "idle" }, attention: { interactionIds: ["interaction:fixture"] }, notices: [] };
  assert.equal(changeDetailStatus(change, runtime, "zh-CN")?.text, "有待处理事项");
});

test("progress is informational and evidence counts belong only to acceptance review", () => {
  const states: ChangeRuntimeView["state"][] = [
    { stage: "ready", acceptance: { kind: "integrating", commandId: "c" } },
    { stage: "ready", acceptance: { kind: "finalizing", commandId: "c" } },
  ];
  for (const state of states) {
    const status = changeDetailStatus(summaryChange, summaryRuntime(state), "zh-CN")!;
    assert.equal(status.tab, null);
    assert.equal(status.proof, "");
    assert.equal(status.attention, false);
  }
});

test("terminal feedback needs an observed transition and does not infer execution success", () => {
  const running = (kind: RunningRuntimeActivity["kind"]) => summaryRuntime({
    stage: "running", activity: { kind }, attention: null, notices: [],
  });
  const done = summaryRuntime({ stage: "done" });
  assert.equal(changeDetailTerminal(null, done), null);
  assert.equal(changeDetailTerminal(done, done), null);
  assert.equal(changeDetailTerminal(summaryRuntime({ stage: "ready", acceptance: { kind: "finalizing", commandId: "c" } }), done), "accepted");
  assert.equal(changeDetailTerminal(running("idle"), running("executing")), "started");
  assert.equal(changeDetailTerminal(running("executing"), running("idle")), "ended");
  assert.equal(changeDetailTerminal(running("executing"), running("executing")), null);
  assert.equal(changeDetailTerminal(running("idle"), null), null);
  assert.equal(changeDetailTerminal(running("executing"), summaryRuntime({ stage: "cancelled" })), "cancelled");
  const failed = running("executing");
  failed.integrity = { status: "inconsistent", violations: [] };
  assert.equal(changeDetailTerminal(failed, running("idle")), null);
});
