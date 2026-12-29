import type { AgentIntent, AgentTrigger, IntentProjection, IntentSelectionInput, IntentResolution } from "../../../apps/desktop/src/types/agentIntent";

export function intentFixture(choice: IntentSelectionInput | null = { agent: "codex", model: "model", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "requestApproval" }): IntentProjection {
  const selection = choice ? { ...choice, runtimeFingerprint: { agent: choice.agent, runtime: "fixture-acp" } } : null;
  const intents: AgentIntent[] = ["discuss", "draft", "execute", "review", "observe"];
  const triggerIntents: Record<AgentTrigger, AgentIntent> = {
    projectAssistant: "discuss", changesNewSession: "discuss", changeNewSession: "draft", refinePlan: "draft", draftDefinition: "draft",
    approveAndRun: "execute", run: "execute", rerun: "execute", specsNewSession: "discuss", principlesNewSession: "discuss",
    guideNewSession: "discuss", settingsNewSession: "discuss", evidenceReview: "review",
  };
  return {
    configuration: { contentRevision: 1, revision: "000000000000000000000000000000000000000000000001", defaultSelections: selection ? [selection] : [], intents: {}, subagentModelPreference: "balanced" },
    defaultStatuses: selection ? [{ state: "qualified" }] : [], intentStatuses: {},
    permissionModes: { codex: ["requestApproval", "approveForMe", "fullAccess"], claude: ["requestApproval", "approveForMe"] },
    resolutions: Object.fromEntries(intents.map((intent): [AgentIntent, IntentResolution] => [intent, { intent, revision: 1, selection, failures: [] }])) as IntentProjection["resolutions"],
    triggerIntents, retiredPromptFile: false, connectionError: null,
  };
}
