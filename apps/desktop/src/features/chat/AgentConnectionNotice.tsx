import type { AgentConnectionLayers } from "../../types/session";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import { locales, type Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { agentConnectionDiagnostic, connectionStateLabel, connectionGuidance, installDetailLabel, useAgentConnectionAction, useAgentConnectionMaintenance } from "../../components/agent/agentConnection";
import "./AgentConnectionNotice.scss";

export function AgentConnectionNotice({ adapter, agentName, layers, t, onConnect, onRunLogin, onAuthenticate, onRecheck }: {
  adapter: string;
  agentName: string;
  layers: AgentConnectionLayers | null;
  t: Translation;
  onConnect: (adapter: string) => void;
  onRunLogin: (adapter: string) => Promise<unknown>;
  onAuthenticate?: (adapter: string) => void | Promise<unknown>;
  onRecheck?: (adapter: string) => void;
}) {
  const action = useAgentConnectionAction({ adapter, layers, t, onConnect, onRunLogin, onAuthenticate });
  const maintenance = useAgentConnectionMaintenance({ adapter, layers, t, onProbeCandidate: action.probeCandidate });
  if (!layers || action.label === null) return null;
  const detail = layers.nextAction === "authenticate" ? null : connectionGuidance(layers, agentName, t) ?? installDetailLabel(layers, t);
  return <div className="agent-connection-notice" role="status" aria-live="polite">
    <span className="agent-connection-notice__state">{connectionStateLabel(layers, t)}</span>
    {detail && <small className="agent-connection-notice__detail">{detail}</small>}
    {layers.nextAction === "authenticate" && <SourceExplanation text={layers.authentication.detail} locale={t === locales["en-US"] ? "en-US" : "zh-CN"} />}
    {!(action.candidate && ["install", "repair"].includes(layers.nextAction)) && <ActionButton purpose="advance" disabled={action.lifecycleBusy} onClick={() => void action.run()}>{action.lifecycleBusy ? action.busyLabel : layers.nextAction === "authenticate" && onAuthenticate ? t.agentOpenConfiguration : action.label}</ActionButton>}
    {maintenance.label && <ActionButton purpose="assist" disabled={action.busy || maintenance.busy} onClick={() => void maintenance.run()}>{maintenance.busy ? maintenance.checking ? t.agentConnectorCheckingCandidate : t.agentConnectorUpgrading : maintenance.label}</ActionButton>}
    {action.candidate && <div className="agent-connection-notice__candidate">
      <span className="agent-connection-notice__detail" role="status">{t.agentConnectorCandidateFound(action.candidate.package, action.candidate.version)}</span>
      <span className="agent-connection-notice__detail">{action.candidate.releaseNotes}</span>
      <ActionButton purpose="entry" disabled={!action.canInstallCandidate || maintenance.busy} onClick={() => void action.installCandidate()}>{t.agentConnectorInstallCandidate(action.candidate.version)}</ActionButton>
    </div>}
    {layers.nextAction === "authenticate" && onRecheck && <IconButton purpose="assist" label={t.agentRefreshAuthentication} disabled={action.lifecycleBusy} onClick={() => onRecheck(adapter)}><RefreshIcon aria-hidden="true" /></IconButton>}
    {layers.nextAction !== "authenticate" && <ErrorCopyButton projection={agentConnectionDiagnostic(agentName, layers, t)} copyLabel={t.copyConnectionDiagnostic} />}
    {!action.candidate && (action.candidateNotice || maintenance.notice) && <small className="agent-connection-notice__detail" role="status">{action.candidateNotice ?? maintenance.notice}</small>}
  </div>;
}
