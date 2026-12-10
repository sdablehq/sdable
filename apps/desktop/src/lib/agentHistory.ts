import { invoke } from "./desktopInvoke";
import type { AgentContentRange, AgentContentRangeRef, AgentEventPage, AgentPartPage, AgentTurnEventPage, DefinitionMaterialPage, DefinitionQualification, InitiativeConfirmationProgress } from "../types/session";

export async function listAgentEvents(sessionId: string, beforeCursor: string | null = null, limit = 50, retryHistory = false, restoreAgentHistory = true, includeDefinitionMaterials = true): Promise<AgentEventPage> {
  return invoke<AgentEventPage>("list_agent_events", { sessionId, beforeCursor, limit, retryHistory, restoreAgentHistory, includeDefinitionMaterials });
}

export async function readAgentTurnEvents(sessionId: string, turnId: string, beforeCursor: string | null = null, limit = 50): Promise<AgentTurnEventPage> {
  return invoke<AgentTurnEventPage>("read_agent_turn_events", { sessionId, turnId, beforeCursor, limit });
}

export async function readDefinitionMaterials(sessionId: string): Promise<DefinitionMaterialPage> {
  return invoke<DefinitionMaterialPage>("read_definition_materials", { sessionId });
}

export async function abandonDefinitionPlan(projectId: string, planId: string): Promise<{ kind: "abandoned" | "cancelling"; planId: string }> {
  return invoke("abandon_definition_plan", { projectId, planId });
}

export async function confirmInitiative(projectId: string, input: {
  initiativeId: string; versionId: string; fingerprint: string; commandId: string;
}): Promise<unknown> {
  return invoke("confirm_initiative", {
    projectId, commandId: input.commandId,
    initiativePlanId: input.initiativeId, versionId: input.versionId, fingerprint: input.fingerprint,
  });
}

export async function readInitiativeConfirmationProgress(projectId: string, input: {
  commandId: string; initiativeId: string; versionId: string;
}): Promise<InitiativeConfirmationProgress> {
  return invoke("read_initiative_confirmation_progress", {
    projectId, commandId: input.commandId,
    initiativePlanId: input.initiativeId, versionId: input.versionId,
  });
}

export async function readDefinitionQualification(projectId: string, proposalEventId: string): Promise<DefinitionQualification> {
  return invoke<DefinitionQualification>("read_definition_qualification", { projectId, proposalEventId });
}

export async function readAgentMessageParts(sessionId: string, eventId: string, beforeIndex: number | null = null, limit = 64): Promise<AgentPartPage> {
  return invoke<AgentPartPage>("read_agent_message_parts", { sessionId, eventId, beforeIndex, limit });
}

export async function readAgentContent(sessionId: string, eventId: string, range: AgentContentRangeRef, offset: number, maxBytes: number): Promise<AgentContentRange> {
  return invoke<AgentContentRange>("read_agent_content", {
    sessionId, eventId, partId: range.partId ?? null, field: range.field, index: range.index ?? null, offset, maxBytes,
  });
}
