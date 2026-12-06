import { useState } from "react";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntryLifecycleActions } from "./useProjectEntryLifecycleActions";
import type { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import { SettingsWorkspace, type SettingsSection } from "../settings/SettingsWorkspace";
import { SettingsGroup } from "../settings/SettingsGroup";
import { AppearanceSettingsPanel } from "../settings/AppearanceSettingsPanel";
import { AgentConnectionsPanel } from "../settings/AgentConnectionsPanel";
import { AgentIntentsPanel } from "../settings/AgentIntentsPanel";
import { AboutSettingsPanel } from "../settings/AboutSettingsPanel";
import { NodeRuntimePanel } from "../settings/NodeRuntimePanel";
import { WorkspaceSettingsPanel } from "../settings/WorkspaceSettingsPanel";
import { PreviewBundlesPanel } from "../settings/PreviewBundlesPanel";
import { ProjectGovernanceSettingsPanel } from "./ProjectGovernanceSettingsPanel";
import { ensureAgentModels, loadAgentIntentModelParameters } from "../../lib/desktop";

export function ProjectEntrySettings({
  open,
  section,
  previewEnabled,
  model,
  agentActions,
  lifecycleActions,
  projectActions,
  agentSettingsTarget,
  serviceAssistantRevision,
  onSectionChange,
}: {
  open: boolean;
  section: SettingsSection;
  previewEnabled: boolean;
  model: ProjectEntryModel;
  agentActions: ReturnType<typeof useProjectEntryAgentActions>;
  lifecycleActions: ReturnType<typeof useProjectEntryLifecycleActions>;
  projectActions: ReturnType<typeof useProjectEntryProjectActions>;
  agentSettingsTarget: string | undefined;
  serviceAssistantRevision: number;
  onSectionChange: (section: SettingsSection) => void;
}) {
  const [settingsBundleRevision, setSettingsBundleRevision] = useState(0);
  if (!open) return null;
  const {
    t, locale, setLocale, theme, setTheme, appearanceSettings, runtime,
    runtimeRefreshing, runtimeBusy, runtimeSettingsError,
    agentProbes, agentConfiguration, agentMetadata, agentModels, agentSettingsError,
  } = model.application;
  const selectedProject = model.project.selectedProject;
  const targetRefOptions = model.project.targetRefOptions;
  return <SettingsWorkspace title={t.settingsTitle} section={section} previewEnabled={previewEnabled}
    labels={{ general: t.settingsGeneral, appearance: t.settingsAppearance, agents: t.agentConnections, workspace: t.environmentTitle, preview: t.settingsPreview, runtime: t.settingsRuntime, about: t.about }}
    onSectionChange={onSectionChange}>
    {section === "general" && <div className="settings-pane settings-pane--general">
      <SettingsGroup title={t.language}><div className="settings-preference-row"><div className="settings-segmented" role="group" aria-label={t.language}><button type="button" className={locale === "zh-CN" ? "active" : ""} onClick={() => setLocale("zh-CN")}>{t.languageZh}</button><button type="button" className={locale === "en-US" ? "active" : ""} onClick={() => setLocale("en-US")}>{t.languageEn}</button></div></div></SettingsGroup>
      {selectedProject && <ProjectGovernanceSettingsPanel key={selectedProject.id} projectId={selectedProject.id} t={t} />}
    </div>}
    {section === "appearance" && <div className="settings-pane settings-pane--appearance"><AppearanceSettingsPanel theme={theme} setTheme={setTheme} settings={appearanceSettings} locale={locale} /></div>}
    {section === "agents" && <div className="settings-pane settings-pane--agents"><AgentConnectionsPanel key={agentSettingsTarget ?? "default"} initialAdapter={agentSettingsTarget}
      observationHistorical={model.application.agentCatalogHistorical} observationError={model.application.agentCatalogReadError} probes={agentProbes} configuration={agentConfiguration} modelsByAdapter={agentModels} metadataEntries={agentMetadata.entries} connectionStatesByAdapter={agentMetadata.connectionStates ?? {}} connectionDetailsByAdapter={agentMetadata.connectionDetails ?? {}} connectionLayers={agentMetadata.connectionLayers ?? []} definitions={agentMetadata.definitions} customAgents={agentMetadata.customAgents ?? []} modelDiscovery={agentMetadata.modelDiscovery} modelDiscoveryDiagnostics={agentMetadata.modelDiscoveryDiagnostics} onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      error={agentSettingsError}
      onConnect={(adapter) => void agentActions.connectAgent(adapter)} onRunLogin={agentActions.openAgentLogin}
      onOpenAuthConfiguration={(adapter) => void agentActions.openAgentCredentialConfiguration(adapter)} onSaveApiKey={agentActions.saveApiKey} onRemoveApiKey={agentActions.removeApiKey}
      onAuthenticationChange={(adapter, authenticationId) => void agentActions.changeAgentAuthentication(adapter, authenticationId)} onUseSystem={(adapter) => void agentActions.resetAgentExecutable(adapter)}
      onUseCodexApp={() => void agentActions.selectCodexAppRuntime()}
      onPreferredAgentsChange={(adapters) => void agentActions.changePreferredAgents(adapters)} t={t}
      onOpenRuntimeSettings={() => onSectionChange("runtime")}
    />
    <AgentIntentsPanel state={model.application.intentState} metadata={agentMetadata} locale={locale} t={t} onRetryModels={(adapter) => void agentActions.retryAgentModels(adapter)}
      onEnsureModels={(adapter) => ensureAgentModels(adapter).catch(() => {})}
      onLoadModelParameters={(adapter, modelName) => void loadAgentIntentModelParameters(adapter, modelName).catch(() => {})} /></div>}
    {section === "workspace" && selectedProject && <WorkspaceSettingsPanel previewEnabled={previewEnabled} bundleRevision={settingsBundleRevision} key={selectedProject.id} projectId={selectedProject.id} targetRefs={targetRefOptions} serviceRevision={serviceAssistantRevision} onServiceChange={lifecycleActions.refreshPreviewRuntime} t={t} />}
    {previewEnabled && <div hidden={section !== "preview"}><PreviewBundlesPanel active={section === "preview"} t={t} nodeVersion={runtime?.node.version} onOpenRuntime={() => onSectionChange("runtime")} onBundlesChange={() => setSettingsBundleRevision(value => value + 1)} /></div>}
    {section === "runtime" && <div className="settings-pane settings-pane--runtime"><NodeRuntimePanel historical={model.application.runtimeHistorical} runtime={runtime} refreshing={runtimeRefreshing} busy={runtimeBusy} error={runtimeSettingsError} onRefresh={() => void projectActions.refreshNodeRuntime()} onSelect={(command) => void projectActions.changeNodeRuntime(command)} onChoose={() => void projectActions.pickNodeRuntime()} t={t} /></div>}
    {section === "about" && <AboutSettingsPanel t={t} locale={locale} />}
  </SettingsWorkspace>;
}
