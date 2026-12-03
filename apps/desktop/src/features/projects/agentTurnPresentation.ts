import type { AgentTurn } from "../../types/session";

export function latestAgentTurnError(turns: AgentTurn[]): string | null {
  const latest = turns.at(-1);
  return latest?.status === "failed" || latest?.outcome === "unknown" ? latest.error : null;
}
