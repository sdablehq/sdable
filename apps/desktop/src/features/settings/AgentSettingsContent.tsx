import { useState } from "react";
import { ensureAgentModels, loadAgentIntentModelParameters } from "../../lib/desktop";
import type { useProjectEntryAgentActions } from "../projects/useProjectEntryAgentActions";
import type { ProjectEntryModel } from "../projects/useProjectEntryModel";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { AgentIntentsPanel } from "./AgentIntentsPanel";

type AgentSettingsContentProps = {
  model: { application: Pick<ProjectEntryModel["application"],
    "t" | "locale" | "agentConfiguration" | "agentMetadata" | "agentSettingsError" | "agentCatalogHistorical" | "agentCatalogReadError" | "intentState"> };
  agentActions: ReturnType<typeof useProjectEntryAgentActions>;
  initialAdapter?: string | undefined;
  projectId?: string | undefined;
  onOpenRuntimeSettings: () => void;
};

export function AgentSettingsContent({ model, agentActions, initialAdapter, projectId, onOpenRuntimeSettings }: AgentSettingsContentProps) {
  const { t, locale, agentConfiguration, agentMetadata, agentSettingsError } = model.application;
  const [repair, setRepair] = useState<{ adapter: string; returnTo: HTMLElement } | null>(null);
  return <>
    <AgentConnectionsPanel key={initialAdapter ?? "default"} initialAdapter={initialAdapter} projectId={projectId}
      repair={repair} onReturnToIntent={() => {
        repair?.returnTo.focus();
        repair?.returnTo.scrollIntoView({ block: "center" });
        setRepair(null);
      }}
      observationHistorical={model.application.agentCatalogHistorical} observationError={model.application.agentCatalogReadError}
      connectionStatesByAdapter={agentMetadata.connectionStates ?? {}} connectionDetailsByAdapter={agentMetadata.connectionDetails ?? {}}
      configuration={agentConfiguration} metadataEntries={agentMetadata.entries} conversationAvailable={agentMetadata.conversationAvailable ?? {}}
      connectionLayers={agentMetadata.connectionLayers ?? []} definitions={agentMetadata.definitions}
      customAgents={agentMetadata.customAgents ?? []} modelDiscovery={agentMetadata.modelDiscovery}
      modelDiscoveryDiagnostics={agentMetadata.modelDiscoveryDiagnostics}
      onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      error={agentSettingsError}
      onConnect={(adapter) => void agentActions.connectAgent(adapter)} onRunLogin={agentActions.openAgentLogin}
      onOpenAuthConfiguration={(adapter) => void agentActions.openAgentCredentialConfiguration(adapter)}
      onSaveApiKey={agentActions.saveApiKey} onRemoveApiKey={agentActions.removeApiKey}
      onAuthenticationChange={agentActions.changeAgentAuthentication}
      onUseSystem={agentActions.resetAgentExecutable}
      onUseCodexApp={agentActions.selectCodexAppRuntime} t={t}
      onOpenRuntimeSettings={onOpenRuntimeSettings} />
    <AgentIntentsPanel historical={model.application.agentCatalogHistorical} onRepair={(adapter, returnTo) => setRepair({ adapter, returnTo })} state={model.application.intentState} metadata={agentMetadata} locale={locale} t={t} projectId={projectId}
      onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      onEnsureModels={(adapter) => ensureAgentModels(adapter).catch(() => {})}
      onLoadModelParameters={(adapter, modelName) => void loadAgentIntentModelParameters(adapter, modelName).catch(() => {})} />
  </>;
}
