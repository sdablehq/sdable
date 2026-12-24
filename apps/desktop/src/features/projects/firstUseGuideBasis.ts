import { selectionForTrigger, type IntentProjection } from "../../types/agentIntent";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { DefinitionPlanRecord } from "../../types/session";

export function firstUseGuideNodeReady(runtime: OpenSpecRuntimeStatus | null): boolean {
  return Boolean(runtime?.node.available && runtime.node.supported && runtime.node.command);
}

export function firstUseGuideAgentReady(projection: IntentProjection | null): boolean {
  return selectionForTrigger(projection, "changesNewSession") !== null;
}

export function reducedMotionActive(attribute: string | undefined, mediaMatches: boolean): boolean {
  if (attribute === "true") return true;
  if (attribute === "false") return false;
  return mediaMatches;
}

export function firstUseGuideCreatedChangeId(records: readonly DefinitionPlanRecord[] | undefined, projectId: string): string | null {
  for (const record of records ?? []) {
    const change = record.createdChange;
    if (!record.abandoned && change?.projectId === projectId && change.stage === "Draft") return change.id;
  }
  return null;
}
