import { selectionForTrigger, type IntentProjection } from "../../types/agentIntent";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { DefinitionPlanRecord } from "../../types/session";
import { activeDefinitionPlans } from "../chat/definitionPlanHistory";

export const FIRST_USE_GUIDE_LOCALE_KEY = "sdable.locale";

export function firstUseGuideNodeReady(runtime: OpenSpecRuntimeStatus | null): boolean {
  return Boolean(runtime?.node.available && runtime.node.supported && runtime.node.command);
}

export function firstUseGuideAgentReady(projection: IntentProjection | null): boolean {
  return selectionForTrigger(projection, "changesNewSession") !== null;
}

export function hasSavedLocalePreference(): boolean {
  try {
    return typeof window !== "undefined" && window.localStorage.getItem(FIRST_USE_GUIDE_LOCALE_KEY) !== null;
  } catch {
    return false;
  }
}

export function firstUseGuideCreatedChangeId(records: readonly DefinitionPlanRecord[] | undefined): string | null {
  if (!records?.length) return null;
  for (const { record } of activeDefinitionPlans([...records])) {
    const id = record.createdChange?.id;
    if (id) return id;
  }
  return null;
}
