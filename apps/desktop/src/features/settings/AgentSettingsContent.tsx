import { ensureAgentModels, loadAgentIntentModelParameters } from "../../lib/desktop";
import type { useProjectEntryAgentActions } from "../projects/useProjectEntryAgentActions";
import type { ProjectEntryModel } from "../projects/useProjectEntryModel";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { AgentIntentsPanel } from "./AgentIntentsPanel";

type AgentSettingsContentProps = {
  model: ProjectEntryModel;
  agentActions: ReturnType<typeof useProjectEntryAgentActions>;
  initialAdapter?: string | undefined;
  onOpenRuntimeSettings: () => void;
};

export function AgentSettingsContent({ model, agentActions, initialAdapter, onOpenRuntimeSettings }: AgentSettingsContentProps) {
  const { t, locale, agentConfiguration, agentMetadata, agentSettingsError } = model.application;
  return <>
    <AgentConnectionsPanel key={initialAdapter ?? "default"} initialAdapter={initialAdapter}
      observationHistorical={model.application.agentCatalogHistorical} observationError={model.application.agentCatalogReadError}
      connectionStatesByAdapter={agentMetadata.connectionStates ?? {}} connectionDetailsByAdapter={agentMetadata.connectionDetails ?? {}}
      configuration={agentConfiguration} metadataEntries={agentMetadata.entries}
      connectionLayers={agentMetadata.connectionLayers ?? []} definitions={agentMetadata.definitions}
      customAgents={agentMetadata.customAgents ?? []} modelDiscovery={agentMetadata.modelDiscovery}
      modelDiscoveryDiagnostics={agentMetadata.modelDiscoveryDiagnostics}
      onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      error={agentSettingsError}
      onConnect={(adapter) => void agentActions.connectAgent(adapter)} onRunLogin={agentActions.openAgentLogin}
      onOpenAuthConfiguration={(adapter) => void agentActions.openAgentCredentialConfiguration(adapter)}
      onSaveApiKey={agentActions.saveApiKey} onRemoveApiKey={agentActions.removeApiKey}
      onAuthenticationChange={(adapter, authenticationId) => void agentActions.changeAgentAuthentication(adapter, authenticationId)}
      onUseSystem={(adapter) => void agentActions.resetAgentExecutable(adapter)}
      onUseCodexApp={() => void agentActions.selectCodexAppRuntime()} t={t}
      onOpenRuntimeSettings={onOpenRuntimeSettings} />
    <AgentIntentsPanel state={model.application.intentState} metadata={agentMetadata} locale={locale} t={t}
      onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      onEnsureModels={(adapter) => ensureAgentModels(adapter).catch(() => {})}
      onLoadModelParameters={(adapter, modelName) => void loadAgentIntentModelParameters(adapter, modelName).catch(() => {})} />
  </>;
}
