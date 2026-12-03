import { invoke } from "./desktop";
import type { IntentConfigurationInput, IntentProjection } from "../types/agentIntent";

export function getAgentIntents(): Promise<IntentProjection> { return invoke("get_agent_intents"); }
export function saveAgentIntents(expectedRevision: string, configuration: IntentConfigurationInput): Promise<IntentProjection> {
  return invoke("save_agent_intents", { expectedRevision, configuration });
}
