import assert from "node:assert/strict";
import { test } from "vitest";
import type { AgentIntent, IntentProjection, IntentResolution, IntentSelection } from "../../types/agentIntent";
import type { DefinitionPlanRecord } from "../../types/session";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import { firstUseGuideAgentReady, firstUseGuideCreatedChangeId, firstUseGuideNodeReady, reducedMotionActive } from "./firstUseGuideBasis";

const nodeRuntime = {
  available: true,
  supported: true,
  command: "/opt/node/bin/node",
  version: "24.0.0",
  minimumVersion: "22.20.0",
  source: "selected",
  npm: { command: "/opt/node/bin/npm", version: "11.5.0" },
};

const runtime: OpenSpecRuntimeStatus = {
  checks: [], node: nodeRuntime, executionBasis: null, nodeCandidates: [nodeRuntime], nodeSelection: "selected",
  cliAvailable: true, cliPath: "/opt/node/bin/openspec", cliVersion: "1.0.0",
};

function resolution(intent: AgentIntent, selection: IntentSelection | null): IntentResolution {
  return { intent, revision: 1, selection, failures: selection ? [] : ["not connected"] };
}

function projection(selection: IntentSelection | null): IntentProjection {
  return {
    configuration: { contentRevision: 1, revision: "r1", defaultSelections: [], intents: {}, subagentModelPreference: "balanced" },
    defaultStatuses: [], intentStatuses: {}, permissionModes: {}, retiredPromptFile: false, connectionError: null,
    triggerIntents: { changesNewSession: "discuss" } as IntentProjection["triggerIntents"],
    resolutions: {
      observe: resolution("observe", null),
      discuss: resolution("discuss", selection),
      draft: resolution("draft", null),
      execute: resolution("execute", null),
      review: resolution("review", null),
    },
  };
}

function plan(overrides: Partial<DefinitionPlanRecord>): DefinitionPlanRecord {
  return {
    planId: "plan-1", creationSequence: 1, latestProposalEventId: "proposal-1", currentProposalEventId: "proposal-1",
    fingerprint: "fingerprint", submissionEventId: null, terminal: false, abandoned: false, createdChange: null, ...overrides,
  };
}

test("Node step requires a supported executable", () => {
  assert.equal(firstUseGuideNodeReady(runtime), true);
  assert.equal(firstUseGuideNodeReady({ ...runtime, node: { ...nodeRuntime, command: null } }), false);
  assert.equal(firstUseGuideNodeReady({ ...runtime, node: { ...nodeRuntime, supported: false } }), false);
  assert.equal(firstUseGuideNodeReady(null), false);
});

test("Agent step follows the saved default selection used by a new discussion", () => {
  const selection: IntentSelection = { agent: "codex", model: "gpt", reasoningEffort: null, serviceTier: null, managedExecutionPermission: null, runtimeFingerprint: { agent: "codex", runtime: "cli" } };
  assert.equal(firstUseGuideAgentReady(projection(selection)), true);
  assert.equal(firstUseGuideAgentReady(projection(null)), false);
  assert.equal(firstUseGuideAgentReady(null), false);
});

test("Guide follows a registered plan that created a Draft Change", () => {
  assert.equal(firstUseGuideCreatedChangeId([], "p"), null);
  assert.equal(firstUseGuideCreatedChangeId([plan({})], "p"), null);
  assert.equal(firstUseGuideCreatedChangeId([plan({ createdChange: { id: "change-1", projectId: "p", title: "t", description: "d", stage: "Draft" } })], "p"), "change-1");
  assert.equal(firstUseGuideCreatedChangeId([plan({ createdChange: { id: "change-1", projectId: "p", title: "t", description: "d", stage: "Draft" }, abandoned: true })], "p"), null);
  const first = plan({ planId: "plan-brief", creationSequence: 1, createdChange: { id: "change-brief", projectId: "p", title: "项目简介", description: "d", stage: "Draft" } });
  assert.equal(firstUseGuideCreatedChangeId([first], "different"), null);
  const second = plan({ planId: "plan-guide", creationSequence: 2, createdChange: { id: "change-guide", projectId: "p", title: "上手指南", description: "d", stage: "Draft" } });
  assert.equal(firstUseGuideCreatedChangeId([first, second], "p"), "change-brief");
  assert.equal(firstUseGuideCreatedChangeId([{ ...first, abandoned: true }, second], "p"), "change-guide");
});

test("Effective reduced motion honors explicit appearance preference over OS media", () => {
  assert.equal(reducedMotionActive("true", false), true);
  assert.equal(reducedMotionActive("false", true), false);
  assert.equal(reducedMotionActive(undefined, true), true);
  assert.equal(reducedMotionActive(undefined, false), false);
});
