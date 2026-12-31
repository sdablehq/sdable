import { useMemo } from "react";
import { getAgentCatalog, getAgentConfiguration } from "../../lib/desktop";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { AgentConfiguration, AgentMetadataCache } from "../../types/session";
import { applicationStore, type ApplicationUpdate } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";

let errorLabel = "";
const catalogRead = createProjectionRead(getAgentCatalog, applyAgentCatalog, reason => {
  const error = toAppResponseError(reason, errorLabel);
  applicationStore.setState(data => ({ agentFeedback: { ...data.agentFeedback, catalogHistorical: true, catalogReadError: error } }));
  throw error;
});
const configurationRead = createProjectionRead(getAgentConfiguration, applyAgentConfiguration, reason => { throw reason; });

export function setAgentSettingsError(value: ApplicationUpdate<string | ApplicationCommandError | null>) {
  applicationStore.setState(data => ({ agentFeedback: {
    ...data.agentFeedback, settingsError: typeof value === "function" ? value(data.agentFeedback.settingsError) : value,
  } }));
}

export function applyAgentCatalog(catalog: AgentMetadataCache) {
  applicationStore.setState(data => {
    if (data.agentConfiguration?.revision && catalog.configurationRevision !== data.agentConfiguration.revision) return data;
    return {
      agentCatalog: catalog,
      agentFeedback: {
        ...data.agentFeedback, catalogHistorical: false, catalogReadError: null,
        settingsError: data.agentFeedback.settingsError === data.agentFeedback.catalogReadError ? null : data.agentFeedback.settingsError,
      },
    };
  });
}

export function refreshAgentCatalog(): Promise<void> {
  return catalogRead.refresh();
}

export function applyAgentConfiguration(configuration: AgentConfiguration) {
  const changed = applicationStore.getState().agentConfiguration?.revision !== configuration.revision;
  if (changed) catalogRead.supersede();
  applicationStore.setState(data => ({
    agentConfiguration: configuration,
    ...(changed ? {
      agentCatalog: data.agentCatalog.configurationRevision === configuration.revision ? data.agentCatalog : {
        configurationRevision: "", entries: {}, definitions: data.agentCatalog.definitions,
        customAgents: configuration.customAgents, connectionLayers: [],
      },
      agentFeedback: {
        ...data.agentFeedback, catalogHistorical: false, catalogReadError: null,
        settingsError: data.agentFeedback.settingsError === data.agentFeedback.catalogReadError ? null : data.agentFeedback.settingsError,
      },
    } : {}),
  }));
  if (changed) void refreshAgentCatalog().catch(setAgentSettingsError);
}

export function setAgentConfiguration(configuration: AgentConfiguration) {
  configurationRead.supersede();
  applyAgentConfiguration(configuration);
}

export function refreshAgentConfiguration(): Promise<void> {
  return configurationRead.refresh();
}

export async function reloadAgentConfigurationAfterFailure() {
  const previous = applicationStore.getState().agentConfiguration?.revision;
  await refreshAgentConfiguration();
  const current = applicationStore.getState().agentConfiguration;
  if (current?.revision === previous) await refreshAgentCatalog();
  return current;
}

export function selectAgentModels(catalog: AgentMetadataCache) {
  return Object.fromEntries(Object.values(catalog.entries)
    .filter(entry => entry.probe.state === "ready" && entry.probe.chatCapable && catalog.modelDiscovery?.[entry.adapter]?.state === "ready")
    .map(entry => [entry.adapter, entry.models]));
}

export function useApplicationAgents({ unknownError }: { desktop: boolean; unknownError: string }) {
  errorLabel = unknownError;
  const agentConfiguration = useApplicationStore(data => data.agentConfiguration);
  const agentMetadata = useApplicationStore(data => data.agentCatalog);
  const feedback = useApplicationStore(data => data.agentFeedback);
  const agentProbes = useMemo(() => Object.values(agentMetadata.entries).map(entry => entry.probe), [agentMetadata]);
  const agentModels = useMemo(() => selectAgentModels(agentMetadata), [agentMetadata]);
  return {
    agentConfiguration, agentMetadata, agentProbes, agentModels,
    agentCatalogHistorical: feedback.catalogHistorical, agentCatalogReadError: feedback.catalogReadError,
    agentSettingsError: feedback.settingsError, agentOperations: feedback.operations,
    setAgentConfiguration, refreshAgentConfiguration, refreshAgentCatalog, applyAgentCatalog, applyAgentConfiguration, setAgentSettingsError,
  };
}
