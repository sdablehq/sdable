import type { AgentModelSelectionValue } from "../../components/agent/AgentModelSelection";
import type { AgentModelParameters } from "../../lib/desktop";

export function requestedSelectionUpdate(
  current: AgentModelSelectionValue | undefined,
  requested: string,
  parameters: AgentModelParameters,
): AgentModelSelectionValue | null {
  if (!current || current.model !== requested) return null;
  if (parameters.readOnly) {
    return { model: parameters.model, reasoningEffort: null, serviceTier: null, readOnly: true };
  }
  if (current.readOnly) return { ...current, readOnly: false };
  return null;
}
