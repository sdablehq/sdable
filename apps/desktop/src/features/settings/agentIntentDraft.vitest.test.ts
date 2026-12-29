import assert from "node:assert/strict";
import { test } from "vitest";
import type { IntentProjection } from "../../types/agentIntent.ts";
import { blank, configurationSignature, type IntentDraft } from "./agentIntentDraft.ts";

function draft(): IntentDraft {
  return {
    rows: [{ ...blank(), agent: "codex", model: "model", managedExecutionPermission: "requestApproval", saved: true }],
    observation: { independent: false, assist: true },
    nodes: {
      observe: { selection: null, prompt: "", preferSubagents: false, reuseWorker: false },
      discuss: { selection: null, prompt: "original\n", preferSubagents: false, reuseWorker: false },
      draft: { selection: null, prompt: "", preferSubagents: false, reuseWorker: false },
      execute: { selection: null, prompt: "", preferSubagents: false, reuseWorker: false },
      review: { selection: null, prompt: "", preferSubagents: false, reuseWorker: false },
    },
    subagentModelPreference: "balanced",
  };
}

test("dirty tracks business values and becomes clean when edits are reverted", () => {
  const value = draft();
  const baseline = configurationSignature(value);
  value.rows[0]!.key = "new key";
  value.rows[0]!.saved = false;
  assert.equal(configurationSignature(value), baseline);
  value.nodes.discuss.prompt = "original";
  assert.notEqual(configurationSignature(value), baseline);
  value.nodes.discuss.prompt = "original\n";
  value.nodes.draft.preferSubagents = true;
  assert.notEqual(configurationSignature(value), baseline);
  assert.equal(value.nodes.discuss.preferSubagents, false);
  value.nodes.draft.preferSubagents = false;
  assert.equal(configurationSignature(value), baseline);
});

test("default order, selection parameters and global preference are semantic values", () => {
  const value = draft();
  value.rows.push({ ...blank(), agent: "other", model: "second" });
  const baseline = configurationSignature(value);
  value.rows.reverse();
  assert.notEqual(configurationSignature(value), baseline);
  value.rows.reverse();
  value.rows[0]!.reasoningEffort = "high";
  assert.notEqual(configurationSignature(value), baseline);
  value.rows[0]!.reasoningEffort = null;
  value.subagentModelPreference = "cost";
  assert.notEqual(configurationSignature(value), baseline);
  value.subagentModelPreference = "balanced";
  assert.equal(configurationSignature(value), baseline);
});

test("projection keeps independent node preferences and Review cannot acquire one", async () => {
  const { fromProjection } = await import("./agentIntentDraft.ts");
  const projection: IntentProjection = { configuration: {
    contentRevision: 1, revision: "fixture-revision",
    defaultSelections: [{ agent: "codex", model: "model", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "approveForMe", runtimeFingerprint: { agent: "codex", runtime: "fixture-acp" } }], subagentModelPreference: "capability",
    intents: {
      discuss: { selection: null, prompt: " exact \n", preferSubagents: true, reuseWorker: false },
      draft: { selection: null, prompt: "", preferSubagents: false, reuseWorker: false },
      execute: { selection: null, prompt: "", preferSubagents: true, reuseWorker: true },
      review: { selection: null, prompt: "review guidance", preferSubagents: true, reuseWorker: false },
    },
  },
    defaultStatuses: [], intentStatuses: {}, permissionModes: {},
    resolutions: {
      discuss: { intent: "discuss", revision: 1, selection: null, failures: [] },
      draft: { intent: "draft", revision: 1, selection: null, failures: [] },
      execute: { intent: "execute", revision: 1, selection: null, failures: [] },
      observe: { intent: "observe", revision: 1, selection: null, failures: [] },
      review: { intent: "review", revision: 1, selection: null, failures: [] },
    },
    triggerIntents: {
      projectAssistant: "discuss", changesNewSession: "discuss", changeNewSession: "draft",
      refinePlan: "draft", draftDefinition: "draft", approveAndRun: "execute",
      run: "execute", rerun: "execute", specsNewSession: "discuss",
      principlesNewSession: "discuss", guideNewSession: "discuss",
      settingsNewSession: "discuss", evidenceReview: "review",
    },
    retiredPromptFile: false, connectionError: null,
  };
  const value = fromProjection(projection);
  assert.equal(value.nodes.discuss.preferSubagents, true);
  assert.equal(value.nodes.draft.preferSubagents, false);
  assert.equal(value.nodes.execute.preferSubagents, true);
  assert.equal(value.nodes.execute.reuseWorker, true);
  assert.equal(value.nodes.draft.reuseWorker, false);
  assert.equal(value.nodes.discuss.reuseWorker, false);
  const withoutPreference: IntentProjection = {
    ...projection,
    configuration: {
      ...projection.configuration,
      intents: {
        ...projection.configuration.intents,
        execute: { selection: null, prompt: "", preferSubagents: true },
      },
    },
  };
  assert.equal(fromProjection(withoutPreference).nodes.execute.reuseWorker, true);
  const explicitFresh: IntentProjection = {
    ...projection,
    configuration: {
      ...projection.configuration,
      intents: {
        ...projection.configuration.intents,
        execute: { selection: null, prompt: "", preferSubagents: true, reuseWorker: false },
      },
    },
  };
  assert.equal(fromProjection(explicitFresh).nodes.execute.reuseWorker, false);
  const baseline = configurationSignature(value);
  value.nodes.execute.reuseWorker = false;
  assert.notEqual(configurationSignature(value), baseline);
  value.nodes.execute.reuseWorker = true;
  assert.equal(configurationSignature(value), baseline);
  assert.equal(value.nodes.review.preferSubagents, false);
  assert.equal(value.nodes.review.prompt, "review guidance");
  assert.equal(value.nodes.discuss.selection, null);
  assert.equal(value.nodes.discuss.prompt, " exact \n");
  assert.equal(value.rows[0]!.managedExecutionPermission, "approveForMe");
});

test("managed execution permission is a per-selection semantic value", () => {
  const value = draft();
  const baseline = configurationSignature(value);
  value.rows[0]!.managedExecutionPermission = "fullAccess";
  assert.notEqual(configurationSignature(value), baseline);
  value.rows[0]!.managedExecutionPermission = null;
  assert.notEqual(configurationSignature(value), baseline);
  value.rows[0]!.managedExecutionPermission = "requestApproval";
  assert.equal(configurationSignature(value), baseline);
});

test("same-value explicit reselection makes a changed Runtime saveable for defaults and nodes", async () => {
  const { editSelection, saveInput } = await import("./agentIntentDraft.ts");
  for (const target of ["default", "node"] as const) {
    const value = draft();
    const row = { ...value.rows[0]!, runtimeFingerprint: { agent: "codex", runtime: "old" } };
    if (target === "default") value.rows[0] = row;
    else value.nodes.discuss.selection = row;
    const baseline = configurationSignature(value);
    const reselected = editSelection(row, { model: row.model }, { agent: "codex", runtime: "current" });
    if (target === "default") value.rows[0] = reselected;
    else value.nodes.discuss.selection = reselected;
    assert.notEqual(configurationSignature(value), baseline);
    assert.equal(saveInput(reselected).revalidate, true);
    assert.equal("runtimeFingerprint" in saveInput(reselected), false);
  }
});

test("same-Runtime default and node edits reverted to original values remain clean", async () => {
  const { editSelection } = await import("./agentIntentDraft.ts");
  for (const target of ["default", "node"] as const) {
    const value = draft();
    const fingerprint = { agent: "codex", runtime: "same" };
    const row = { ...value.rows[0]!, runtimeFingerprint: fingerprint };
    if (target === "default") value.rows[0] = row;
    else value.nodes.discuss.selection = row;
    const baseline = configurationSignature(value);
    const edited = editSelection(row, { model: "other" }, fingerprint);
    const reverted = editSelection(edited, { model: row.model }, fingerprint);
    if (target === "default") value.rows[0] = reverted;
    else value.nodes.discuss.selection = reverted;
    assert.equal(reverted.saved, false);
    assert.equal(configurationSignature(value), baseline);
  }
});

test("observation settings affect the shared dirty state and revert cleanly", () => {
  const value = draft();
  const baseline = configurationSignature(value);
  value.observation.independent = true;
  const enabled = configurationSignature(value);
  assert.notEqual(enabled, baseline);
  value.observation.assist = false;
  assert.notEqual(configurationSignature(value), enabled);
  value.observation = { independent: false, assist: true };
  assert.equal(configurationSignature(value), baseline);
});
