import { useApplicationStore } from "../../state/application/useApplicationStore";
import { runApplicationAgentOperation } from "../../state/application/agentOperations";
import { refreshAgentCatalog } from "../../features/settings/useApplicationAgents";
import { useEffect } from "react";
import type { AgentConnectionLayers, AgentMetadataCache, AgentModelDiscovery } from "../../types/session";
import type { Translation } from "../../i18n/locales";
import { sourceErrorId, type ErrorPresentation } from "../../lib/errors";
import { installAgentConnector, checkAgentConnectorUpdates, getAgentConnectorUpdates, checkAgentRuntime } from "../../lib/desktop.ts";
import type { AgentConnectorCandidate } from "../../types/session";

let connectorUpdatesRead: Promise<void> | null = null;
function readConnectorUpdates() {
  if (connectorUpdatesRead) return connectorUpdatesRead;
  connectorUpdatesRead = getAgentConnectorUpdates().then(() => refreshAgentCatalog()).finally(() => { connectorUpdatesRead = null; });
  return connectorUpdatesRead;
}

export function connectionLayersFor(catalog: AgentMetadataCache, adapter: string | null | undefined): AgentConnectionLayers | null {
  return findConnectionLayers(catalog.connectionLayers, adapter);
}

export function findConnectionLayers(layers: AgentConnectionLayers[] | undefined, adapter: string | null | undefined): AgentConnectionLayers | null {
  if (!adapter) return null;
  return layers?.find((candidate) => candidate.adapter === adapter) ?? null;
}

export function catalogFailureOwner(layers: AgentConnectionLayers | null, discovery: AgentModelDiscovery | undefined, diagnostic: AgentModelDiscovery["diagnostic"]) {
  if (discovery?.state !== "failed") return null;
  const id = sourceErrorId((diagnostic ?? discovery.diagnostic)?.data);
  if (!id) return null;
  return id === sourceErrorId(layers?.connectionWarning?.diagnostic.data) ? "connection" : "catalog";
}

function agentConnectionArtifactUsable(layers: AgentConnectionLayers): boolean {
  return layers.install.state !== "missing" && layers.install.state !== "repairRequired";
}

function agentConnectionPrerequisitesReady(layers: AgentConnectionLayers | null): boolean {
  return layers !== null && (layers.install.state === "notRequired" || layers.node.state === "ready") && layers.availability.state === "available";
}

export function agentConnectionUsable(layers: AgentConnectionLayers | null): boolean {
  return layers !== null
    && layers.nextAction !== "authenticate"
    && agentConnectionArtifactUsable(layers)
    && layers.connection.state === "connected"
    && layers.capability.state === "ready";
}

export function connectionStateLabel(layers: AgentConnectionLayers, t: Translation) {
  if (layers.nextAction === "authenticate") return t.agentConnectionStateNeedsLogin;
  if (layers.connection.state === "connected") return t.agentConnectionStateConnected;
  if (layers.availability.state === "unknown" && layers.availability.repair !== "selection") return t.agentNotChecked;
  if (layers.nextAction === "checking") return t.agentConnectionStateChecking;
  if (layers.nextAction === "node") return t.agentConnectionStateNode;
  if (layers.nextAction === "download" || layers.nextAction === "runtime") return t.agentRuntimeUnavailable;
  if (layers.nextAction === "install") return t.agentConnectionStateNeedsInstall;
  if (layers.nextAction === "repair") return t.agentConnectionStateNeedsRepair;
  return t.agentConnectionStateNotReady;
}

export function connectionActionLabel(layers: AgentConnectionLayers, t: Translation) {
  if (layers.nextAction === "node" || layers.nextAction === "checking") return null;
  if (layers.nextAction === "download" || layers.nextAction === "runtime") return t.agentRuntimeRecheck;
  if (layers.nextAction === "install" || layers.nextAction === "repair") return t.agentConnectorProbeCandidate;
  if (layers.nextAction === "authenticate") return t.agentConnectionActionLogin;
  if (layers.nextAction === "connect") return t.agentConnectionActionConnect;
  return null;
}

export function connectionGuidance(layers: AgentConnectionLayers, agentName: string, t: Translation) {
  if (layers.availability.repair === "selection") return t.agentRuntimeRepairSelection;
  if (layers.nextAction === "checking") return t.agentStepChecking;
  if (layers.nextAction === "node") return t.agentConnectionStateNode;
  if (layers.availability.state === "unknown") return t.agentRuntimeUnavailable;
  if (layers.nextAction === "download" || layers.nextAction === "runtime") {
    if (layers.runtimeSelection === "cursor-sdk") return t.agentRuntimeRecheck;
    switch (layers.availability.repair) {
      case "application": return t.agentRuntimeRepairApplication;
      case "loginShell": return t.agentRuntimeRepairLoginShell(agentName);
      case "configuredProgram": return t.agentRuntimeRepairConfiguredProgram;
      default: return t.agentConnectionGuidanceDownload(agentName);
    }
  }
  return null;
}

export function agentConnectionLocksSettings(layers: AgentConnectionLayers) {
  return layers.nextAction === "checking"
    || layers.nextAction === "node"
    || layers.nextAction === "download"
    || layers.nextAction === "runtime"
    || layers.nextAction === "install"
    || layers.nextAction === "repair";
}

export function installDetailLabel(layers: AgentConnectionLayers, t: Translation) {
  if (layers.install.state === "missing") return t.agentConnectionInstallMissingDetail;
  if (layers.install.state === "repairRequired") return t.agentConnectionInstallRepairDetail;
  if (layers.install.state === "updateAvailable") return t.agentConnectionInstallUpdateDetail;
  return layers.install.detail;
}

export function agentConnectionDiagnostic(agentName: string, layers: AgentConnectionLayers, t: Translation): ErrorPresentation {
  return {
    summary: `${agentName} · ${connectionStateLabel(layers, t)}`,
    code: null,
    incidentId: null,
    errorId: null,
    technicalDetail: [
      `node: ${layers.node.state}${layers.node.detail ? ` — ${layers.node.detail}` : ""}`,
      `runtime: ${layers.availability.state}${layers.availability.detail ? ` — ${layers.availability.detail}` : ""}`,
      ...layers.availability.options.map((option) => `runtime ${option.id}: ${option.available ? "available" : "unavailable"}${option.detail ? ` — ${option.detail}` : ""}`),
      `installation: ${layers.install.state}${layers.install.detail ? ` — ${layers.install.detail}` : ""}`,
      `authentication: ${layers.authentication.state}${layers.authentication.detail ? ` — ${layers.authentication.detail}` : ""}`,
      `connection: ${layers.connection.state}${layers.connection.detail ? ` — ${layers.connection.detail}` : ""}`,
      `capability: ${layers.capability.state}${layers.capability.detail ? ` — ${layers.capability.detail}` : ""}`,
      `maintenance: ${layers.maintenance.action ?? "none"}${layers.maintenance.detail ? ` — ${layers.maintenance.detail}` : ""}`,
      ...layers.authentication.methods.map((method) => `auth method: ${method.id} (${method.kind ?? "agent"}${method.requiresTerminal ? ", terminal" : ""})`),
    ].join("\n"),
    diagnosticData: JSON.stringify(layers, null, 2),
    module: "agent-connection",
    scenario: "connection-facts",
    scopes: [{ module: "agent-connection", scenario: "connection-facts" }],
    causes: [],
    handlingErrors: [],
    additionalDiagnostics: [],
  };
}

export function useAgentConnectionAction(options: {
  adapter: string; layers: AgentConnectionLayers | null; t: Translation;
  onConnect: (adapter: string) => void; onRunLogin: (adapter: string) => Promise<unknown>; onAuthenticate?: ((adapter: string) => void | Promise<unknown>) | undefined;
}) {
  const { adapter, layers, t, onConnect, onRunLogin, onAuthenticate } = options;
  const operation = useApplicationStore(data => data.agentFeedback.operations[adapter]);
  const checkingDirectory = useApplicationStore(data => data.agentFeedback.connectorChecks[adapter] ?? false);
  const update = layers?.connectorUpdate;
  const raw = update?.candidate;
  const candidate = raw ? { ...raw.definition, source: raw.directory.archiveUrl, catalogSha256: raw.directory.catalogSha256, selectedClient: raw.basis.selectedClient, confirmationToken: raw.confirmationToken } : null;
  const checking = checkingDirectory || update?.state === "checking";
  const installing = operation === "installing" || update?.state === "installing";
  const busy = operation !== undefined || checking || installing;
  const canProbeCandidate = agentConnectionPrerequisitesReady(layers) && !busy;
  const canInstallCandidate = canProbeCandidate && candidate !== null;
  const independentLifecycle = layers?.nextAction === "connect" || layers?.nextAction === "authenticate";
  const lifecycleBusy = busy && !(checking && !installing && operation !== "refreshing" && independentLifecycle);
  const busyLabel = operation === "connect" ? t.agentConnecting
    : operation === "refreshing" ? t.agentRuntimeChecking
    : operation === "login" ? t.agentAuthenticationLoading
    : checking && !installing ? t.agentConnectorCheckingCandidate : t.agentConnectorDownloading;
  const label = layers && ["install", "repair"].includes(layers.nextAction) && candidate ? t.agentConnectorInstallCandidate(candidate.version) : layers ? connectionActionLabel(layers, t) : null;
  const managedConnector = useApplicationStore(data => data.agentCatalog.definitions.find(item => item.adapter === adapter)?.connectionProtocol?.delivery === "managed");
  useEffect(() => {
    if (managedConnector) void readConnectorUpdates().catch(() => undefined);
  }, [managedConnector, adapter]);
  async function probeCandidate() {
    if (!canProbeCandidate) return null;
    try {
      const states = await runApplicationAgentOperation(adapter, "checking", async () => {
        const result = await checkAgentConnectorUpdates();
        await refreshAgentCatalog().catch(() => undefined);
        return result;
      });
      const next = states?.find(state => state.adapter === adapter)?.candidate;
      return next ? { ...next.definition, source: next.directory.archiveUrl, catalogSha256: next.directory.catalogSha256, selectedClient: next.basis.selectedClient, confirmationToken: next.confirmationToken } : null;
    } catch { return null; }
  }
  async function installCandidate() {
    if (!canInstallCandidate || !candidate) return;
    try {
      await runApplicationAgentOperation(adapter, "installing", async () => {
        try { await installAgentConnector(adapter, candidate.confirmationToken); }
        finally { await refreshAgentCatalog().catch(() => undefined); }
      });
    } catch {  }
  }
  async function run() {
    if (!layers || lifecycleBusy) return;
    if (layers.nextAction === "authenticate") { await (onAuthenticate ?? onRunLogin)(adapter); return; }
    if (layers.nextAction === "connect") { onConnect(adapter); return; }
    if (["install", "repair"].includes(layers.nextAction)) { if (candidate) await installCandidate(); else await probeCandidate(); return; }
    if (["download", "runtime"].includes(layers.nextAction)) {
      try {
        await runApplicationAgentOperation(adapter, "refreshing", async () => {
          await checkAgentRuntime(adapter);
          await refreshAgentCatalog();
        });
      } catch {  }
    }
  }
  const candidateNotice = update?.state === "failed" || update?.state === "unchecked" ? update.detail : update?.state === "checked" && !candidate ? t.agentConnectorCandidateMissing : null;
  return { label, busy, installing, lifecycleBusy, busyLabel, run, candidate, candidateNotice, canProbeCandidate, canInstallCandidate, probeCandidate, installCandidate };
}

export function useAgentConnectionMaintenance(options: {
  adapter: string; layers: AgentConnectionLayers | null; t: Translation;
  onProbeCandidate: () => Promise<AgentConnectorCandidate | null>;
}) {
  const { layers, t, onProbeCandidate } = options;
  const busy = layers?.connectorUpdate?.state === "checking" || layers?.connectorUpdate?.state === "installing" || layers?.connectorUpdate?.state === "verifying";
  const offered = agentConnectionPrerequisitesReady(layers) && layers?.maintenance.action !== null && layers?.maintenance.action !== undefined;
  return { label: offered ? t.agentConnectionActionRefreshUpdateConnector : null, busy, checking: layers?.connectorUpdate?.state === "checking", notice: layers?.connectorUpdate?.detail ?? null,
    run: () => offered && !busy ? onProbeCandidate() : Promise.resolve(null) };
}
