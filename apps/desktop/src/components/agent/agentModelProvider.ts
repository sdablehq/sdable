import type { AgentModelOption } from "../../types/session";

type ModelDisplay = Pick<AgentModelOption, "id" | "name" | "providerId">;

export function agentModelProviderId(option: Pick<AgentModelOption, "providerId"> | null | undefined): string | null {
  return option?.providerId ?? null;
}

export function agentModelLabel(option: ModelDisplay | null | undefined): string {
  if (!option) return "";
  const provider = agentModelProviderId(option);
  return provider ? `${option.name} · ${provider}` : option.name;
}
