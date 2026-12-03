import type { AgentConnectorUpdateState, AgentConnectorStatus } from "../../apps/desktop/src/types/session.ts";

export async function installVerifiedAgentConnector(
  adapter: string,
  check: () => Promise<AgentConnectorUpdateState[]>,
  install: (confirmationToken: string) => Promise<AgentConnectorStatus>,
): Promise<AgentConnectorStatus> {
  const observation = (await check()).find(state => state.adapter === adapter);
  const candidate = observation?.state === "checked" ? observation.candidate : null;
  if (!candidate) throw new Error(`No verified connector target is available for ${adapter}`);
  if (candidate.definition.adapter !== adapter) throw new Error("Host returned a different Agent target");
  return install(candidate.confirmationToken);
}
