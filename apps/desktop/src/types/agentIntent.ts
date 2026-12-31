import type { AgentPermissionMode, AgentRuntimeFingerprint } from "./session.ts";

export type AgentIntent = "discuss" | "draft" | "execute" | "review" | "observe";
export type ObservationPolicy = { independent: boolean; assist: boolean };
export type AgentTrigger = "projectAssistant" | "changesNewSession" | "changeNewSession" | "refinePlan" | "draftDefinition" | "approveAndRun" | "run" | "rerun" | "specsNewSession" | "principlesNewSession" | "guideNewSession" | "settingsNewSession" | "evidenceReview";
export type IntentSelectionInput = { agent: string; model: string; reasoningEffort: string | null; serviceTier: string | null; managedExecutionPermission: AgentPermissionMode | null; revalidate?: boolean };
export type IntentSelection = IntentSelectionInput & { runtimeFingerprint: AgentRuntimeFingerprint };
export type IntentSettings = { selection: IntentSelection | null; prompt: string | null; preferSubagents: boolean; reuseWorker?: boolean; observation?: ObservationPolicy };
export type SubagentModelPreference = "cost" | "balanced" | "capability";
export type IntentConfiguration = { contentRevision: number; revision: string | null; defaultSelections: IntentSelection[]; intents: Partial<Record<AgentIntent, IntentSettings>>; subagentModelPreference: SubagentModelPreference };
export type IntentConfigurationInput = { defaultSelections: IntentSelectionInput[]; intents: Partial<Record<AgentIntent, { selection: IntentSelectionInput | null; prompt: string | null; preferSubagents: boolean; reuseWorker?: boolean; observation?: ObservationPolicy }>>; subagentModelPreference: SubagentModelPreference };
export type IntentSelectionStatus = { state: "unknown" | "checking" | "qualified" | "unavailable"; reason?: string };
export type RejectedCandidate = { agent: string; model: string; reason: "authentication" | "authenticationCheck" | "connection" | "runtime" | "catalog" | "model" | "capability" };
export type IntentResolution = { rejections?: RejectedCandidate[]; intent: AgentIntent; revision: number; selection: IntentSelection | null; displayTarget?: IntentSelection | null; failures: string[] };
export type IntentProjection = { connectionRevision?: string | null; configuration: IntentConfiguration; defaultStatuses: IntentSelectionStatus[]; intentStatuses: Partial<Record<AgentIntent, IntentSelectionStatus>>; resolutions: Record<AgentIntent, IntentResolution>; permissionModes: Record<string, AgentPermissionMode[]>; triggerIntents: Record<AgentTrigger, AgentIntent>; retiredPromptFile: boolean; connectionError: string | null; connectionDiagnostic?: import("./errors.ts").AppResponse | null };

export function selectionForTrigger(projection: IntentProjection | null, trigger: AgentTrigger) {
  const intent = projection?.triggerIntents[trigger];
  return intent ? projection?.resolutions[intent]?.selection ?? null : null;
}

export function displayTargetForTrigger(projection: IntentProjection | null, trigger: AgentTrigger) {
  const intent = projection?.triggerIntents[trigger];
  return intent ? projection?.resolutions[intent]?.displayTarget ?? selectionForTrigger(projection, trigger) : null;
}
