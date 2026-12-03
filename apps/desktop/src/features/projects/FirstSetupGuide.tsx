import { WorkspacePreparationPanel } from "../settings/WorkspacePreparationPanel";
import { useCallback, useEffect, useState, type ComponentProps } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { listProjectServices } from "../../lib/desktop";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { AgentConfiguration, AgentModelOption, AgentProbe } from "../../types/session";
import type { Project } from "../../types/project";
import { AgentConnectionsPanel } from "../settings/AgentConnectionsPanel";
import { NodeRuntimePanel } from "../settings/NodeRuntimePanel";
import { useApplicationConfiguration } from "../settings/useApplicationConfiguration";
import { PreviewRuntimePanel } from "../settings/PreviewRuntimePanel";
import { agentConnectionUsable, findConnectionLayers } from "../../components/agent/agentConnection";
import { setupGuideNodeReady, setupGuideReadyAgentIds } from "./setupGuide";

type AgentPanelProps = Omit<ComponentProps<typeof AgentConnectionsPanel>, "variant" | "t">;

type Props = {
  project: Project;
  step: number;
  saving: boolean;
  runtime: OpenSpecRuntimeStatus | null;
  runtimeRefreshing: boolean;
  runtimeBusy: boolean;
  runtimeError: string | ApplicationCommandError | null;
  agentProbes: AgentProbe[];
  agentConfiguration: AgentConfiguration | null;
  agentModels: Record<string, AgentModelOption[]>;
  agentPanelProps: AgentPanelProps;
  targetRefs: string[];
  t: Translation;
  onStepChange: (step: number) => void;
  onRefreshNode: () => void;
  onSelectNode: (command: string | null) => void;
  onChooseNode: () => void;
  onEnsureOpenSpec: () => Promise<boolean>;
  onBackToProjects: () => void;
  onFinish: () => Promise<void>;
  onServiceChange: () => void;
};

export function FirstSetupGuide({ project, step: requestedStep, saving, runtime, runtimeRefreshing, runtimeBusy, runtimeError, agentProbes, agentConfiguration, agentModels, agentPanelProps, targetRefs, t, onStepChange, onRefreshNode, onSelectNode, onChooseNode, onEnsureOpenSpec, onBackToProjects, onFinish, onServiceChange }: Props) {
  const { configuration } = useApplicationConfiguration(t.unknownError);
  const previewEnabled = configuration?.previewEnabled === true;
  const step = !previewEnabled && requestedStep === 3 ? 4 : requestedStep;
  const [workspaceReady, setWorkspaceReady] = useState(false);
  const [workspaceCommand, setWorkspaceCommand] = useState("");
  const updateWorkspaceReady = useCallback((ready: boolean, command: string) => { setWorkspaceReady(ready); setWorkspaceCommand(command); }, []);
  const [serviceDeferred, setServiceDeferred] = useState(false);
  const [serviceCount, setServiceCount] = useState(0);
  const [serviceError, setServiceError] = useState<ApplicationCommandError | null>(null);
  const [advancingNode, setAdvancingNode] = useState(false);
  const readyAgentIds = setupGuideReadyAgentIds(agentProbes, agentConfiguration, agentModels)
    .filter((adapter) => agentConnectionUsable(findConnectionLayers(agentPanelProps.connectionLayers, adapter)));
  const agentReady = readyAgentIds.length > 0;
  const nodeReady = setupGuideNodeReady(runtime);
  const steps = [t.setupGuideNodeStep, t.setupGuideAgentsStep, t.workspacePreparationTitle, t.setupGuideServicesStep, t.setupGuideReadyStep]
    .map((label, index) => ({ label, index })).filter(({ index }) => previewEnabled || index !== 3);
  const position = steps.findIndex(({ index }) => index === step);

  async function refreshServices() {
    setServiceError(null);
    try {
      setServiceCount((await listProjectServices(project.id)).length);
    } catch (reason: unknown) {
      setServiceCount(0);
      setServiceError(toAppResponseError(reason, t.unknownError));
    }
  }

  useEffect(() => { if (previewEnabled) void refreshServices(); }, [project.id, previewEnabled]);

  async function continueFromNode() {
    if (!nodeReady) return;
    setAdvancingNode(true);
    try {
      if (await onEnsureOpenSpec()) onStepChange(1);
    } finally {
      setAdvancingNode(false);
    }
  }

  return <div className="setup-guide" role="dialog" aria-modal="true" aria-labelledby="setup-guide-title">
    <header className="setup-guide__header"><div><p className="eyebrow">{t.firstGuide}</p><h1 id="setup-guide-title">{t.setupGuideTitle}</h1><p>{project.name}</p></div><ActionButton purpose="assist" onClick={onBackToProjects}>{t.backToProjects}</ActionButton></header>
    <div className="setup-guide__body">
      <nav className="setup-guide__steps" aria-label={t.setupGuideProgress(position + 1, steps.length)}>{steps.map(({ label, index }, ordinal) => <div className={index === step ? "active" : index < step ? "complete" : ""} key={label}><span>{index < step ? "✓" : ordinal + 1}</span><strong>{label}</strong></div>)}</nav>
      <main className="setup-guide__content">
        {step === 0 && <NodeRuntimePanel showOpenSpec={false} runtime={runtime} refreshing={runtimeRefreshing} busy={runtimeBusy} error={runtimeError} onRefresh={onRefreshNode} onSelect={onSelectNode} onChoose={onChooseNode} t={t} />}
        {step === 1 && <AgentConnectionsPanel {...agentPanelProps} variant="guide" t={t} />}
        {step === 2 && <WorkspacePreparationPanel key={project.id} projectId={project.id} t={t} onReadyChange={updateWorkspaceReady} />}
        {step === 3 && <><PreviewRuntimePanel projectId={project.id} targetRefs={targetRefs} onChange={async () => { setServiceDeferred(false); await refreshServices(); onServiceChange(); }} t={t} /><ErrorProjection error={serviceError} fallback={t.unknownError} title={t.errorTitle} />{serviceCount === 0 && <div className="setup-guide__defer"><p>{t.setupGuideServiceOptional}</p><ActionButton purpose="assist" onClick={() => { setServiceDeferred(true); onStepChange(4); }}>{t.setupGuideServiceLater}</ActionButton></div>}</>}
        {step === 4 && <section className="setup-guide-summary"><h2>{t.setupGuideReadyTitle}</h2><div><strong>{t.setupGuideNodeStep}</strong><span className="ready">✓ {runtime?.node.version}</span><code>{runtime?.node.command}</code></div><div><strong>{t.setupGuideAgentsStep}</strong><span className="ready">✓ {readyAgentIds.join(", ")}</span></div><div><strong>{t.workspacePreparationTitle}</strong><span>{workspaceCommand ? t.workspacePreparationSaved : t.workspacePreparationSkip}</span>{workspaceCommand && <code>{workspaceCommand}</code>}</div>{previewEnabled && <div><strong>{t.setupGuideServicesStep}</strong><span className={serviceCount > 0 ? "ready" : "deferred"}>{serviceCount > 0 ? t.setupGuideServicesConfigured(serviceCount) : t.setupGuideServicesDeferred}</span></div>}{previewEnabled && serviceDeferred && <p className="muted">{t.setupGuideServiceOptional}</p>}</section>}
      </main>
    </div>
    <ActionGroup as="footer" className="setup-guide__footer"
      secondary={<ActionButton purpose="assist" onClick={() => onStepChange(steps[Math.max(0, position - 1)]?.index ?? 0)} disabled={step === 0 || saving}>{t.back}</ActionButton>}
      primary={step === 0 ? <ActionButton purpose="advance" onClick={() => void continueFromNode()} busy={advancingNode} busyLabel={t.runtimeChecking} disabled={!nodeReady}>{t.nextGuide}</ActionButton>
        : step === 1 ? <ActionButton purpose="advance" onClick={() => onStepChange(2)} disabled={!agentReady}>{t.nextGuide}</ActionButton>
        : step === 2 ? <ActionButton purpose="advance" onClick={() => onStepChange(previewEnabled ? 3 : 4)} disabled={!workspaceReady}>{t.nextGuide}</ActionButton>
        : step === 3 && serviceCount > 0 ? <ActionButton purpose="advance" onClick={() => onStepChange(4)}>{t.nextGuide}</ActionButton>
        : step === 4 ? <ActionButton purpose="advance" onClick={() => void onFinish()} busy={saving} busyLabel={t.savingGuide}>{t.enterProject}</ActionButton>
        : null} />
  </div>;
}
