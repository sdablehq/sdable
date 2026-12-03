import type { AgentInitializationState, AgentMetadataCache, AgentModelDiscovery } from "../../types/session";

export function agentModelAdmission(initialization: AgentInitializationState | undefined, discovery: AgentModelDiscovery | undefined): boolean {
  if (initialization && initialization !== "ready") return false;
  return !discovery || discovery.state === "ready";
}

export function agentSendAdmission(catalog: AgentMetadataCache, adapter: string | null | undefined): boolean {
  if (!adapter) return false;
  const initialization = catalog.initializationStates?.[adapter];
  const discovery = catalog.modelDiscovery?.[adapter];
  if (!agentModelAdmission(initialization, discovery)) return false;
  return initialization === "ready" || discovery?.state === "ready" || Boolean(catalog.conversationAvailable?.[adapter]);
}
