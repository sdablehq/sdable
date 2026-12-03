import assert from "node:assert/strict";
import { test } from "vitest";
import { resolveAgentModelSelection } from "../../../apps/desktop/src/components/agent/resolveAgentModelSelection.ts";
import { agentModelLabel, agentModelProviderId } from "../../../apps/desktop/src/components/agent/agentModelProvider.ts";

const models = [{
  id: "model", name: "Model", description: null, isDefault: true,
  inputModalities: ["text"], imageInput: { accepted: false, reason: null }, defaultReasoningEffort: "high",
  supportedReasoningEfforts: ["low", "high"], defaultServiceTier: "fast",
  supportedServiceTiers: ["fast"],
}];

test("a new intent row does not adopt Provider defaults", () => {
  const empty = resolveAgentModelSelection(models, "", null, "", true);
  assert.equal(empty.model, "");
  assert.equal(empty.selectedModel, null);
  assert.equal(empty.reasoningEffort, null);
  assert.equal(empty.serviceTier, "");
  const chosen = resolveAgentModelSelection(models, "model", null, "", true);
  assert.equal(chosen.model, "model");
  assert.equal(chosen.reasoningEffort, null);
  assert.equal(chosen.serviceTier, "");
  assert.equal(chosen.supportsReasoningEffort, true);
  assert.equal(chosen.supportsServiceTier, true);
});

test("explicit standard speed and invalid saved choices remain visible", () => {
  const selected = resolveAgentModelSelection(models, "model", "retired", null, true);
  assert.equal(selected.reasoningEffort, "retired");
  assert.equal(selected.serviceTier, null);
  const missing = resolveAgentModelSelection(models, "retired-model", "high", "fast", true);
  assert.equal(missing.modelReady, false);
  assert.equal(missing.model, "retired-model");
});

test("Composer retains its existing initial choice behavior", () => {
  const composer = resolveAgentModelSelection(models, "", null);
  assert.equal(composer.model, "model");
  assert.equal(composer.reasoningEffort, "high");
  assert.equal(composer.serviceTier, "fast");
});

test("model display consumes only the Host provider fact", () => {
  const model = { id: "opaque", name: "GPT-5", providerId: "openai" };
  assert.equal(agentModelProviderId(model), "openai");
  assert.equal(agentModelLabel(model), "GPT-5 · openai");
  assert.equal(agentModelLabel({ id: "team/router/model", name: "Gateway" }), "Gateway");
  assert.equal(agentModelProviderId({}), null);
  assert.equal(agentModelLabel({ id: "unscoped-model", name: "Unscoped", providerId: null }), "Unscoped");
});
