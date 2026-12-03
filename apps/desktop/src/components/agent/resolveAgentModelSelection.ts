import type { AgentModelOption } from "../../types/session";

export function resolveAgentModelSelection(models: AgentModelOption[] | undefined, model: string, reasoningEffort: string | null | undefined, serviceTier?: string | null, preserveEmpty = false) {
  const selectedModel = model ? models?.find((option) => option.id === model) ?? null : preserveEmpty ? null : models?.find((option) => option.isDefault) ?? models?.[0] ?? null;
  const reasoningEfforts = selectedModel?.supportedReasoningEfforts ?? [];
  const selectedReasoningEffort = preserveEmpty ? reasoningEffort ?? null : reasoningEffort && reasoningEfforts.includes(reasoningEffort)
    ? reasoningEffort
    : selectedModel?.defaultReasoningEffort && reasoningEfforts.includes(selectedModel.defaultReasoningEffort)
      ? selectedModel.defaultReasoningEffort
      : reasoningEfforts[0] ?? null;
  const serviceTiers = selectedModel?.supportedServiceTiers ?? [];
  const selectedServiceTier = preserveEmpty || serviceTier === null ? serviceTier ?? null : serviceTier && serviceTiers.includes(serviceTier)
    ? serviceTier
    : selectedModel?.defaultServiceTier && serviceTiers.includes(selectedModel.defaultServiceTier)
      ? selectedModel.defaultServiceTier
      : null;
  return {
    modelReady: selectedModel !== null,
    selectedModel,
    model: selectedModel?.id ?? model,
    reasoningEfforts,
    reasoningEffort: selectedReasoningEffort,
    supportsReasoningEffort: reasoningEfforts.length > 0,
    serviceTiers,
    serviceTier: selectedServiceTier,
    supportsServiceTier: serviceTiers.length > 0,
  };
}
