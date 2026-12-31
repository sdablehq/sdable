import { Menu } from "@base-ui/react/menu";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { runApplicationAgentOperation } from "../../state/application/agentOperations";
import { refreshAgentCatalog } from "./useApplicationAgents";
import { checkAgentRuntime, discoverAgentConnectionSources } from "../../lib/desktop";
import { ProgressSteps } from "../../components/ui/ProgressSteps";
import { AgentLaunchSettingsDialog } from "./AgentLaunchSettingsDialog";
import { removeAgentConnector } from "../../lib/desktop";
import { CustomAgentsDialog } from "./CustomAgentsDialog";
import { Dialog } from "../../components/ui/Dialog";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AddIcon, AppCliIcon, AppIcon, CheckIcon, CliIcon, CodeIcon, DeleteIcon, EditIcon, MoreHorizontalIcon, RefreshIcon, SettingsIcon, WarningIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { IconButton } from "../../components/ui/IconButton";
import { AgentIcon } from "../../components/agent/AgentIcon";
import { AgentModelStatus } from "../../components/agent/AgentModelStatus";
import { locales, type Translation } from "../../i18n/locales";
import type { AgentAuthenticationOptionStatus, AgentConfiguration, AgentConnectionLayers, AgentConnectionState, AgentIntegrationDefinition, AgentMetadataEntry, AgentModelDiscovery, CustomAgentDefinition } from "../../types/session";
import { refreshAgentAccountAuthentication, cancelAgentConnectorInstall } from "../../lib/desktop";
import { SUPPORTED_AGENT_IDS, SUPPORTED_AGENT_NAMES } from "../../components/agent/agentCatalog";
import { agentConnectionDiagnostic, agentConnectionLocksSettings, agentConnectionUsable, connectionGuidance, connectionStateLabel, findConnectionLayers, catalogFailureOwner, useAgentConnectionAction, useAgentConnectionMaintenance } from "../../components/agent/agentConnection";
import { sourceErrorId, type ApplicationCommandError, type ErrorPresentation } from "../../lib/errors";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";

type AdapterId = string;
type AgentConnectionsPanelProps = {
  initialAdapter?: string | undefined;
  projectId?: string | undefined;
  configuration: AgentConfiguration | null;
  error: string | ApplicationCommandError | null;
  repair?: { adapter: string } | null;
  onReturnToIntent?: () => void;
  observationHistorical?: boolean;
  observationError?: ApplicationCommandError | null;
  onConnect: (adapter: AdapterId) => void;
  onRunLogin: (adapter: AdapterId) => Promise<AgentAuthenticationOptionStatus | null>;
  onOpenAuthConfiguration: (adapter: AdapterId) => void;
  onSaveApiKey: (adapter: AdapterId, apiKey: string) => Promise<boolean>;
  onRemoveApiKey: (adapter: AdapterId) => Promise<boolean>;
  onAuthenticationChange: (adapter: AdapterId, authenticationId: string) => void | Promise<void>;
  onUseSystem: (adapter: AdapterId) => void | Promise<void>;
  onUseCodexApp: () => void | Promise<void>;
  metadataEntries: Record<string, AgentMetadataEntry>;
  conversationAvailable?: Record<string, boolean>;
  connectionStatesByAdapter: Record<string, AgentConnectionState>;
  connectionDetailsByAdapter: Record<string, string | null>;
  connectionLayers?: AgentConnectionLayers[];
  definitions: AgentIntegrationDefinition[];
  customAgents?: CustomAgentDefinition[];
  modelDiscovery?: Record<string, AgentModelDiscovery> | undefined;
  modelDiscoveryDiagnostics?: Record<string, NonNullable<AgentModelDiscovery["diagnostic"]>> | undefined;
  onRetryModels?: (adapter: string) => void;
  onOpenRuntimeSettings?: () => void;
  t: Translation;
};


function authenticationOptionLabel(option: AgentIntegrationDefinition["authenticationOptions"][number], t: Translation) {
  if (option.credentialKind === "account") return t.agentAccount;
  if (option.credentialKind === "providerCredentials") return t.agentProviderAuth;
  return option.label;
}

function runtimeIcon(option: AgentIntegrationDefinition["runtimeOptions"][number]) {
  if (option.runtimeContract === "cursor-sdk") return CodeIcon;
  if (option.label.includes("/")) return AppCliIcon;
  if (option.id.endsWith("-app")) return AppIcon;
  return CliIcon;
}

export function AgentConnectionsPanel({
  initialAdapter,
  projectId,
  configuration,
  error,
  observationError = null,
  observationHistorical = false,
  repair, onReturnToIntent,
  onConnect,
  onRunLogin,
  onOpenAuthConfiguration,
  onSaveApiKey,
  onRemoveApiKey,
  onAuthenticationChange,
  onUseSystem,
  onUseCodexApp,
  metadataEntries,
  conversationAvailable,
  connectionStatesByAdapter,
  connectionDetailsByAdapter,
  connectionLayers,
  definitions,
  modelDiscovery,
  modelDiscoveryDiagnostics,
  onRetryModels,
  onOpenRuntimeSettings,
  t,
}: AgentConnectionsPanelProps) {
  const [selected, setSelected] = useState<AdapterId>(initialAdapter ?? "codex");
  const connectionSection = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!repair) return;
    setSelected(repair.adapter);
    connectionSection.current?.focus({ preventScroll: true });
    connectionSection.current?.scrollIntoView({ block: "start" });
  }, [repair]);
  const selectedOperation = useApplicationStore(data => data.agentFeedback.operations[selected]);
  const [apiKey, setApiKey] = useState("");
  useUnsavedDraft(projectId, "agent-connections-api-key", Boolean(apiKey));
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
  const [launchEditor, setLaunchEditor] = useState<string | null>(null);
  const [removal, setRemoval] = useState<{adapter: string; version: string} | null>(null);
  const popup = usePopupContainer();
  const [manualCheck, setManualCheck] = useState<string | null>(null);
  useEffect(() => { setManualCheck(null); }, [selected]);
  const [removing, setRemoving] = useState(false);
  const [confirmKey, setConfirmKey] = useState(false);
  const launch = configuration?.launchSettings?.[selected];
  const [pendingSelection, setPendingSelection] = useState<{ adapter: string; kind: "runtime" | "authentication" | "login"; id: string; label: string } | null>(null);
  const layers = connectionLayers?.find((layer) => layer.adapter === selected) ?? null;
  const definition = definitions.find((item) => item.adapter === selected);
  const selectedAuthenticationId = configuration?.authenticationSelections[selected]
    ?? definition?.authenticationOptions.find(option => option.id === layers?.authenticationSelection)?.id
    ?? definition?.authenticationOptions[0]?.id ?? "";
  const connectionAction = useAgentConnectionAction({ adapter: selected, layers, t, onConnect, onRunLogin, onAuthenticate: () => {
    const option = definition?.authenticationOptions.find(item => item.id === selectedAuthenticationId);
    if (option?.interaction === "login" && option.credentialKind === "account") { requestLogin(); return; }
    if (option?.interaction === "secretEditor") { setEditingApiKey(true); setApiKeyEditorDismissed(false); return; }
    if (!configuration?.customAgents.some(agent => agent.id === selected) && option?.interaction === "providerConfiguration") { onOpenAuthConfiguration(selected); return; }
    setCustomDialogOpen(true);
  } });
  const [installProgress, setInstallProgress] = useState<{ adapter: string; identity: string } | null>(null);
  const update = layers?.connectorUpdate;
  const dismissInstallProgress = !connectionAction.installing && Boolean(layers?.connectionWarning || update?.state === "failed" || update?.diagnostic || layers?.install.diagnostic);
  useEffect(() => {
    setInstallProgress(current => current?.adapter === selected && !dismissInstallProgress ? current : null);
  }, [selected, dismissInstallProgress]);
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
  const agentName = agent?.label ?? selected;
  const selectedDiscovery = modelDiscovery?.[selected];
  const connectionOwnsCatalog = catalogFailureOwner(layers, selectedDiscovery, modelDiscoveryDiagnostics?.[selected]) === "connection";
  const selectedConnectionState = connectionStatesByAdapter[selected] ?? "disconnected";
  const availableOnDemand = !observationHistorical && conversationAvailable?.[selected] === true
    && layers?.connection.state === "disconnected" && layers.nextAction === "connect";
  const selectedConnectionDetail = connectionDetailsByAdapter[selected] ?? null;
  const operationBusy = selectedOperation !== undefined || refreshingAuthentication?.startsWith(`${selected}:`) === true || layers?.connection.state === "connecting";
  const selectedRuntimeId = layers?.availability.repair === "selection"
    ? undefined : configuration?.runtimeSelections[selected]
      ?? definition?.runtimeOptions.find(option => option.id === layers?.runtimeSelection)?.id
      ?? definition?.runtimeOptions[0]?.id;
  const authenticationOptions = definition?.authenticationOptions ?? [];
  const selectedAuthenticationStatuses = layers?.authentication.options
    ?? authenticationOptions.map((option): AgentAuthenticationOptionStatus => ({
      authenticationId: option.id, account: null, detail: null,
      state: option.id === selectedAuthenticationId && option.credentialKind === "account" &&
        !observationHistorical && agentConnectionUsable(layers) && layers?.authentication.state === "ready"
        ? "ready" : "unchecked",
    }));
  const settingsLocked = layers ? agentConnectionLocksSettings(layers) : false;
  const guidance = layers ? connectionGuidance(layers, agentName, t) : null;
  const [configurationErrors, setConfigurationErrors] = useState<Record<string, unknown>>({});
  const runtimeError = configurationErrors[`${selected}:runtime`];
  const authenticationError = configurationErrors[`${selected}:authentication`];
  const credentialKey = `${selected}:credentials:${selectedAuthenticationId}`;
  const credentialError = configurationErrors[credentialKey];
  async function withdraw() {
    if (!removal || removing) return;
    const key = removal.adapter + ":runtime";
    setRemoving(true);
    try {
      await removeAgentConnector(removal.adapter, removal.version);
      setConfigurationErrors(current => ({ ...current, [key]: null }));
      await refreshAgentCatalog();
    } catch (error) {
      setConfigurationErrors(current => ({ ...current, [key]: error }));
    } finally {
      setRemoving(false);
      setRemoval(null);
    }
  }
  async function updateApiKey(action: "save" | "remove") {
    if (action === "save" && selectedConnectionState === "connected" && !confirmKey) {
      setConfirmKey(true);
      return;
    }
    setConfirmKey(false);
    try {
      const updated = await (action === "save" ? onSaveApiKey(selected, apiKey) : onRemoveApiKey(selected));
      if (!updated) return;
      setApiKey("");
      setEditingApiKey(false);
      setApiKeyEditorDismissed(false);
      setConfirmingApiKeyRemoval(false);
      setConfigurationErrors(current => ({ ...current, [credentialKey]: null }));
    } catch (error) {
      setApiKey("");
      setEditingApiKey(false);
      setApiKeyEditorDismissed(false);
      setConfirmingApiKeyRemoval(false);
      setConfigurationErrors(current => ({ ...current, [credentialKey]: error }));
    }
  }
  async function applySelection(selection: NonNullable<typeof pendingSelection>) {
    const key = `${selection.adapter}:${selection.kind}`;
    try {
      if (selection.kind === "login") await onRunLogin(selection.adapter);
      else if (selection.kind === "authentication") await onAuthenticationChange(selection.adapter, selection.id);
      else if (selection.id === "codex-app") await onUseCodexApp();
      else await onUseSystem(selection.adapter);
      setConfigurationErrors(current => ({ ...current, [key]: null }));
    } catch (error) {
      setConfigurationErrors(current => ({ ...current, [key]: error }));
    }
  }
  function requestLogin() {
    if (layers?.configurationLocked) return;
    if (selectedConnectionState === "connected") {
      setPendingSelection({ adapter: selected, kind: "login", id: selectedAuthenticationId, label: t.agentConnectionActionLogin });
    } else void onRunLogin(selected);
  }

  function requestSelection(kind: "runtime" | "authentication", id: string, label: string) {
    if (layers?.configurationLocked || (kind === "runtime" ? id === selectedRuntimeId : id === selectedAuthenticationId)) return;
    const selection = { adapter: selected, kind, id, label };
    if (layers?.connection.state === "connected") setPendingSelection(selection);
    else void applySelection(selection);
  }

  const managedConnector = definition?.connectionProtocol?.delivery === "managed";
  const showComponent = managedConnector || layers?.nextAction === "node";
  const warning = layers?.connectionWarning;
  const warningId = sourceErrorId(warning?.diagnostic.data);
  const repeatsWarning = (diagnostic: AgentConnectionLayers["connection"]["diagnostic"]) =>
    warningId !== null && sourceErrorId(diagnostic?.data) === warningId;
  const authenticationDiagnostic = layers?.authentication.diagnostic;
  const warningRow = (warning?.stage === "component" && !showComponent)
    || (warning?.stage === "authentication" && !authenticationOptions.some(option => option.id === selectedAuthenticationId))
    ? "protocol" : warning?.stage;
  const warningDetails = warning && <ErrorProjection error={warning.diagnostic} title={t.agentConnectionWarning(agentName)}
    summary={warningRow === "runtime" && layers?.availability.repair === "selection" ? t.agentRuntimeRepairSelection : warning.detail}
    width="100%" compact />;
  const connectionDiagnostic: ErrorPresentation | null = layers && !warning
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
    setConfirmKey(false);
    setApiKey("");
    setEditingApiKey(false);
    setApiKeyEditorDismissed(false);
    setConfirmingApiKeyRemoval(false);
  }, [selected, selectedAuthenticationId]);

  useEffect(() => {
    void discoverAgentConnectionSources().catch(() => undefined);
  }, []);


  const selectedAuthenticationStatus = selectedAuthenticationStatuses.find((candidate) => candidate.authenticationId === selectedAuthenticationId) ?? null;
  const selectedAuthenticationOption = authenticationOptions.find((candidate) => candidate.id === selectedAuthenticationId) ?? null;
  const apiKeySelected = selectedAuthenticationOption?.credentialKind === "apiKey";
  const apiKeyEditorOpen = apiKeySelected
    && (editingApiKey || (selectedAuthenticationStatus?.state !== "ready" && !apiKeyEditorDismissed));
  const apiKeyPending = apiKeySelected && (apiKeyEditorOpen || selectedAuthenticationStatus?.state !== "ready");

  const runtimeAvailability = layers?.availability.options ?? [];
  const runtimeOptions = definition?.runtimeOptions ?? [];
  const adapterChecking = layers?.availability.state === "checking";
  const checkingRuntimeOptions = layers?.availability.checkingOptions?.length
    ? layers.availability.checkingOptions
    : adapterChecking ? runtimeOptions.map((option) => option.id) : [];
  const runtimeSourceAvailability = (option: AgentIntegrationDefinition["runtimeOptions"][number]) =>
    runtimeAvailability.find((candidate) => candidate.id === option.id) ?? null;
  const updateId = sourceErrorId(update?.diagnostic?.data);
  const installDiagnostic = layers?.install.diagnostic;
  const connectionLabel = availableOnDemand ? t.agentConnectionOnDemand : layers ? connectionStateLabel(layers, t)
    : selectedConnectionState === "connected" ? t.agentConnectionStateConnected : t.agentConnectionStateNotReady;
  const needsConnector = layers?.install.state === "missing" || layers?.install.state === "repairRequired";
  const checkNotice = update?.diagnostic || (!needsConnector && manualCheck !== selected && update?.state !== "failed")
    ? null : connectionAction.candidateNotice ?? connectionMaintenance.notice;
  const statusNotice = layers
    ? adapterChecking || layers.nextAction === "checking"
      ? t.agentStepChecking
      : checkNotice ?? (warningRow === "runtime" ? null : guidance)
    : null;
  type RuntimeSourceState = "available" | "checking" | "missing" | "failed" | "pending";
  const runtimeSourceState = (option: AgentIntegrationDefinition["runtimeOptions"][number]): RuntimeSourceState => {
    const availability = runtimeSourceAvailability(option);
    if (availability?.available && availability.checked !== false) return "available";
    if (checkingRuntimeOptions.includes(option.id)) return "checking";
    if (availability?.diagnostic) return "failed";
    if (availability?.available && availability.checked === false) return "pending";
    if (availability?.checked === true) return "missing";
    if (availability && availability.available === false && layers?.availability.state === "available") return "missing";
    if (availability && availability.checked === undefined && layers?.availability.state === "missing") return "missing";
    if (availability && availability.checked === undefined && layers?.availability.state === "unavailable") return "failed";
    return "pending";
  };
  const runtimeSourcePresentation = (option: AgentIntegrationDefinition["runtimeOptions"][number]) => {
    const state = runtimeSourceState(option);
    const label = state === "available" ? t.agentRuntimePresent
      : state === "checking" ? t.agentRuntimeSourceChecking(option.label)
        : state === "failed" ? t.agentRuntimeSourceFailed
          : state === "missing" ? t.agentRuntimeSourceNotDetected(option.label)
            : t.agentRuntimeSourcePending;
    return { state, label };
  };
  const hasAvailableRuntime = runtimeOptions.some((option) => runtimeSourceState(option) === "available");
  const customConfigured = Boolean(configuration?.customAgents.some((agent) => agent.id === selected));
  const explicitlyConfigured = Boolean(launch?.program || configuration?.runtimeSelections[selected] || configuration?.authenticationSelections[selected] || metadataEntries[selected] || customConfigured || (layers && layers.connection.state !== "disconnected"));
  const showConfigurationTable = hasAvailableRuntime || explicitlyConfigured || Boolean(warning);
  const authenticationActionsEnabled = Boolean(layers && !["checking", "node", "download", "runtime", "install", "repair"].includes(layers.nextAction));
  const detectRuntimeSource = (optionId: string) => {
    void runApplicationAgentOperation(selected, "refreshing", async () => {
      await checkAgentRuntime(selected, optionId);
      await refreshAgentCatalog();
    }).catch(() => undefined);
  };
  const authenticationStatusText = (option: AgentIntegrationDefinition["authenticationOptions"][number], status: AgentAuthenticationOptionStatus | null) => {
    if (!status || status.state === "unchecked") {
      return option.credentialKind === "providerCredentials" ? t.agentManagedInAgent(agentName) : t.projectionNotChecked;
    }
    if (status.state === "error") return t.agentAuthenticationCheckFailed;
    if (option.credentialKind === "providerCredentials") {
      return status.state === "ready" ? t.agentCredentialsConfigured(status.account) : t.agentCredentialsNotConfigured;
    }
    if (status.state === "ready") return option.credentialKind === "apiKey" ? t.agentApiKeyConfigured : t.agentSignedIn;
    return option.credentialKind === "account" ? t.agentNotSignedIn : t.agentApiKeyNotConfigured;
  };

  const showConnectorRows = showConfigurationTable && !launch?.disabled && showComponent;
  const installId = sourceErrorId(installDiagnostic?.data);
  const copyInConnectionRow = showConfigurationTable && !launch?.disabled &&
    (layers?.connection.state === "failed" || layers?.availability.repair);
  const selectedSource = runtimeOptions.find(option => option.id === selectedRuntimeId);
  const sourceState = selectedSource && runtimeSourceState(selectedSource);
  const showDiagnostics = repair || warningRow === "runtime" || runtimeError || layers?.availability.repair ||
    sourceState === "failed" || sourceState === "missing" || layers?.connection.state === "failed" ||
    layers?.nextAction === "node" || layers?.nextAction === "download" || layers?.nextAction === "runtime";
  const launchSource = !observationHistorical && layers?.launchSource;
  const findConnector = needsConnector && !connectionAction.candidate;
  const installedVersion = layers?.install.version;
  const canCheck = connectionAction.canProbeCandidate && !operationBusy;
  const canRemove = Boolean(installedVersion) && !operationBusy && !layers?.configurationLocked && !connectionAction.installing;
  function checkForUpdates() {
    setManualCheck(selected);
    void connectionAction.probeCandidate();
  }
  const configureNode = layers && layers.node.state !== "ready" && onOpenRuntimeSettings &&
    <ActionButton type="button" purpose="assist" onClick={onOpenRuntimeSettings}>{t.agentConfigureNode}</ActionButton>;
  const connectorRows = showConnectorRows && <>
    <div className="agent-connection-table__row agent-connection-table__row--component">
      <div className="agent-connection-table__label">{managedConnector ? t.agentStepInstall : t.agentStepNode}</div>
      <div className="agent-connection-table__value">
        {managedConnector && <span>{layers?.install.version ? `v${layers.install.version}` : t.agentConnectorNotInstalled}</span>}
        {!managedConnector && <span>{t.agentConnectionStateNode}</span>}
        {layers?.connectorUpdate?.diagnostic && !repeatsWarning(layers.connectorUpdate.diagnostic) && <ErrorProjection error={layers.connectorUpdate.diagnostic} fallback={t.unknownError} title={t.agentConnectionActionRefreshUpdateConnector} compact width="100%" />}
        {warningRow === "component" && warningDetails}
        {installDiagnostic && !repeatsWarning(installDiagnostic) && (!updateId || updateId !== sourceErrorId(installDiagnostic.data)) && <ErrorProjection error={installDiagnostic} fallback={t.unknownError} title={t.agentStepInstall} width="100%" />}
      </div>
      <div className="agent-connection-table__actions">
        {managedConnector && findConnector && <ActionButton type="button" purpose="assist" disabled={!canCheck} onClick={checkForUpdates}>{t.agentConnectorProbeCandidate}</ActionButton>}
        {managedConnector && (!findConnector || installedVersion) && <Menu.Root key={selected} modal={false}>
          <Menu.Trigger className="agent-connector-more" aria-label={t.agentConnectorActions} title={t.agentConnectorActions}
            disabled={!canRemove && (findConnector || !canCheck)}>
            <MoreHorizontalIcon size={18} aria-hidden="true" />
          </Menu.Trigger>
          <Menu.Portal {...popup}>
            <Menu.Positioner className="settings-menu-positioner" align="end" sideOffset={4}>
              <Menu.Popup className="agent-connector-menu">
                {!findConnector && <Menu.Item disabled={!canCheck} onClick={checkForUpdates}>
                  <RefreshIcon size={15} aria-hidden="true" />{t.agentConnectionActionRefreshUpdateConnector}
                </Menu.Item>}
                {installedVersion && <Menu.Item className="destructive" disabled={!canRemove}
                  onClick={() => setRemoval({ adapter: selected, version: installedVersion })}>
                  <DeleteIcon size={15} aria-hidden="true" />{t.agentRemoveConnector}
                </Menu.Item>}
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.Root>}
        {configureNode}
      </div>
    </div>
    {managedConnector && connectionAction.candidate && <div className="agent-connection-table__row" role="group" aria-label={t.agentStepInstall}>
      <div className="agent-connection-table__label">{t.agentConnectorAvailableVersion}</div>
      <div className="agent-connection-table__value">
        <details className="agent-connector-verification" key={connectionAction.candidate.confirmationToken}>
          <summary title={t.agentConnectorVersionDetails} aria-label={t.agentConnectorVersionDetails + " v" + connectionAction.candidate.version}>v{connectionAction.candidate.version}</summary>
          <div>
            <span>{t.agentConnectorCandidateFound(connectionAction.candidate.package, connectionAction.candidate.version)}</span>
            <span>{t.agentConnectorCandidateSource(connectionAction.candidate.source)}</span>
            <span>{connectionAction.candidate.upstreamVersion ? t.agentConnectorUpstreamVersion(connectionAction.candidate.upstreamVersion) : t.agentConnectorUpstreamUnknown}</span>
            <span>{connectionAction.candidate.selectedClient ? t.agentConnectorSelectedClientVersion(connectionAction.candidate.selectedClient.version) : t.agentConnectorSelectedClientUnknown}</span>
            <span>{t.agentConnectorVerificationRecords}</span>
          </div>
          {connectionAction.candidate.verifiedAgainst?.length
            ? <ul>{connectionAction.candidate.verifiedAgainst.map((record, index) => <li key={`${record.hostVersion}:${record.clientVersion}:${index}`}>{t.agentConnectorVerificationDetail(record.hostVersion, record.clientVersion, record.capabilities.join(", ") || t.agentConnectorNoCapabilities, record.evidence)}</li>)}</ul>
            : <span>{t.agentConnectorVerificationUnknown}</span>}
        </details>
        {connectionAction.candidate.releaseNotes && <p className="agent-connector-notes">{connectionAction.candidate.releaseNotes}</p>}
      </div>
      <div className="agent-connection-table__actions">
        <ActionButton type="button" purpose="entry" disabled={operationBusy || !connectionAction.canInstallCandidate || connectionMaintenance.busy} onClick={() => void installConnector()}>{connectionAction.busy ? connectionAction.busyLabel : t.agentConnectorInstallCandidate(connectionAction.candidate.version)}</ActionButton>
      </div>
    </div>}
  </>;

  return <div className="agent-console">
    <section ref={connectionSection} tabIndex={-1} className="agent-console__group agent-connections">
    <div className="agent-console__agent-scope">
    <div className="agent-connections-heading">
      <h2 className="agent-connections-title">{t.agentConnections}</h2>
      {repair && <ActionButton purpose="assist" onClick={onReturnToIntent}>{t.agentReturnToIntent}</ActionButton>}
    </div>

    <nav className="agent-console__tabs" aria-label={t.agentsTitle}>
      {agents.map((agent) => {
        const pendingSupport = definitions.find((definition) => definition.adapter === agent.id)?.mode === "configurationOnly";
        const agentLayers = findConnectionLayers(connectionLayers, agent.id);
        const usable = agentConnectionUsable(agentLayers);
        return <button type="button" className={selected === agent.id ? "active" : ""} onClick={() => setSelected(agent.id)} title={pendingSupport ? t.agentPendingSupport : agentLayers ? connectionStateLabel(agentLayers, t) : t.agentNotConnected} disabled={pendingSupport} key={agent.id}>
        <span className="agent-tab-mark"><AgentIcon agent={agent.id} className="agent-brand-icon--tab" />{usable && !agentLayers?.connectionWarning && <CheckIcon size={10} aria-label={t.agentReady} className="agent-tab-usable" />}</span>{agent.label}
        {agentLayers?.connectionWarning && <span role="img" aria-label={t.agentConnectionWarning(agent.label)} className="agent-tab-warning"><WarningIcon size={16} aria-hidden="true" /></span>}
        {pendingSupport && <small className="agent-support-tag">{t.agentPendingSupport}</small>}
      </button>;
      })}
      <IconButton className="agent-tab-add" label={t.customAgents} purpose="entry" onClick={event => {
        event.currentTarget.focus({ preventScroll: true });
        setCustomDialogOpen(true);
      }}><AddIcon size={15} aria-hidden="true" /></IconButton>
    </nav>

    {!connectionOwnsCatalog && (selectedDiscovery?.state === "failed" || selectedDiscovery?.state === "loading") && <AgentModelStatus
      discovery={{ ...selectedDiscovery, diagnostic: modelDiscoveryDiagnostics?.[selected] ?? selectedDiscovery.diagnostic ?? null }}
      loadingLabel={t.agentCatalogLoading} failureLabel={t.agentCatalogFailed} retryLabel={t.agentReinitialize}
      onRetry={onRetryModels && !apiKeyPending ? () => onRetryModels(selected) : undefined} />}
    <ErrorProjection error={observationError} fallback={t.unknownError} title={t.errorTitle} />
    <ErrorProjection error={error === observationError ? null : error} fallback={t.unknownError} title={t.errorTitle} />

    {awaitingConfiguration && <p className="agent-connection-reading" role="status">{t.agentCatalogReading}</p>}
    {!awaitingConfiguration && definition && <div className="agent-console__agent-settings" data-locked={settingsLocked ? "true" : undefined}>
    <section className="agent-connection-section" aria-label={t.agentConnections}>
    <div className="agent-connection-summary">
    <div className="agent-connection-table-scroll">
    <div className="agent-connection-table">
      <div className="agent-connection-table__row">
        <div className="agent-connection-table__label">{t.agentRuntime}</div>
        <div className="agent-connection-table__value">
          <ErrorProjection error={runtimeError} fallback={t.unknownError} title={t.errorTitle} compact width="100%" />
          {warningRow === "runtime" && warningDetails}
          {runtimeOptions.length > 0 && <div className="agent-runtime-cards" aria-label={t.agentRuntime}>
            {runtimeOptions.map((option) => {
              const active = option.id === selectedRuntimeId;
              const presentation = runtimeSourcePresentation(option);
              const RuntimeIcon = runtimeIcon(option);
              return <div className="agent-runtime-card" data-active={active} data-state={presentation.state} key={option.id}>
                <button type="button" className="agent-runtime-card__select" title={runtimeSourceAvailability(option)?.version ?? undefined} aria-pressed={active} disabled={operationBusy || layers?.configurationLocked} onClick={() => requestSelection("runtime", option.id, option.label)}>
                  <RuntimeIcon size={16} aria-hidden="true" /><strong>{option.label}</strong>{active && <CheckIcon size={13} aria-hidden="true" />}
                </button>
                <small className="agent-runtime-card__status">{presentation.label}</small>
                {!customConfigured && <IconButton className="agent-runtime-card__refresh" label={t.agentRuntimeSourceRefresh(option.label)} purpose="assist" disabled={operationBusy} onClick={() => detectRuntimeSource(option.id)}><RefreshIcon size={13} aria-hidden="true" /></IconButton>}
              </div>;
            })}
            {customConfigured && <IconButton label={t.agentOpenConfiguration} purpose="assist" disabled={operationBusy} onClick={() => setCustomDialogOpen(true)}><EditIcon size={15} aria-hidden="true" /></IconButton>}
          </div>}
          {launch?.disabled && <span role="status">{t.agentDisabled}</span>}
          {launch?.selectedProfile && !apiKeySelected && <span>{t.agentProfile} · {launch.selectedProfile}</span>}
          {Boolean(showDiagnostics) && (launchSource || (showComponent && layers?.node.version) || runtimeOptions.some(option => {
            const source = runtimeSourceAvailability(option);
            return source?.version || source?.detail || source?.diagnostic;
          })) && <details className="agent-runtime-details" key={selected}><summary>{t.details}</summary>
            {connectionDiagnostic && !copyInConnectionRow && !runtimeError && !runtimeOptions.some(option => runtimeSourceAvailability(option)?.diagnostic) && <ErrorCopyButton projection={connectionDiagnostic} copyLabel={t.copyConnectionDiagnostic} />}
            {showComponent && layers?.node.version && <div>{t.agentStepNode} · {layers.node.version}</div>}
            {launchSource && <div className="agent-launch-source">
              <span>{t.agentLaunchProgram}</span><code>{launchSource.program}</code>
              <span>{t.agentModelSource}</span><span>{launchSource.modelsOnDemand ? t.agentModelOnDemand : t.agentModelOnStartup}</span>
            </div>}
            {runtimeOptions.map(option => {
              const source = runtimeSourceAvailability(option);
              if (!source?.version && !source?.detail && !source?.diagnostic) return null;
              const shownAtInstall = showConnectorRows && (source.diagnostic === installDiagnostic ||
                (installId && installId === sourceErrorId(source.diagnostic?.data)));
              return <div className="agent-runtime-observation" data-state={runtimeSourceState(option)} key={option.id}>
                <strong>{option.label}</strong>{source.version}{source.detail && <span>{source.detail}</span>}
                {source.diagnostic && !shownAtInstall && !repeatsWarning(source.diagnostic) && <ErrorProjection error={source.diagnostic} compact />}
              </div>;
            })}
          </details>}
        </div>
        <div className="agent-connection-table__actions">
          {configuration && definition.mode === "conversational" &&
            <IconButton purpose="assist" label={t.agentLaunchSettings} disabled={operationBusy || layers?.configurationLocked} onClick={() => setLaunchEditor(selected)}><SettingsIcon size={17} aria-hidden="true" /></IconButton>}
          {!showConfigurationTable && layers?.nextAction === "node" && configureNode}
        </div>
      </div>

      {showConfigurationTable && !launch?.disabled && <>
      {connectorRows}
      {authenticationOptions.length > 0 && <div className="agent-connection-table__group" inert={(settingsLocked && warningRow !== "authentication" && !authenticationDiagnostic && !authenticationError && !credentialError) || undefined}>
        <div className="agent-connection-table__group-label">{t.agentAuthentication}</div>
        <div className="agent-connection-table__group-content" aria-label={t.agentAuthentication} role="radiogroup">
          {authenticationOptions.map((option) => {
            const isSelected = option.id === selectedAuthenticationId;
            const status = selectedAuthenticationStatuses.find(candidate => candidate.authenticationId === option.id) ?? null;
            const hasDiagnostic = isSelected && (Boolean(authenticationDiagnostic) || warningRow === "authentication");
            return <div className="agent-auth-option" data-selected={isSelected} key={option.id}>
              <label className="agent-auth-option__choice">
                {authenticationOptions.length > 1 && <input type="radio" name={`agent-auth-${selected}`} checked={isSelected} disabled={operationBusy || settingsLocked || layers?.configurationLocked} onChange={() => requestSelection("authentication", option.id, authenticationOptionLabel(option, t))} />}
                <strong title={option.label}>{authenticationOptionLabel(option, t)}</strong>
              </label>
              <div className="agent-auth-option__control" inert={settingsLocked || undefined}>
                {option.credentialKind === "apiKey" && isSelected ? <>
                    {apiKeyEditorOpen ? <form className="agent-auth-option__editor" onSubmit={event => {
                      event.preventDefault();
                      if (apiKey.trim() && !operationBusy) void updateApiKey("save");
                    }}>
                      <input type="password" ref={focusApiKey} autoComplete="off" value={apiKey}
                        onFocus={event => event.currentTarget.form?.scrollIntoView({ block: "nearest", inline: "nearest" })}
                        onChange={event => { setEditingApiKey(true); setApiKey(event.target.value); }}
                        placeholder={selectedAuthenticationStatus?.state === "ready" ? t.agentReplaceApiKey : t.agentApiKey} aria-label={t.agentApiKey} />
                      <ActionGroup
                        secondary={<ActionButton type="button" purpose="assist" disabled={operationBusy} onClick={() => { setApiKey(""); setEditingApiKey(false); setApiKeyEditorDismissed(true); }}>{t.cancel}</ActionButton>}
                        primary={<ActionButton type="submit" purpose="advance" disabled={operationBusy || !apiKey.trim()}>{t.save}</ActionButton>} />
                    </form> : <div className="agent-auth-option__prepared">
                      <span className={selectedAuthenticationStatus?.state === "ready" ? "agent-requirement-status agent-requirement-status--ready" : "agent-requirement-status"}>{selectedAuthenticationStatus?.state === "ready" && <CheckIcon size={14} aria-hidden="true" />}{selectedAuthenticationStatus?.state === "ready" ? "••••••••" : !selectedAuthenticationStatus || selectedAuthenticationStatus.state === "unchecked" ? t.projectionNotChecked : selectedAuthenticationStatus?.state === "error" ? t.agentAuthenticationCheckFailed : t.agentApiKeyNotConfigured}</span>
                      <IconButton purpose="assist" label={selectedAuthenticationStatus?.state === "ready" ? t.agentReplaceApiKey : t.agentApiKey} onClick={() => { apiKeyFocusRequested.current = true; setEditingApiKey(true); setApiKeyEditorDismissed(false); }} disabled={operationBusy}><EditIcon size={14} aria-hidden="true" /></IconButton>
                      {selectedAuthenticationStatus?.state === "ready" && <IconButton purpose="assist" label={t.agentRemoveApiKey} onClick={() => setConfirmingApiKeyRemoval(true)} disabled={operationBusy}><DeleteIcon size={15} aria-hidden="true" /></IconButton>}
                    </div>}
                  </> : refreshingAuthentication === `${selected}:${option.id}` ? <span className="agent-requirement-status agent-requirement-status--loading"><RefreshIcon size={14} aria-hidden="true" />{t.agentAuthenticationLoading}</span> : <div className="agent-auth-option__prepared">
                    {!(hasDiagnostic && status?.state === "error") && <span className={status?.state === "ready" ? "agent-requirement-status agent-requirement-status--ready" : status?.state === "error" ? "agent-requirement-status agent-requirement-status--error" : "agent-requirement-status"} title={status?.detail ?? status?.account ?? undefined}>{status?.state === "ready" && <CheckIcon size={14} aria-hidden="true" />}{status?.detail && status.state === "ready" ? status.detail : authenticationStatusText(option, status)}{status?.state === "error" && <ErrorCopyButton error={status.detail ?? t.agentAuthenticationCheckFailed} />}</span>}
                {isSelected && authenticationActionsEnabled && option.credentialKind === "account" && <IconButton purpose="assist" label={t.agentRefreshAuthentication} onClick={() => { void refreshAccountAuthentication(selected, option.id); }} disabled={operationBusy || refreshingAuthentication === `${selected}:${option.id}`}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
                    {isSelected && authenticationActionsEnabled && option.interaction === "providerConfiguration" &&
                      <IconButton purpose="assist" label={t.agentOpenConfiguration} disabled={operationBusy}
                        onClick={() => customConfigured ? setCustomDialogOpen(true) : onOpenAuthConfiguration(selected)}>
                        <SettingsIcon size={16} aria-hidden="true" />
                      </IconButton>}
                    {isSelected && authenticationActionsEnabled && option.interaction === "login" && option.credentialKind === "account" &&
                      (layers?.nextAction === "authenticate" || status?.state !== "ready" || launch?.selectedProfile) &&
                      <ActionButton purpose="assist" onClick={requestLogin} disabled={operationBusy}>{t.agentConnectionActionLogin}</ActionButton>}
                  </div>}
                {isSelected && definition?.mode === "conversational" && (option.interaction === "providerConfiguration" || (option.interaction === "secretEditor" && !apiKeyPending)) && <IconButton label={t.agentRecheckAfterConfiguration} purpose="assist" onClick={() => onConnect(selected)} disabled={Boolean(operationBusy || settingsLocked || layers?.configurationLocked)}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
              </div>
              {isSelected && <ErrorProjection error={credentialError} fallback={t.unknownError} title={t.errorTitle} compact width="100%" />}
              {isSelected && <ErrorProjection error={authenticationError} fallback={t.unknownError} title={t.errorTitle} compact width="100%" />}
              {isSelected && warningRow === "authentication" && warningDetails}
              {isSelected && authenticationDiagnostic && !repeatsWarning(authenticationDiagnostic) &&
                <ErrorProjection error={authenticationDiagnostic} title={t.agentAuthenticationCheckFailed}
                  summary={layers?.authentication.detail ?? authenticationDiagnostic.message} width="100%" compact />}
            </div>;
          })}
          {confirmingApiKeyRemoval && <div className="agent-api-key-removal">
            <span>{t.agentRemoveApiKeyConfirmation}</span>
            <ActionGroup
              secondary={<ActionButton purpose="assist" onClick={() => setConfirmingApiKeyRemoval(false)} disabled={operationBusy}>{t.cancel}</ActionButton>}
              primary={<ActionButton purpose="destructive" onClick={() => void updateApiKey("remove")} disabled={operationBusy}>{t.agentRemoveApiKey}</ActionButton>} />
          </div>}
        </div>
      </div>}
      <div className="agent-connection-table__row agent-connection-table__row--connection">
        <div className="agent-connection-table__label">{t.agentStepConnection}</div>
        <div className="agent-connection-table__value">
          <div className="agent-connection-table__result">
            {layers?.connection.state === "connecting" || selectedOperation === "connect" ? <span className="agent-connection-actions__status agent-connection-actions__status--loading"><RefreshIcon size={15} aria-hidden="true" />{t.agentConnecting}</span>
              : agentConnectionUsable(layers) ? <span className="agent-connection-actions__status agent-connection-actions__status--ready"><CheckIcon size={15} aria-hidden="true" />{t.agentReady}</span>
              : <span className={layers?.connection.state === "failed" ? "agent-requirement-status agent-requirement-status--error" : "agent-requirement-status"}>{connectionLabel}</span>}
            {statusNotice && statusNotice !== connectionLabel && <small className="agent-connection-summary__detail agent-connection-table__condition" role="status">{statusNotice}</small>}
          </div>
          {warningRow === "protocol" && warningDetails}
          {!warning && layers?.connection.state === "failed" && selectedConnectionDetail && layers.install.state !== "missing" && layers.install.state !== "repairRequired" && <span role="alert" className="agent-connection-summary__detail">{selectedConnectionDetail}</span>}
        </div>
        <div className="agent-connection-table__actions">
          {connectionOwnsCatalog && onRetryModels
            ? <ActionButton type="button" purpose="entry" disabled={operationBusy || settingsLocked || apiKeyPending} onClick={() => onRetryModels(selected)}>{t.retry}</ActionButton>
            : layers?.nextAction === "connect" && <ActionButton type="button" purpose="entry" disabled={operationBusy || settingsLocked || apiKeyPending} onClick={() => onConnect(selected)}>{layers.connection.state === "failed" ? t.retry : t.agentConnectionActionConnect}</ActionButton>}
          {connectionDiagnostic && copyInConnectionRow && <ErrorCopyButton projection={connectionDiagnostic} copyLabel={t.copyConnectionDiagnostic} />}
        </div>
      </div>
      </>}
    </div>
    </div>
    {!showConfigurationTable && statusNotice && <small className="agent-connection-summary__detail agent-connection-table__condition" role="status">{statusNotice}</small>}
    {installProgress?.adapter === selected && !dismissInstallProgress && <OperationStatusDialog key={installProgress.identity} identity={installProgress.identity} title={t.agentStepInstall}
      busy={connectionAction.installing} detail={update?.state === "installing" ? update.detail : null}
      onCancel={() => { void cancelAgentConnectorInstall(selected); }} cancelLabel={t.agentConnectorCancelWait} t={t} />}
    {connectionAction.installing && !installProgress && <ProgressSteps identity={`agent-install:${selected}`} locale={t === locales["en-US"] ? "en-US" : "zh-CN"}
      orientation="horizontal" label={t.agentConnectionProgress} className="agent-connection-operation"
      items={[{ id: "install", status: "running", title: t.agentStepInstall, detail: layers?.connectorUpdate?.state === "installing" && layers.connectorUpdate.detail ? layers.connectorUpdate.detail : t.agentConnectorDownloading, statusLabel: t.statusCheckRunning }]} />}
    {layers?.connection.state === "connecting" && <ProgressSteps identity={`agent-connect:${selected}`} locale={t === locales["en-US"] ? "en-US" : "zh-CN"}
      orientation="horizontal" label={t.agentConnectionProgress} className="agent-connection-operation"
      items={[{ id: "connection", status: "running", title: t.agentStepConnection, detail: layers?.connectorUpdate?.state === "verifying" ? (layers.connectorUpdate.detail ?? t.agentConnectorVerifying) : t.agentConnecting, statusLabel: t.statusCheckRunning }]} />}
    </div>
    {definition?.mode === "configurationOnly" && <div className="agent-capability-note"><strong>{t.agentConfigurationOnly}</strong></div>}
    </section>
    </div>}
    </div>
    </section>

    {layers?.configurationLocked && <p role="status" className="agent-connection-summary__detail">{t.agentSelectionRunning}</p>}
    {pendingSelection && <Dialog labelledBy="agent-selection-title" dismissOnBackdrop={false} onClose={() => setPendingSelection(null)}>
      <div className="confirmation-card"><h2 id="agent-selection-title">{t.agentSelectionConfirmTitle}</h2><p>{pendingSelection.label}</p><ActionGroup className="confirmation-actions"
      secondary={<ActionButton purpose="assist" autoFocus onClick={() => setPendingSelection(null)}>{t.cancel}</ActionButton>}
      primary={<ActionButton purpose="destructive" disabled={operationBusy || Boolean(connectionLayers?.find(layer => layer.adapter === pendingSelection.adapter)?.configurationLocked)} onClick={() => { void applySelection(pendingSelection); setPendingSelection(null); }}>{t.agentSelectionConfirm}</ActionButton>} /></div></Dialog>}
    {confirmKey && <Dialog labelledBy="agent-key-title" dismissOnBackdrop={false} onClose={() => setConfirmKey(false)}>
      <div className="confirmation-card"><h2 id="agent-key-title">{t.agentSelectionConfirmTitle}</h2>
        <ActionGroup className="confirmation-actions" secondary={<ActionButton purpose="assist" onClick={() => setConfirmKey(false)}>{t.cancel}</ActionButton>}
          primary={<ActionButton purpose="destructive" disabled={operationBusy || layers?.configurationLocked} onClick={() => void updateApiKey("save")}>{t.agentSelectionConfirm}</ActionButton>} />
      </div></Dialog>}
    {removal && <Dialog labelledBy="connector-removal-title" busy={removing} dismissOnBackdrop={false} onClose={() => { if (!removing) setRemoval(null); }}>
      <div className="confirmation-card"><h2 id="connector-removal-title">{t.agentRemoveConnector} · {removal.adapter} {removal.version}</h2>
        <ActionGroup className="confirmation-actions" secondary={<ActionButton purpose="assist" disabled={removing} onClick={() => setRemoval(null)}>{t.cancel}</ActionButton>}
          primary={<ActionButton purpose="destructive" disabled={removing} onClick={() => void withdraw()}>{t.agentRemoveConnector}</ActionButton>} />
      </div></Dialog>}
    {launchEditor === selected && configuration && <AgentLaunchSettingsDialog key={selected} adapter={selected} name={agentName}
      configuration={configuration} projectId={projectId} connected={layers?.connection.state === "connected"} t={t} onClose={() => setLaunchEditor(null)} />}
    {customDialogOpen && <CustomAgentsDialog connected={Object.keys(connectionStatesByAdapter).filter(id => connectionStatesByAdapter[id] === "connected")} projectId={projectId} configuration={configuration} t={t} onClose={() => setCustomDialogOpen(false)} />}

  </div>;
}
