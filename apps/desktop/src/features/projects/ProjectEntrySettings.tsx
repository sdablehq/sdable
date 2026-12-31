import { ProjectResources } from "../settings/ProjectResources";
import { useState } from "react";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntryLifecycleActions } from "./useProjectEntryLifecycleActions";
import type { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import { SettingsWorkspace, type SettingsSection } from "../settings/SettingsWorkspace";
import { VoiceSettingsPanel } from "../settings/VoiceSettingsPanel";
import { isDesktopShellAvailable } from "../../lib/desktop";
import { SettingsGroup } from "../settings/SettingsGroup";
import { AppearanceSettingsPanel } from "../settings/AppearanceSettingsPanel";
import { AgentSettingsContent } from "../settings/AgentSettingsContent";
import { AboutSettingsPanel } from "../settings/AboutSettingsPanel";
import { NodeRuntimePanel } from "../settings/NodeRuntimePanel";
import { WorkspaceSettingsPanel } from "../settings/WorkspaceSettingsPanel";
import { PreviewBundlesPanel } from "../settings/PreviewBundlesPanel";
import { ProjectGovernanceSettingsPanel } from "./ProjectGovernanceSettingsPanel";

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
  } = model.application;
  const selectedProject = model.project.selectedProject;
  const targetRefOptions = model.project.targetRefOptions;
  return <SettingsWorkspace t={t} section={section}>
    {section === "resources" && <div className="settings-pane">{selectedProject
      ? <ProjectResources key={selectedProject.id} projectId={selectedProject.id} locale={locale} />
      : <p>{locale==="zh-CN" ? "请先选择项目。" : "Choose a project first."}</p>}</div>}
    {section === "general" && <div className="settings-pane settings-pane--general">
      <SettingsGroup title={t.language}><div className="settings-preference-row"><div className="settings-segmented" role="group" aria-label={t.language}><button type="button" className={locale === "zh-CN" ? "active" : ""} onClick={() => setLocale("zh-CN")}>{t.languageZh}</button><button type="button" className={locale === "en-US" ? "active" : ""} onClick={() => setLocale("en-US")}>{t.languageEn}</button></div></div></SettingsGroup>
      {isDesktopShellAvailable() && <VoiceSettingsPanel t={t} />}
      {selectedProject && <ProjectGovernanceSettingsPanel key={selectedProject.id} projectId={selectedProject.id} t={t} />}
    </div>}
    {section === "appearance" && <div className="settings-pane settings-pane--appearance"><AppearanceSettingsPanel theme={theme} setTheme={setTheme} settings={appearanceSettings} locale={locale} projectId={selectedProject?.id} /></div>}
    {section === "agents" && <div className="settings-pane settings-pane--agents"><AgentSettingsContent model={model} agentActions={agentActions} initialAdapter={agentSettingsTarget} projectId={selectedProject?.id} onOpenRuntimeSettings={() => onSectionChange("runtime")} /></div>}
    {section === "workspace" && selectedProject && <WorkspaceSettingsPanel previewEnabled={previewEnabled} bundleRevision={settingsBundleRevision} key={selectedProject.id} projectId={selectedProject.id} targetRefs={targetRefOptions} serviceRevision={serviceAssistantRevision} onServiceChange={lifecycleActions.refreshPreviewRuntime} t={t} />}
    {previewEnabled && <div hidden={section !== "preview"}><PreviewBundlesPanel active={section === "preview"} t={t} nodeVersion={runtime?.node.version} onOpenRuntime={() => onSectionChange("runtime")} onBundlesChange={() => setSettingsBundleRevision(value => value + 1)} /></div>}
    {section === "runtime" && <div className="settings-pane settings-pane--runtime"><NodeRuntimePanel historical={model.application.runtimeHistorical} runtime={runtime} refreshing={runtimeRefreshing} busy={runtimeBusy} error={runtimeSettingsError} onRefresh={() => void projectActions.refreshNodeRuntime()} onSelect={(command) => void projectActions.changeNodeRuntime(command)} onChoose={() => void projectActions.pickNodeRuntime()} t={t} /></div>}
    {section === "about" && <AboutSettingsPanel t={t} locale={locale} />}
  </SettingsWorkspace>;
}
