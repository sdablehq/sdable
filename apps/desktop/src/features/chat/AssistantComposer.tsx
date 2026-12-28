import { ActionButton } from "../../components/ui/ActionButton";
import { ComposerPrimitive, useAui, useAuiState } from "@assistant-ui/react";
import { useEffect, useRef, useState, type MutableRefObject } from "react";
import { AddIcon, ArrowUpIcon } from "../../components/ui/icons";
import { AgentIcon } from "../../components/agent/AgentIcon";
import { AgentModelSelection, AgentSelection, type AgentModelSelectionValue, type AgentSelectionOption, resolveAgentModelSelection } from "../../components/agent/AgentModelSelection";
import { AgentPermissionSelection } from "../../components/agent/AgentPermissionSelection";
import "./assistantComposer.scss";
import { isDesktopShellAvailable } from "../../lib/desktop";
import type { Locale } from "../../i18n/locales";
import { VoiceInput } from "./VoiceInput";
import { useSessionViewActive } from "./ChatWorkspace";
import { ComposerInputBlocks, type ComposerCaret, type MarkerAttachment } from "./ComposerInputBlocks";
import { composerImageOffsets, composerMarkers, insertImageMarkers, markerInsertionOrdinal, normalizeImageMarkers, removeImageMarker } from "./composerInputSequence";
import type { AgentInitializationState, AgentModelDiscovery, AgentModelOption, AgentPermissionMode } from "../../types/session";
import { agentModelAdmission } from "../../components/agent/agentSendAdmission";

type AssistantComposerProps = {
  inputBlocks?: import("react").ReactNode;
  locale: Locale;
  inputLabel: string;
  inputPlaceholder: string;
  sendLabel: string;
  stopLabel: string;
  attachmentLabel: string;
  removeAttachmentLabel: string;
  attachmentsEnabled: boolean;
  agentLabel: string;
  agents: AgentSelectionOption[];
  agent: string;
  agentBound: boolean;
  modelLabel: string;
  modelWarning?: string | null | undefined;
  initializationState?: AgentInitializationState | undefined;
  modelDiscovery?: AgentModelDiscovery | undefined;
  modelLoadingLabel?: string;
  modelAuthenticationLabel?: string | undefined;
  modelFailureLabel?: string;
  retryModelsLabel?: string | undefined;
  onRetryModels?: (() => void) | undefined;
  models: AgentModelOption[] | undefined;
  modelOnDemand?: boolean | undefined;
  modelReadOnly?: boolean | undefined;
  onModelMenuOpen?: (() => void) | undefined;
  onModelChoose?: ((model: string) => void) | undefined;
  model: string;
  reasoningEffort: string;
  reasoningEffortLabel: string;
  serviceTier?: string | null;
  speedLabel: string;
  standardSpeedLabel: string;
  fastSpeedLabel: string;
  permissionMode: AgentPermissionMode | null;
  permissionModes?: readonly AgentPermissionMode[];
  permissionModeLabel: string;
  requestApprovalLabel: string;
  approveForMeLabel: string;
  fullAccessLabel: string;
  disabled: boolean;
  connectionRequired?: boolean;
  configureAgentLabel?: string | undefined;
  onConfigureAgent?: (() => void) | undefined;
  locked?: boolean;
  sending: boolean;
  onStop?: () => void;
  draftText: string;
  onDraftTextChange: (value: string) => void;
  onSubmit?: () => boolean;
  onAgentChange: (agent: string) => void;
  onSelectionChange: (selection: AgentModelSelectionValue) => void;
  onPermissionModeChange: (mode: AgentPermissionMode) => void;
  imageOrderRef?: MutableRefObject<string[]> | undefined;
};

export function AssistantComposer({ locale, inputBlocks, locked = false, modelReadOnly = false, inputLabel, inputPlaceholder, sendLabel, stopLabel, attachmentLabel, removeAttachmentLabel, attachmentsEnabled, agentLabel, agents, agent, agentBound, modelLabel, modelWarning, initializationState, modelDiscovery, modelLoadingLabel, modelFailureLabel, modelAuthenticationLabel, retryModelsLabel, onRetryModels, models, modelOnDemand, onModelMenuOpen, onModelChoose, model, reasoningEffort, reasoningEffortLabel, serviceTier = null, speedLabel, standardSpeedLabel, fastSpeedLabel, permissionModes = [], permissionMode, permissionModeLabel, requestApprovalLabel, approveForMeLabel, fullAccessLabel, disabled, connectionRequired = false, configureAgentLabel, onConfigureAgent, sending, onStop, draftText, onDraftTextChange, onSubmit, onAgentChange, onSelectionChange, onPermissionModeChange, imageOrderRef }: AssistantComposerProps) {
  const aui = useAui();
  const active = useSessionViewActive();
  const [dictating, setDictating] = useState(false);
  const insertText = useRef<((text: string) => void) | null>(null);
  const attachments = useAuiState(state => state.composer.attachments);
  const canSend = useAuiState(state => state.composer.canSend);
  const hasAttachments = attachments.length > 0;
  const hasInput = draftText.trim().length > 0 || hasAttachments || !!inputBlocks;
  const ready = canSend || (!!inputBlocks && !draftText.trim() && !hasAttachments);
  const modelReady = (modelOnDemand && Boolean(model)) || resolveAgentModelSelection(models, model, reasoningEffort, serviceTier).modelReady;
  const selectionDisabled = disabled || (!modelOnDemand && !modelReady);
  disabled = disabled || !modelReady || !agentModelAdmission(initializationState, modelDiscovery, modelOnDemand) || connectionRequired || permissionMode === null || !permissionModes.includes(permissionMode);
  const draftRef = useRef(draftText);
  draftRef.current = draftText;
  const caret = useRef<ComposerCaret>({ blockIndex: 0, localOffset: 0, touched: false });
  const focusRequest = useRef<number | null>(null);
  const pendingCaret = useRef<number | null>(null);
  const attachmentIds = attachments.map(attachment => attachment.id);
  const attachmentKey = attachmentIds.join("\n");
  const [markerIds, setMarkerIds] = useState<string[]>([]);
  const markerIdsRef = useRef(markerIds);
  markerIdsRef.current = markerIds;
  if (imageOrderRef) imageOrderRef.current = markerIds;
  const previousAttachments = useRef<string[]>([]);
  const markerAttachments: MarkerAttachment[] = markerIds.flatMap(id => {
    const index = attachmentIds.indexOf(id);
    return index >= 0 ? [{ attachment: attachments[index]!, index }] : [];
  });
  const caretContentOffset = () => {
    const blocks = draftRef.current.split("￼");
    const current = caret.current;
    if (!current.touched) return blocks.reduce((total, block) => total + block.length, 0);
    return blocks.slice(0, current.blockIndex).reduce((total, block) => total + block.length, 0) + current.localOffset;
  };
  const submit = () => {
    if (dictating || locked || disabled || !ready) return;
    const normalized = normalizeImageMarkers(draftRef.current, attachments.length);
    if (normalized !== draftRef.current) {
      aui.composer.setText(normalized);
      onDraftTextChange(normalized);
    }
    if (onSubmit?.() === false) return;
    aui.composer.send();
  };
  useEffect(() => {
    const added = attachmentIds.filter(id => !previousAttachments.current.includes(id));
    let next = draftRef.current;
    let mapping = markerIdsRef.current;
    const missing = attachmentIds.length - composerMarkers(next);
    if (missing > 0) {
      const offset = pendingCaret.current ?? next.split("\uFFFC").join("").length;
      const ordinal = markerInsertionOrdinal(next, offset);
      next = insertImageMarkers(next, offset, missing);
      const newIds = added.slice(0, missing);
      mapping = newIds.length === missing
        ? [...mapping.slice(0, ordinal), ...newIds, ...mapping.slice(ordinal)]
        : [...mapping, ...attachmentIds.slice(mapping.length)];
      focusRequest.current = offset;
    } else if (added.length && (mapping.length !== attachmentIds.length || !attachmentIds.every(id => mapping.includes(id)))) {
      mapping = [...attachmentIds];
    }
    pendingCaret.current = null;
    previousAttachments.current = attachmentIds;
    markerIdsRef.current = mapping;
    setMarkerIds(mapping);
    if (next !== draftRef.current) onDraftTextChange(next);
  }, [attachmentKey]);
  const removeAttachment = (ordinal: number, focus = false) => {
    const id = markerIdsRef.current[ordinal];
    if (!id) return;
    const arrayIndex = attachmentIds.indexOf(id);
    const markerOffset = composerImageOffsets(draftRef.current)[ordinal] ?? 0;
    const next = removeImageMarker(draftRef.current, ordinal);
    const mapping = markerIdsRef.current.filter((_, index) => index !== ordinal);
    markerIdsRef.current = mapping;
    setMarkerIds(mapping);
    onDraftTextChange(next);
    aui.composer.setText(next);
    if (arrayIndex >= 0) void aui.composer.attachment({ index: arrayIndex }).remove().catch(() => undefined);
    if (focus) focusRequest.current = markerOffset;
  };
  const addFiles = (files: readonly File[]) => {
    pendingCaret.current = caretContentOffset();
    for (const file of files) void aui.composer.addAttachment(file).catch(() => undefined);
  };
  return <form inert={locked} className="assistant-composer" onSubmit={event => { event.preventDefault(); submit(); }}>
    <div className="assistant-composer__agent-clip" aria-hidden="true">
      <AgentIcon agent={agent} className="assistant-composer__agent-watermark" />
    </div>
    <div className="assistant-composer__input-area">
      {inputBlocks}
      <ComposerInputBlocks insertText={insertText} draft={draftText} markerAttachments={markerAttachments} inputLabel={inputLabel}
        inputPlaceholder={inputPlaceholder} removeAttachmentLabel={removeAttachmentLabel}
        caret={caret} focusRequest={focusRequest}
        onDraftChange={(value) => { onDraftTextChange(value); }} onRemoveAttachment={(ordinal) => removeAttachment(ordinal, true)}
        onRemoveMarker={(ordinal) => removeAttachment(ordinal)} onFilesPasted={addFiles} onSubmit={submit} />
    </div>
    <div className="assistant-composer__toolbar" data-dictating={dictating}>
      <div className="assistant-composer__leading">
        {(agentBound || !connectionRequired) && <AgentSelection agents={agents} agent={agent} label={agentLabel} readOnly={sending || agentBound} onChange={onAgentChange} />}
        {!connectionRequired && attachmentsEnabled && <ComposerPrimitive.AddAttachment className="assistant-composer__icon-button" aria-label={attachmentLabel} onClick={() => { pendingCaret.current = caretContentOffset(); }}><AddIcon size={18} aria-hidden="true" /></ComposerPrimitive.AddAttachment>}
      </div>
      <div className="assistant-composer__trailing">
        {connectionRequired ? <ActionButton purpose="manage" type="button" className="assistant-composer__configure" onClick={onConfigureAgent} disabled={!onConfigureAgent}>{configureAgentLabel}</ActionButton> : <>
          <AgentPermissionSelection supportedModes={permissionModes} value={permissionMode} label={permissionModeLabel} requestApprovalLabel={requestApprovalLabel} approveForMeLabel={approveForMeLabel} fullAccessLabel={fullAccessLabel} onChange={onPermissionModeChange} />
        <AgentModelSelection initializationState={initializationState} discovery={modelDiscovery} readOnly={modelReadOnly} loadingLabel={modelLoadingLabel} failureLabel={modelFailureLabel} authenticationLabel={modelAuthenticationLabel} retryLabel={retryModelsLabel} onRetry={onRetryModels} variant="composer" models={models} onDemand={modelOnDemand} onOpen={onModelMenuOpen} onChooseModel={onModelChoose} model={model} reasoningEffort={reasoningEffort} serviceTier={serviceTier} modelLabel={modelLabel} warning={modelWarning} reasoningEffortLabel={reasoningEffortLabel} speedLabel={speedLabel} standardSpeedLabel={standardSpeedLabel} fastSpeedLabel={fastSpeedLabel} disabled={selectionDisabled} onChange={onSelectionChange} />
        </>}
        {active && !locked && isDesktopShellAvailable() && <VoiceInput locale={locale} onActive={setDictating}
          onInsertText={text => insertText.current?.(text)} />}
        {sending && !hasInput ? <button type="button" className="assistant-composer__send assistant-composer__stop" aria-label={stopLabel} onClick={onStop}><span aria-hidden="true" /></button>
          : <button type="submit" className="assistant-composer__send" disabled={dictating || disabled || !ready} aria-label={sendLabel}><ArrowUpIcon size={20} aria-hidden="true" /></button>}
      </div>
    </div>
  </form>;
}
