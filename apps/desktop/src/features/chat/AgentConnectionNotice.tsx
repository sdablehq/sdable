import type { ReactNode } from "react";
import type { AgentConnectionLayers } from "../../types/session";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import { locales, type Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { agentConnectionDiagnostic, connectionStateLabel, connectionGuidance, installDetailLabel, useAgentConnectionAction, useAgentConnectionMaintenance } from "../../components/agent/agentConnection";
import "./AgentConnectionNotice.scss";

export function ComposerNotice({ title, detail, actions, children }: {
  title: string;
  detail?: ReactNode;
  actions?: ReactNode;
  children?: ReactNode;
}) {
  return <div className="agent-connection-notice" role="status">
    <div className="agent-connection-notice__row">
      <div className="agent-connection-notice__body">
        <span className="agent-connection-notice__state">{title}</span>
        {detail}
      </div>
      {actions && <div className="agent-connection-notice__actions">{actions}</div>}
    </div>
    {children}
  </div>;
}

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
  const auth = layers.nextAction === "authenticate";
  const failed = layers.nextAction === "connect" && (layers.connection.state === "failed" || Boolean(layers.connectionWarning));
  const detail = auth || failed ? null : connectionGuidance(layers, agentName, t) ?? installDetailLabel(layers, t);
  const explanation = auth ? layers.authentication.detail
    : failed ? layers.connectionWarning?.detail ?? layers.connection.detail : null;
  const candidate = action.candidate;
  const primary = auth && onAuthenticate ? t.agentOpenConfiguration : failed ? t.retry : action.label;
  const feedback = action.candidateNotice || (failed ? null : maintenance.notice);
  return <ComposerNotice
    title={failed ? t.agentConnectionFailed(agentName) : connectionStateLabel(layers, t)}
    detail={<>
      {detail && <small>{detail}</small>}
      <SourceExplanation text={explanation} locale={t === locales["en-US"] ? "en-US" : "zh-CN"} />
      {!candidate && feedback && <small>{feedback}</small>}
    </>}
    actions={<>
      {maintenance.label && <ActionButton purpose="assist" disabled={action.busy || maintenance.busy} onClick={() => void maintenance.run()}>
        {maintenance.busy ? maintenance.checking ? t.agentConnectorCheckingCandidate : t.agentConnectorUpgrading : maintenance.label}
      </ActionButton>}
      {auth && onRecheck && <IconButton purpose="assist" label={t.agentRefreshAuthentication} disabled={action.lifecycleBusy} onClick={() => onRecheck(adapter)}>
        <RefreshIcon aria-hidden="true" />
      </IconButton>}
      {!auth && <ErrorCopyButton projection={agentConnectionDiagnostic(agentName, layers, t)} copyLabel={t.copyConnectionDiagnostic} />}
      {!(candidate && ["install", "repair"].includes(layers.nextAction)) &&
        <ActionButton purpose="advance" disabled={action.lifecycleBusy} onClick={() => void action.run()}>
          {action.lifecycleBusy ? action.busyLabel : primary}
        </ActionButton>}
    </>}>
    {candidate && <div className="agent-connection-notice__candidate">
      <div className="agent-connection-notice__body">
        <span role="status">{t.agentConnectorCandidateFound(candidate.package, candidate.version)}</span>
        {candidate.releaseNotes && <small>{candidate.releaseNotes}</small>}
      </div>
      <div className="agent-connection-notice__actions">
        <ActionButton purpose="entry" disabled={!action.canInstallCandidate || maintenance.busy} onClick={() => void action.installCandidate()}>
          {t.agentConnectorInstallCandidate(candidate.version)}
        </ActionButton>
      </div>
    </div>}
  </ComposerNotice>;
}
