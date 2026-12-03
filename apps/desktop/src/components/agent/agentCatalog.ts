import type { Translation } from "../../i18n/locales";
import type { AgentMetadataCache, AgentProbe, SessionStatus } from "../../types/session";

export const SUPPORTED_AGENT_IDS: AgentProbe["id"][] = ["codex", "claude", "opencode", "cursor", "deepseek", "pi"];

export const SUPPORTED_AGENT_NAMES: Record<AgentProbe["id"], string> = {
  codex: "Codex",
  claude: "Claude Code",
  deepseek: "DeepSeek",
  opencode: "OpenCode",
  pi: "Pi",
  cursor: "Cursor",
};

export function canOpenAgentInput(catalog: AgentMetadataCache, adapter: string | null | undefined): boolean {
  if (!adapter) return false;
  const probe = catalog.entries[adapter]?.probe;
  return probe?.state === "ready" && probe.chatCapable;
}

export function selectableAgents(catalog: AgentMetadataCache): { id: string; name: string }[] {
  return catalog.definitions
    .filter(definition => definition.mode === "conversational" && canOpenAgentInput(catalog, definition.adapter))
    .map(definition => ({ id: definition.adapter, name: definition.name }));
}

export function sessionStatusText(status: SessionStatus, t: Translation): string {
  switch (status) {
    case "disconnected": return t.agentDisconnected;
    case "connected": return t.agentConnected;
    case "archived": return t.agentArchived;
    case "connecting": return t.agentConnecting;
  }
}
