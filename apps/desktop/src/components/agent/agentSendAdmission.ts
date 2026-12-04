import type { AgentInitializationState, AgentMetadataCache, AgentModelDiscovery } from "../../types/session";

export function agentModelAdmission(initialization: AgentInitializationState | undefined, discovery: AgentModelDiscovery | undefined, onDemand = false): boolean {
  if (initialization && initialization !== "ready") return false;
  if (onDemand) return true;
  return !discovery || discovery.state === "ready";
}

export function agentModelDiscoveryOnDemand(catalog: AgentMetadataCache, adapter: string | null | undefined): boolean {
  return Boolean(adapter && catalog.definitions.some(definition => definition.adapter === adapter && definition.modelDiscovery === "onDemand"));
}

export function agentSendAdmission(catalog: AgentMetadataCache, adapter: string | null | undefined): boolean {
  if (!adapter) return false;
  const initialization = catalog.initializationStates?.[adapter];
  const discovery = catalog.modelDiscovery?.[adapter];
  if (!agentModelAdmission(initialization, discovery, agentModelDiscoveryOnDemand(catalog, adapter))) return false;
  return initialization === "ready" || discovery?.state === "ready" || Boolean(catalog.conversationAvailable?.[adapter]);
}
