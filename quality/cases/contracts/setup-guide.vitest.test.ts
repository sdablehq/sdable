import assert from "node:assert/strict";
import { test } from "vitest";
import { setupGuideNodeReady, setupGuideReadyAgentIds } from "../../../apps/desktop/src/features/projects/setupGuide.ts";
import type { OpenSpecRuntimeStatus } from "../../../apps/desktop/src/types/semantics.ts";
import type { AgentConfiguration, AgentModelOption, AgentProbe } from "../../../apps/desktop/src/types/session.ts";

const nodeRuntime = {
  available: true,
  supported: true,
  command: "/opt/node/bin/node",
  version: "24.0.0",
  minimumVersion: "22.20.0",
  source: "selected",
  npm: { command: "/opt/node/bin/npm", version: "11.5.0" },
};

test("Node step requires a supported executable", () => {
  const runtime: OpenSpecRuntimeStatus = {
    checks: [],
    node: nodeRuntime, executionBasis: null, nodeCandidates: [nodeRuntime], nodeSelection: "selected",
    cliAvailable: true, cliPath: "/opt/node/bin/openspec", cliVersion: "1.0.0",
  };
  assert.equal(setupGuideNodeReady(runtime), true);
  assert.equal(setupGuideNodeReady({ ...runtime, node: { ...nodeRuntime, command: null } }), false);
  assert.equal(setupGuideNodeReady({ ...runtime, node: { ...nodeRuntime, supported: false } }), false);
});

test("Agent step requires a preferred chat-capable ready Agent with a model", () => {
  const configuration: AgentConfiguration = { revision: null, customAgents: [], runtimeSelections: {}, authenticationSelections: {}, preferredAgents: ["codex"] };
  const probe: AgentProbe = { id: "codex", name: "Codex", runtimeContract: "codex", state: "ready", executablePath: "/opt/codex", version: "1",
    account: null, accountSignedIn: true, accountAuthenticationChecked: true, accountAuthenticationDetail: null, apiKeyStored: false,
    authenticated: true, authMethod: "cli", chatCapable: true, customPath: false, detail: null };
  const model: AgentModelOption = { id: "gpt", name: "GPT", description: null, isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null },
    defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] };
  const models = { codex: [model] };
  assert.deepEqual(setupGuideReadyAgentIds([probe], configuration, models), ["codex"]);
  assert.deepEqual(setupGuideReadyAgentIds([{ ...probe, chatCapable: false }], configuration, models), []);
  assert.deepEqual(setupGuideReadyAgentIds([probe], configuration, { codex: [] }), []);
  assert.deepEqual(setupGuideReadyAgentIds([probe], { ...configuration, preferredAgents: [] }, models), []);
});
