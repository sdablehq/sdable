import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { AgentConfiguration, AgentModelOption, AgentProbe } from "../../types/session";

export function setupGuideNodeReady(runtime: OpenSpecRuntimeStatus | null): boolean {
  return Boolean(runtime?.node.available && runtime.node.supported && runtime.node.command);
}

export function setupGuideReadyAgentIds(
  probes: AgentProbe[],
  configuration: AgentConfiguration | null,
  modelsByAdapter: Record<string, AgentModelOption[]>,
): string[] {
  return (configuration?.preferredAgents ?? []).filter((id) => {
    const probe = probes.find((candidate) => candidate.id === id);
    return probe?.state === "ready" && probe.chatCapable && (modelsByAdapter[id]?.length ?? 0) > 0;
  });
}
