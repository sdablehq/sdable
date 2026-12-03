import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { runApplicationAgentOperation } from "../../state/application/agentOperations";
import { refreshAgentCatalog } from "./useApplicationAgents";
import { checkAgentRuntime } from "../../lib/desktop";
import { CheckList } from "../../components/ui/CheckList";
import { ProgressSteps } from "../../components/ui/ProgressSteps";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { CustomAgentsDialog } from "./CustomAgentsDialog";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AddIcon, AppCliIcon, AppIcon, CheckIcon, CliIcon, EditIcon, RefreshIcon, WarningIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { IconButton } from "../../components/ui/IconButton";
import { PreferredAgentsSelect } from "./PreferredAgentsSelect";
import { AgentIcon } from "../../components/agent/AgentIcon";
import { AgentModelStatus } from "../../components/agent/AgentModelStatus";
import { locales, type Translation } from "../../i18n/locales";
import type { AgentAuthenticationOptionStatus, AgentConfiguration, AgentConnectionLayers, AgentConnectionState, AgentIntegrationDefinition, AgentMetadataEntry, AgentModelDiscovery, AgentModelOption, AgentProbe, CustomAgentDefinition } from "../../types/session";
import { refreshAgentAccountAuthentication, cancelAgentConnectorInstall } from "../../lib/desktop";
import { SUPPORTED_AGENT_IDS, SUPPORTED_AGENT_NAMES } from "../../components/agent/agentCatalog";
import { agentConnectionDiagnostic, agentConnectionLocksSettings, agentConnectionUsable, connectionGuidance, connectionStateLabel, findConnectionLayers, useAgentConnectionAction, useAgentConnectionMaintenance } from "../../components/agent/agentConnection";
import { type ApplicationCommandError, type ErrorPresentation } from "../../lib/errors";
import { useApplicationStore } from "../../state/application/useApplicationStore";

type AdapterId = string;
type AgentConnectionsPanelProps = {
  variant?: "settings" | "guide";
  initialAdapter?: string | undefined;
  probes: AgentProbe[];
  configuration: AgentConfiguration | null;
  error: string | ApplicationCommandError | null;
  observationHistorical?: boolean;
  observationError?: ApplicationCommandError | null;
  onConnect: (adapter: AdapterId) => void;
  onRunLogin: (adapter: AdapterId) => Promise<AgentAuthenticationOptionStatus | null>;
  onOpenAuthConfiguration: (adapter: AdapterId) => void;
  onSaveApiKey: (adapter: AdapterId, apiKey: string) => Promise<boolean>;
  onRemoveApiKey: (adapter: AdapterId) => Promise<boolean>;
  onAuthenticationChange: (adapter: AdapterId, authenticationId: string) => void;
  onUseSystem: (adapter: AdapterId) => void;
  onUseCodexApp: () => void;
  modelsByAdapter: Record<string, AgentModelOption[]>;
  metadataEntries: Record<string, AgentMetadataEntry>;
  connectionStatesByAdapter: Record<string, AgentConnectionState>;
  connectionDetailsByAdapter: Record<string, string | null>;
  connectionLayers?: AgentConnectionLayers[];
  definitions: AgentIntegrationDefinition[];
  customAgents?: CustomAgentDefinition[];
  modelDiscovery?: Record<string, AgentModelDiscovery> | undefined;
  modelDiscoveryDiagnostics?: Record<string, NonNullable<AgentModelDiscovery["diagnostic"]>> | undefined;
  onRetryModels?: (adapter: string) => void;
  onPreferredAgentsChange: (adapters: string[]) => void;
  t: Translation;
};


function authenticationOptionLabel(option: AgentIntegrationDefinition["authenticationOptions"][number], t: Translation) {
  if (option.credentialKind === "account") return t.agentAccount;
  if (option.credentialKind === "providerCredentials") return t.agentProviderAuth;
  return option.label;
}

function runtimeIcon(option: AgentIntegrationDefinition["runtimeOptions"][number]) {
  if (option.label.includes("/")) return AppCliIcon;
  if (option.id.endsWith("-app")) return AppIcon;
  return CliIcon;
}

export function AgentConnectionsPanel({
  variant = "settings",
  initialAdapter,
  probes,
  configuration,
  error,
  observationHistorical = false,
  observationError = null,
  onConnect,
  onRunLogin,
  onOpenAuthConfiguration,
  onSaveApiKey,
  onRemoveApiKey,
  onAuthenticationChange,
  onUseSystem,
  onUseCodexApp,
  modelsByAdapter,
  connectionStatesByAdapter,
  connectionDetailsByAdapter,
  connectionLayers,
  definitions,
  modelDiscovery,
  modelDiscoveryDiagnostics,
  onRetryModels,
  onPreferredAgentsChange,
  t,
}: AgentConnectionsPanelProps) {
  const [selected, setSelected] = useState<AdapterId>(initialAdapter ?? "codex");
  const selectedOperationBusy = useApplicationStore(data => data.agentFeedback.operations[selected] !== undefined);
  const [apiKey, setApiKey] = useState("");
  const [editingApiKey, setEditingApiKey] = useState(false);
  const apiKeyFocusRequested = useRef(false);
  const focusApiKey = useCallback((input: HTMLInputElement | null) => {
    if (input && apiKeyFocusRequested.current) {
      apiKeyFocusRequested.current = false;
      input.focus();
    }
  }, []);
  const [apiKeyEditorDismissed, setApiKeyEditorDismissed] = useState(false);
  const [confirmingApiKeyRemoval, setConfirmingApiKeyRemoval] = useState(false);
  const [refreshingAuthentication, setRefreshingAuthentication] = useState<string | null>(null);
  const [customDialogOpen, setCustomDialogOpen] = useState(Boolean(initialAdapter && configuration?.customAgents.some(agent => agent.id === initialAdapter)));
  const [pendingSelection, setPendingSelection] = useState<{ adapter: string; kind: "runtime" | "authentication"; id: string; label: string } | null>(null);
  const layers = connectionLayers?.find((layer) => layer.adapter === selected) ?? null;
  const connectionAction = useAgentConnectionAction({ adapter: selected, layers, t, onConnect, onRunLogin, onAuthenticate: () => {
    const definition = definitions.find(item => item.adapter === selected);
    const id = configuration?.authenticationSelections[selected] ?? definition?.authenticationOptions[0]?.id;
    const option = definition?.authenticationOptions.find(item => item.id === id);
    if (option?.interaction === "login" && option.credentialKind === "account") { void onRunLogin(selected); return; }
    if (option?.interaction === "secretEditor") { setEditingApiKey(true); setApiKeyEditorDismissed(false); return; }
    if (!configuration?.customAgents.some(agent => agent.id === selected) && option?.interaction === "providerConfiguration") { onOpenAuthConfiguration(selected); return; }
    setCustomDialogOpen(true);
  } });
  const [installProgress, setInstallProgress] = useState<{ adapter: string; identity: string } | null>(null);
  useEffect(() => { setInstallProgress(current => current?.adapter === selected ? current : null); }, [selected]);
  function installConnector() {
    setInstallProgress({ adapter: selected, identity: crypto.randomUUID() });
    return connectionAction.installCandidate();
  }
  const connectionMaintenance = useAgentConnectionMaintenance({ adapter: selected, layers, t, onProbeCandidate: connectionAction.probeCandidate });
  const awaitingConfiguration = definitions.length === 0;
  const agents = useMemo(
    () => definitions.length > 0
      ? [...definitions].sort((a, b) => Number(a.mode === "configurationOnly") - Number(b.mode === "configurationOnly")).map((definition) => ({ id: definition.adapter, label: definition.name }))
      : SUPPORTED_AGENT_IDS.map((id) => ({ id, label: SUPPORTED_AGENT_NAMES[id] })),
    [definitions],
  );
  const agent = agents.find((item) => item.id === selected);
  const definition = definitions.find((item) => item.adapter === selected);
  const agentName = agent?.label ?? selected;
  const selectedDiscovery = modelDiscovery?.[selected];
  const selectedConnectionState = connectionStatesByAdapter[selected] ?? "disconnected";
  const selectedConnectionDetail = connectionDetailsByAdapter[selected] ?? null;
  const selectedAuthenticationId = configuration?.authenticationSelections[selected]
    ?? definition?.authenticationOptions[0]?.id
    ?? "";
  const operationBusy = selectedOperationBusy || refreshingAuthentication?.startsWith(`${selected}:`) === true || layers?.connection.state === "connecting";
  const selectedRuntimeId = configuration?.runtimeSelections[selected] ?? definition?.runtimeOptions[0]?.id;
  const authenticationOptions = definition?.authenticationOptions ?? [];
  const selectedAuthenticationStatuses = layers?.authentication.options
    ?? authenticationOptions.map((option): AgentAuthenticationOptionStatus => ({ authenticationId: option.id, state: "unchecked", account: null, detail: null }));
  const preferredAgents = configuration?.preferredAgents ?? [];
  const showEditor = variant === "settings" || preferredAgents.includes(selected);
  const settingsLocked = layers ? agentConnectionLocksSettings(layers) : false;
  const guidance = layers ? connectionGuidance(layers, agentName, t) : null;
  const stepLabels: Record<string, string> = {
    node: t.agentStepNode,
    availability: t.agentStepAvailable,
    install: t.agentStepInstall,
    authentication: t.agentAuthentication,
    connection: t.agentStepConnection,
    capability: t.agentCheckCapability,
  };

  function applySelection(selection: NonNullable<typeof pendingSelection>) {
    if (selection.kind === "authentication") onAuthenticationChange(selection.adapter, selection.id);
    else if (selection.id === "codex-app") onUseCodexApp();
    else onUseSystem(selection.adapter);
  }
  function requestSelection(kind: "runtime" | "authentication", id: string, label: string) {
    if (layers?.configurationLocked || (kind === "runtime" ? id === selectedRuntimeId : id === selectedAuthenticationId)) return;
    const selection = { adapter: selected, kind, id, label };
    if (layers?.connection.state === "connected") setPendingSelection(selection);
    else applySelection(selection);
  }

  const connectionDiagnostic: ErrorPresentation | null = layers
    ? agentConnectionDiagnostic(agentName, layers, t)
    : null;

  async function refreshAccountAuthentication(adapter: AdapterId, authenticationId: string) {
    const refreshKey = `${adapter}:${authenticationId}`;
    setRefreshingAuthentication(refreshKey);

    try {
      await refreshAgentAccountAuthentication(adapter);
    } catch {  } finally {
      setRefreshingAuthentication(null);
    }
  }

  useEffect(() => {
    setApiKey("");
    setEditingApiKey(false);
    setApiKeyEditorDismissed(false);
    setConfirmingApiKeyRemoval(false);
  }, [selected, selectedAuthenticationId]);




  useEffect(() => {
    if (!pendingSelection) return;
    const cancel = (event: KeyboardEvent) => { if (event.key === "Escape") setPendingSelection(null); };
    window.addEventListener("keydown", cancel);
    return () => window.removeEventListener("keydown", cancel);
  }, [pendingSelection]);

  const guide = variant === "guide";
  const protocol = definition?.connectionProtocol ?? null;
  const managedConnector = protocol?.delivery === "managed";
  const showConnectionTable = (definition?.runtimeOptions.length ?? 0) > 0 || authenticationOptions.length > 0 || protocol !== null || definition?.mode === "conversational";

  const selectedAuthenticationStatus = selectedAuthenticationStatuses.find((candidate) => candidate.authenticationId === selectedAuthenticationId) ?? null;
  const selectedAuthenticationOption = authenticationOptions.find((candidate) => candidate.id === selectedAuthenticationId) ?? null;
  const apiKeyEditorOpen = selectedAuthenticationOption?.credentialKind === "apiKey"
    && (editingApiKey || (selectedAuthenticationStatus?.state === "missing" && !apiKeyEditorDismissed));

  const runtimeAvailability = layers?.availability.options ?? [];
  const selectedRuntimeAvailability = runtimeAvailability.find((option) => option.id === selectedRuntimeId) ?? null;
  const runtimeObservation = (option: (typeof runtimeAvailability)[number] | null) => {
    if (!option) return null;
    if (option.available) return option.version ?? t.agentRuntimePresent;
    return t.agentRuntimeUnavailable;
  };
  const authenticationStatusText = (option: AgentIntegrationDefinition["authenticationOptions"][number], status: AgentAuthenticationOptionStatus | null) => {
    if (!status || status.state === "unchecked") return t.projectionNotChecked;
    if (status.state === "error") return t.agentAuthenticationCheckFailed;
    if (status.state === "ready") return option.credentialKind === "apiKey" ? t.agentApiKeyConfigured : t.agentSignedIn;
    if (option.credentialKind === "providerCredentials") return t.agentCredentialsNotConfigured;
    return option.credentialKind === "account" ? t.agentNotSignedIn : t.agentApiKeyNotConfigured;
  };

  const connectorRows = managedConnector && <>
    <div className="agent-connection-table__row"><div className="agent-connection-table__label">{t.agentStepInstall}</div><div className="agent-connection-table__value">
      <span>{layers?.install.version ? `v${layers.install.version}` : t.agentConnectorNotInstalled}</span>
      <ActionButton type="button" purpose="assist" disabled={operationBusy || !connectionAction.canProbeCandidate} onClick={() => void connectionAction.probeCandidate()}>{t.agentConnectionActionRefreshUpdateConnector}</ActionButton>
      {connectionAction.candidateNotice && <small role="status">{connectionAction.candidateNotice}</small>}
      {layers?.connectorUpdate?.diagnostic && <ErrorProjection error={layers.connectorUpdate.diagnostic} fallback={t.unknownError} title={t.errorTitle} width="100%" />}
    </div></div>
    {connectionAction.candidate && <div className="agent-connection-table__row" role="group" aria-label={t.agentStepInstall}>
      <div className="agent-connection-table__label">{t.agentStepInstall}</div><div className="agent-connection-table__value">
        <span className="agent-requirement-status" role="status">{t.agentConnectorCandidateFound(connectionAction.candidate.package, connectionAction.candidate.version)}</span>
        <p className="agent-connection-summary__detail">{connectionAction.candidate.releaseNotes}</p>
        <details><summary>{t.agentConnectorSupportSource}</summary><small>{t.agentConnectorCandidateSource(connectionAction.candidate.source)}</small></details>
        <small className="agent-connection-summary__detail">{connectionAction.candidate.upstreamVersion ? t.agentConnectorUpstreamVersion(connectionAction.candidate.upstreamVersion) : t.agentConnectorUpstreamUnknown}</small>
        <small className="agent-connection-summary__detail">{connectionAction.candidate.selectedClient ? t.agentConnectorSelectedClientVersion(connectionAction.candidate.selectedClient.version) : t.agentConnectorSelectedClientUnknown}</small>
        <div className="agent-connector-verification">
          <small>{t.agentConnectorVerificationRecords}</small>
          {connectionAction.candidate.verifiedAgainst?.length
            ? <ul>{connectionAction.candidate.verifiedAgainst.map((record, index) => <li key={`${record.hostVersion}:${record.clientVersion}:${index}`}>{t.agentConnectorVerificationDetail(record.hostVersion, record.clientVersion, record.capabilities.join(", ") || t.agentConnectorNoCapabilities, record.evidence)}</li>)}</ul>
            : <span role="status">{t.agentConnectorVerificationUnknown}</span>}
        </div>
        <div className="agent-connection-summary__actions">
          <ActionButton type="button" purpose="entry" disabled={operationBusy || !connectionAction.canInstallCandidate || connectionMaintenance.busy} onClick={() => void installConnector()}>{connectionAction.busy ? connectionAction.busyLabel : t.agentConnectorInstallCandidate(connectionAction.candidate.version)}</ActionButton>
        </div>
      </div>
    </div>}
  </>;

  return <div className={guide ? "agent-console agent-console--guide" : "agent-console"}>
    <section className="agent-console__group agent-connections">
    <div className="agent-console__agent-scope">
    <div className="agent-connections-heading">
      <h2 className="agent-connections-title">{t.agentConnections}</h2>
    </div>

    {!guide && <nav className="agent-console__tabs" aria-label={t.agentsTitle}>
      {agents.map((agent) => {
        const pendingSupport = definitions.find((definition) => definition.adapter === agent.id)?.mode === "configurationOnly";
        const agentLayers = findConnectionLayers(connectionLayers, agent.id);
        const usable = agentConnectionUsable(agentLayers);
        return <button type="button" className={selected === agent.id ? "active" : ""} onClick={() => setSelected(agent.id)} title={pendingSupport ? t.agentPendingSupport : agentLayers ? connectionStateLabel(agentLayers, t) : t.agentNotConnected} disabled={pendingSupport} key={agent.id}>
        <span className="agent-tab-mark"><AgentIcon agent={agent.id} className="agent-brand-icon--tab" />{usable && <CheckIcon size={10} aria-label={t.agentReady} className="agent-tab-usable" />}</span>{agent.label}
        {pendingSupport && <small className="agent-support-tag">{t.agentPendingSupport}</small>}
      </button>;
      })}
      {}
      <IconButton className="agent-tab-add" label={t.customAgents} purpose="entry" onClick={() => setCustomDialogOpen(true)}><AddIcon size={15} aria-hidden="true" /></IconButton>
    </nav>}

    {layers && <div className="agent-connection-summary">
      <CheckList observationLabel={observationHistorical ? t.checksPreviousObservation : undefined} checks={layers.checks} label={t.agentChecks} t={t} orientation="horizontal" density="compact"
        title={check => stepLabels[check.id] ?? check.title}
        reason={reason => t.agentCheckReason(reason.code) ?? t.acceptCheckReasonUnavailable} />
      {!(connectionAction.candidate && ["install", "repair"].includes(layers?.nextAction ?? "")) && (connectionAction.label || connectionAction.lifecycleBusy) && <ActionButton type="button" purpose="assist" disabled={operationBusy || connectionAction.lifecycleBusy} onClick={() => void (connectionAction.canInstallCandidate && ["install", "repair"].includes(layers.nextAction) ? installConnector() : connectionAction.run())}>{connectionAction.lifecycleBusy ? connectionAction.busyLabel : connectionAction.label}</ActionButton>}
      {installProgress?.adapter === selected && <OperationStatusDialog key={installProgress.identity} identity={installProgress.identity} title={t.agentStepInstall}
        busy={connectionAction.installing} error={layers.connectorUpdate?.diagnostic} detail={layers.connectorUpdate?.state === "installing" ? layers.connectorUpdate.detail : null}
        onCancel={() => { void cancelAgentConnectorInstall(selected); }} cancelLabel={t.agentConnectorCancelWait} t={t} />}
      {connectionAction.installing && !installProgress && <ProgressSteps identity={`agent-install:${selected}`} locale={t === locales["en-US"] ? "en-US" : "zh-CN"}
        orientation="horizontal" label={t.agentConnectionProgress} className="agent-connection-operation"
        items={[{ id: "install", status: "running", title: t.agentStepInstall, detail: layers.connectorUpdate?.state === "installing" && layers.connectorUpdate.detail ? layers.connectorUpdate.detail : t.agentConnectorDownloading, statusLabel: t.statusCheckRunning }]} />}
      {layers.connection.state === "connecting" && <ProgressSteps identity={`agent-connect:${selected}`} locale={t === locales["en-US"] ? "en-US" : "zh-CN"}
        orientation="horizontal" label={t.agentConnectionProgress} className="agent-connection-operation"
        items={[{ id: "connection", status: "running", title: t.agentStepConnection, detail: layers.connectorUpdate?.state === "verifying" ? (layers.connectorUpdate.detail ?? t.agentConnectorVerifying) : t.agentConnecting, statusLabel: t.statusCheckRunning }]} />}
      {}
      {connectionDiagnostic && (layers.connection.state === "failed" || layers.availability.repair) && <ErrorCopyButton projection={connectionDiagnostic} copyLabel={t.copyConnectionDiagnostic} compact={false} />}
      {!connectionAction.candidate && (connectionAction.candidateNotice || connectionMaintenance.notice) && <small className="agent-connection-summary__detail" role="status">{connectionAction.candidateNotice ?? connectionMaintenance.notice}</small>}
      {guidance && <small className="agent-connection-summary__detail" role="status">{guidance}</small>}
      {layers.nextAction === "node" || layers.availability.state === "unknown"
        ? <SourceExplanation text={layers.nextAction === "node" ? layers.node.detail : layers.availability.detail}
            locale={t === locales["en-US"] ? "en-US" : "zh-CN"} /> : null}
      {}
      {layers.install.state === "ready" && layers.connection.detail && <ErrorProjection error={layers.connection.detail} summary={t.agentRuntimeUnavailable} fallback={t.unknownError} title={t.errorTitle} width="100%" />}
    </div>}

    {variant === "settings" && (selectedDiscovery?.state === "failed" || selectedDiscovery?.state === "loading") && <AgentModelStatus
      discovery={{ ...selectedDiscovery, diagnostic: modelDiscoveryDiagnostics?.[selected] ?? null }}
      loadingLabel={t.agentCatalogLoading} failureLabel={t.agentCatalogFailed} retryLabel={t.agentReinitialize}
      onRetry={onRetryModels ? () => onRetryModels(selected) : undefined} />}
    <ErrorProjection error={observationError} fallback={t.unknownError} title={t.errorTitle} />
    <ErrorProjection error={error === observationError ? null : error} fallback={t.unknownError} title={t.errorTitle} />

    {awaitingConfiguration && <p className="agent-connection-reading" role="status">{t.agentCatalogReading}</p>}
    {!showEditor && !awaitingConfiguration && connectorRows && <div className="agent-connection-table">{connectorRows}</div>}
    {showEditor && !awaitingConfiguration && <div className="agent-console__agent-settings" data-locked={settingsLocked ? "true" : undefined}>
    <section className="agent-connection-section" aria-label={t.agentConnections}>
    {showConnectionTable && <div className="agent-connection-table">
      <div className="agent-connection-table__row"><div className="agent-connection-table__label">{t.agentRuntime}</div><div className="agent-connection-table__value">
        {}
        <div className="agent-runtime-inline" aria-label={t.agentRuntime}>
          {(definition?.runtimeOptions ?? []).map((option) => {
            const availability = runtimeAvailability.find((candidate) => candidate.id === option.id) ?? null;
            const active = option.id === selectedRuntimeId;
            const RuntimeIcon = runtimeIcon(option);
            return <span key={option.id}><button type="button" className={active ? "active" : ""} data-available={availability?.available ?? false} disabled={operationBusy || layers?.configurationLocked} title={availability?.detail ?? undefined} aria-pressed={active} onClick={() => requestSelection("runtime", option.id, option.label)}><RuntimeIcon size={16} aria-hidden="true" /><strong>{option.label}</strong>{active && <CheckIcon size={13} aria-hidden="true" />}</button>{!configuration?.customAgents.some(custom => custom.id === selected) && <button type="button" disabled={operationBusy} onClick={() => { void runApplicationAgentOperation(selected, "refreshing", async () => { await checkAgentRuntime(selected, option.id); await refreshAgentCatalog(); }).catch(() => undefined); }}>{t === locales["zh-CN"] ? "检测" : "Check"}</button>}</span>;
          })}
        </div>
        <span className="agent-requirement-status" title={selectedRuntimeAvailability?.detail ?? undefined}>{runtimeObservation(selectedRuntimeAvailability) ?? t.projectionNotChecked}</span>
        {selectedRuntimeAvailability?.diagnostic && <ErrorProjection error={selectedRuntimeAvailability.diagnostic} compact />}
      </div></div>
      {connectorRows}
      {authenticationOptions.length > 0 && <div className="agent-connection-table__group" inert={settingsLocked || undefined}>
        <div className="agent-connection-table__group-label">{t.agentAuthentication}</div>
        <div className="agent-connection-table__group-content" aria-label={t.agentAuthentication} role="radiogroup">
          {}
          {authenticationOptions.map((option) => {
            const status = selectedAuthenticationStatuses.find((candidate) => candidate.authenticationId === option.id) ?? null;
            const isSelected = option.id === selectedAuthenticationId;
            return <div className="agent-auth-option" data-selected={isSelected} key={option.id}>
              <label className="agent-auth-option__choice">
                <input type="checkbox" checked={isSelected} disabled={operationBusy || settingsLocked || layers?.configurationLocked} onChange={() => requestSelection("authentication", option.id, authenticationOptionLabel(option, t))} />
                <strong title={option.label}>{authenticationOptionLabel(option, t)}</strong>
              </label>
              <div className="agent-auth-option__control">
                {option.credentialKind === "apiKey" && isSelected ? <>
                    {apiKeyEditorOpen ? <div className="agent-auth-option__editor">
                      <input type="password" ref={focusApiKey} autoComplete="off" value={apiKey} onChange={(event) => setApiKey(event.target.value)} placeholder={selectedAuthenticationStatus?.state === "ready" ? t.agentReplaceApiKey : t.agentApiKey} aria-label={t.agentApiKey} />
                      <EditDecisionGroup className="edit-decision-group--inline" confirmLabel={t.save} cancelLabel={t.cancel} onConfirm={() => { void onSaveApiKey(selected, apiKey).then((stored) => { if (stored) { setApiKey(""); setEditingApiKey(false); setApiKeyEditorDismissed(false); } }); }} onCancel={() => { setApiKey(""); setEditingApiKey(false); setApiKeyEditorDismissed(true); }} confirmDisabled={!apiKey.trim()} busy={operationBusy} />
                    </div> : <div className="agent-auth-option__prepared">
                      <span className={selectedAuthenticationStatus?.state === "ready" ? "agent-requirement-status agent-requirement-status--ready" : "agent-requirement-status"}>{selectedAuthenticationStatus?.state === "ready" && <CheckIcon size={14} aria-hidden="true" />}{selectedAuthenticationStatus?.state === "ready" ? "••••••••" : !selectedAuthenticationStatus || selectedAuthenticationStatus.state === "unchecked" ? t.projectionNotChecked : selectedAuthenticationStatus?.state === "error" ? t.agentAuthenticationCheckFailed : t.agentApiKeyNotConfigured}</span>
                      <IconButton purpose="assist" label={selectedAuthenticationStatus?.state === "ready" ? t.agentReplaceApiKey : t.agentApiKey} onClick={() => { apiKeyFocusRequested.current = true; setEditingApiKey(true); setApiKeyEditorDismissed(false); }} disabled={operationBusy}><EditIcon size={14} aria-hidden="true" /></IconButton>
                      {selectedAuthenticationStatus?.state === "ready" && <ActionButton purpose="assist" onClick={() => setConfirmingApiKeyRemoval(true)} disabled={operationBusy}>{t.agentRemoveApiKey}</ActionButton>}
                    </div>}
                  </> : refreshingAuthentication === `${selected}:${option.id}` ? <span className="agent-requirement-status agent-requirement-status--loading"><RefreshIcon size={14} aria-hidden="true" />{t.agentAuthenticationLoading}</span> : <div className="agent-auth-option__prepared">
                    <span className={status?.state === "ready" ? "agent-requirement-status agent-requirement-status--ready" : status?.state === "error" ? "agent-requirement-status agent-requirement-status--error" : "agent-requirement-status"} title={status?.detail ?? status?.account ?? undefined}>{status?.state === "ready" && <CheckIcon size={14} aria-hidden="true" />}{status?.detail && status.state === "ready" ? status.detail : authenticationStatusText(option, status)}{status?.state === "error" && <ErrorCopyButton error={status.detail ?? t.agentAuthenticationCheckFailed} />}</span>
                {isSelected && option.credentialKind === "account" && <IconButton purpose="assist" label={t.agentRefreshAuthentication} onClick={() => { void refreshAccountAuthentication(selected, option.id); }} disabled={operationBusy || refreshingAuthentication === `${selected}:${option.id}`}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
                    {isSelected && (option.interaction === "providerConfiguration" || status?.state !== "ready") && <ActionButton purpose="assist" onClick={() => { if (option.interaction === "providerConfiguration") { if (configuration?.customAgents.some(agent => agent.id === selected)) setCustomDialogOpen(true); else onOpenAuthConfiguration(selected); return; } if (option.interaction === "login" && option.credentialKind === "account") void onRunLogin(selected); }} disabled={operationBusy}>{option.interaction === "providerConfiguration" ? t.agentOpenConfiguration : t.agentConnectionActionLogin}</ActionButton>}
                  </div>}
                {isSelected && definition?.mode === "conversational" && (option.interaction === "providerConfiguration" || option.interaction === "secretEditor") && <ActionButton purpose="assist" onClick={() => onConnect(selected)} disabled={Boolean(operationBusy || settingsLocked || layers?.configurationLocked)}>{t.agentRecheckAfterConfiguration}</ActionButton>}
              </div>
            </div>;
          })}
          {confirmingApiKeyRemoval && <div className="agent-api-key-removal">
            <span>{t.agentRemoveApiKeyConfirmation}</span>
            <ActionGroup
              secondary={<ActionButton purpose="assist" onClick={() => setConfirmingApiKeyRemoval(false)} disabled={operationBusy}>{t.cancel}</ActionButton>}
              primary={<ActionButton purpose="destructive" onClick={() => { void onRemoveApiKey(selected).then((removed) => { if (removed) {  setConfirmingApiKeyRemoval(false); setEditingApiKey(false); } }); }} disabled={operationBusy}>{t.agentRemoveApiKey}</ActionButton>} />
          </div>}
        </div>
      </div>}
    </div>}

    {definition?.mode === "configurationOnly" && <div className="agent-capability-note"><strong>{t.agentConfigurationOnly}</strong><span>{t.agentChatAdapterPending(agentName)}</span></div>}

    </section>
    {}
    <div className="agent-connection-actions" aria-live="polite">
      {!layers || layers.install.state === "missing" || layers.install.state === "repairRequired" ? null
        : selectedConnectionState === "connecting" || selectedOperationBusy ? <span className="agent-connection-actions__status agent-connection-actions__status--loading"><RefreshIcon size={15} aria-hidden="true" />{t.agentConnecting}</span>
        : agentConnectionUsable(layers) ? <span className="agent-connection-actions__status agent-connection-actions__status--ready"><CheckIcon size={15} aria-hidden="true" />{t.agentReady}</span>
        : layers.nextAction !== "authenticate" && selectedConnectionState === "failed" ? <span className="agent-connection-actions__status agent-connection-actions__status--error" title={selectedConnectionDetail ?? undefined}><WarningIcon size={15} aria-hidden="true" />{selectedConnectionDetail ?? t.agentTestFailed}<ErrorCopyButton error={selectedConnectionDetail ?? t.agentTestFailed} /></span>
        : null}
    </div>
    </div>}
    </div>
    </section>

    {layers?.configurationLocked && <p role="status" className="agent-connection-summary__detail">{t.agentSelectionRunning}</p>}
    {pendingSelection && <Dialog><div className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="agent-selection-title"><h2 id="agent-selection-title">{t.agentSelectionConfirmTitle}</h2><p>{pendingSelection.label}</p><p>{t.agentSelectionConfirmDescription}</p><ActionGroup className="confirmation-actions"
      secondary={<ActionButton purpose="assist" autoFocus onClick={() => setPendingSelection(null)}>{t.cancel}</ActionButton>}
      primary={<ActionButton purpose="destructive" disabled={operationBusy || Boolean(connectionLayers?.find(layer => layer.adapter === pendingSelection.adapter)?.configurationLocked)} onClick={() => { applySelection(pendingSelection); setPendingSelection(null); }}>{t.agentSelectionConfirm}</ActionButton>} /></div></Dialog>}
    {customDialogOpen && <CustomAgentsDialog configuration={configuration} t={t} onClose={() => setCustomDialogOpen(false)} />}
    {}
    <SettingsGroup title={t.preferredAgents} className="agent-preferred">
      {!guide ? <SettingsRow label={t.preferredAgents} description={t.preferredAgentsDescription}><PreferredAgentsSelect label={t.preferredAgents} summary={`${preferredAgents.length} / 3`} options={agents.filter(candidate => definitions.some(definition => definition.adapter === candidate.id && definition.mode === "conversational")).map(candidate => ({ ...candidate, checked: preferredAgents.includes(candidate.id), disabled: !agentConnectionUsable(findConnectionLayers(connectionLayers, candidate.id)) || operationBusy || (!preferredAgents.includes(candidate.id) && preferredAgents.length >= 3) }))} onChange={(id, checked) => onPreferredAgentsChange(checked ? [...preferredAgents, id] : preferredAgents.filter(adapter => adapter !== id))} /></SettingsRow> : <div className={guide ? "agent-preferred__options agent-preferred__options--guide" : "agent-preferred__options"}>
        {agents.filter((candidate) => definitions.some((definition) => definition.adapter === candidate.id && definition.mode === "conversational")).map((candidate) => {
          const checked = preferredAgents.includes(candidate.id);
          const usable = agentConnectionUsable(findConnectionLayers(connectionLayers, candidate.id));
          const candidateProbe = probes.find((item) => item.id === candidate.id);
          const ready = Boolean(usable && candidateProbe?.state === "ready" && candidateProbe.chatCapable && (modelsByAdapter[candidate.id]?.length ?? 0) > 0);
          return <label className={selected === candidate.id ? "active" : ""} key={candidate.id} onClick={() => { if (guide) setSelected(candidate.id); }}>
            <input
              type="checkbox"
              checked={checked}
              disabled={!usable || operationBusy || (!checked && preferredAgents.length >= 3)}
              onChange={() => {
                if (!usable) return;
                onPreferredAgentsChange(checked
                  ? preferredAgents.filter((adapter) => adapter !== candidate.id)
                  : [...preferredAgents, candidate.id]);
              }}
            />
            <AgentIcon agent={candidate.id} /><span>{candidate.label}</span>{guide && <small>{ready ? t.runtimeReady : t.agentNotChecked}</small>}
          </label>;
        })}
      </div>}
    </SettingsGroup>

  </div>;
}
