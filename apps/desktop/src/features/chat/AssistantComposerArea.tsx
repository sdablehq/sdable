import { InputBlocks } from "./InputBlocks";
import { useEffect, type MutableRefObject, type ReactNode, type RefObject } from "react";
import type { AssistantRuntime } from "@assistant-ui/react";
import type { AgentInitializationState, AgentModelDiscovery, AgentModelOption, AgentPermissionMode } from "../../types/session";
import type { AgentModelSelectionValue, AgentSelectionOption } from "../../components/agent/AgentModelSelection";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { locales, type Locale } from "../../i18n/locales";
import { AgentInteractionView } from "./AgentInteraction";
import { AssistantComposer } from "./AssistantComposer";
import type { useAgentInteractions } from "./useAgentInteractions";

type ComposerAreaProps = {
  runtime: AssistantRuntime;
  projectId: string;
  composerKey: string;
  composerIdentity: string;
  sessionId?: string | undefined;
  locale: Locale;
  interactions: ReturnType<typeof useAgentInteractions>;
  subagentTitles: Record<string, string>;
  pendingModal: boolean;
  pendingInteraction: boolean;
  admitting: boolean;
  restoringQueue: boolean;
  modelSelectionEnabled: boolean;
  modelError: string | null;
  retryModelsLabel?: string | undefined;
  onRetryModels?: (() => void) | undefined;
  composerNotice?: ReactNode;
  queueSurface?: ReactNode;
  inputAreaRef: RefObject<HTMLDivElement | null>;
  inputPlaceholder: string;
  sendLabel: string;
  stopLabel: string;
  attachmentLabel: string;
  removeAttachmentLabel: string;
  attachmentsEnabled: boolean;
  imageOrderRef?: MutableRefObject<string[]> | undefined;
  agentLabel: string;
  agents: AgentSelectionOption[];
  agent: string;
  agentBound: boolean;
  modelLabel: string;
  modelWarning?: string | null | undefined;
  models?: AgentModelOption[] | undefined;
  initializationState?: AgentInitializationState | undefined;
  modelDiscovery?: AgentModelDiscovery | undefined;
  modelOnDemand?: boolean | undefined;
  onModelMenuOpen?: (() => void) | undefined;
  onModelChoose?: ((model: string) => void) | undefined;
  configureAgentLabel?: string | undefined;
  onConfigureAgent?: (() => void) | undefined;
  connectionRequired: boolean;
  activeInputSelection: AgentModelSelectionValue;
  modelReadOnly?: boolean | undefined;
  permissionModes: readonly AgentPermissionMode[];
  permissionMode: AgentPermissionMode | null;
  permissionModeLabel: string;
  requestApprovalLabel: string;
  approveForMeLabel: string;
  fullAccessLabel: string;
  speedLabel: string;
  standardSpeedLabel: string;
  fastSpeedLabel: string;
  reasoningEffortLabel: string;
  isRunning: boolean;
  sendReady: boolean;
  onDraftRevision: (value: string) => void;
  onSendSubmit: () => boolean;
  onStop: () => void;
  onAgentChange: (agent: string) => void;
  onSelectionChange: (selection: AgentModelSelectionValue) => void;
  onPermissionModeChange: (mode: AgentPermissionMode) => void;
};

export function AssistantComposerArea(props: ComposerAreaProps) {
  const { projectId, composerKey, sessionId, runtime, locale } = props;
  const owner = useWorkspaceOwner();
  const draft = useWorkspaceValue(projectId, state => state.composerDrafts[composerKey] ?? "");
  const blocks = useWorkspaceValue(projectId, state => sessionId ? state.composerBlocks[composerKey] : undefined);
  const writeDraft = (value: string) => owner.editComposerDrafts(projectId, current => ({ ...current, [composerKey]: value }));
  const copy = locales[locale];

  useEffect(() => {
    const composer = runtime.thread.composer;
    if (composer.getState().text !== draft) composer.setText(draft);
  }, [draft, runtime]);

  return (
    <div className="assistant-thread__input-area" ref={props.inputAreaRef}>
      {props.modelError && <div className="assistant-thread__model-error"><ErrorProjection error={props.modelError} locale={locale} compact />{props.onRetryModels && props.retryModelsLabel && <ActionButton purpose="assist" onClick={props.onRetryModels}>{props.retryModelsLabel}</ActionButton>}</div>}
      {props.composerNotice}
      {props.queueSurface}

      <div className="assistant-input-stack" data-expanded={props.pendingInteraction}>
        {props.pendingInteraction && <div className="assistant-input-stack__extension">
          <AgentInteractionView reader={props.interactions} locale={locale} surface="composer" includeBlockers sessionId={sessionId} subagentTitles={props.subagentTitles} />
        </div>}
        <div className="assistant-input-stack__composer">
          {props.modelSelectionEnabled && <AssistantComposer locale={locale} locked={props.restoringQueue || props.pendingModal}
            initializationState={props.initializationState} modelDiscovery={props.modelDiscovery}
            modelLoadingLabel={props.initializationState ? copy.agentInitializing(props.agents.find(value => value.id === props.agent)?.name ?? props.agent) : copy.agentCatalogLoading}
            modelAuthenticationLabel={copy.agentConnectionStateNeedsLogin}
            modelFailureLabel={props.initializationState ? copy.agentInitializationFailed : copy.agentCatalogFailed}
            retryModelsLabel={props.retryModelsLabel} onRetryModels={props.onRetryModels}
            inputLabel={copy.agentMessageInput} inputPlaceholder={props.inputPlaceholder} sendLabel={props.sendLabel} stopLabel={props.stopLabel}
            attachmentLabel={props.attachmentLabel} removeAttachmentLabel={props.removeAttachmentLabel}
            attachmentsEnabled={props.attachmentsEnabled} imageOrderRef={props.imageOrderRef} agentLabel={props.agentLabel} agents={props.agents}
            agent={props.agent} agentBound={props.agentBound} modelLabel={props.modelLabel}
            modelWarning={props.modelWarning} models={props.models} model={props.activeInputSelection.model}
            modelOnDemand={props.modelOnDemand} modelReadOnly={props.modelReadOnly} onModelMenuOpen={props.onModelMenuOpen} onModelChoose={props.onModelChoose}
            reasoningEffort={props.activeInputSelection.reasoningEffort ?? ""} reasoningEffortLabel={props.reasoningEffortLabel}
            serviceTier={props.activeInputSelection.serviceTier} speedLabel={props.speedLabel}
            standardSpeedLabel={props.standardSpeedLabel} fastSpeedLabel={props.fastSpeedLabel}
            permissionModes={props.permissionModes} permissionMode={props.permissionMode}
            permissionModeLabel={props.permissionModeLabel} requestApprovalLabel={props.requestApprovalLabel}
            approveForMeLabel={props.approveForMeLabel} fullAccessLabel={props.fullAccessLabel}
            disabled={props.admitting || !props.sendReady}
            connectionRequired={props.connectionRequired} configureAgentLabel={props.configureAgentLabel}
            onConfigureAgent={props.onConfigureAgent} onStop={props.onStop} sending={props.isRunning}
            inputBlocks={blocks?.length ? <InputBlocks locale={locale} blocks={blocks}
              remove={index => owner.editComposerBlocks(projectId, composerKey, current => current.filter((_, i) => i !== index))} /> : null}
            draftText={draft} onDraftTextChange={(value) => { props.onDraftRevision(value); writeDraft(value); }}
            onSubmit={props.onSendSubmit} onAgentChange={props.onAgentChange}
            onSelectionChange={props.onSelectionChange} onPermissionModeChange={props.onPermissionModeChange} />}
        </div>
      </div>
    </div>
  );
}
