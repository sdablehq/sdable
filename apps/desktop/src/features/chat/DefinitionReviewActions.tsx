import { useEffect, useRef, useState, type ReactNode } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { ActionButton } from "../../components/ui/ActionButton";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { useDefinitionPlans } from "./DefinitionPlanContext";
import { useDefinitionDraft } from "./useDefinitionState";
import type { DefinitionReview } from "../../lib/definitionReview";
import type { DefinitionConfirmationResponse, DefinitionPlanRecord, DefinitionSaveCommand, DefinitionSaveResult, DefinitionReviewProjection, ProjectPlanAnchorSummary } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import { locales, type Locale } from "../../i18n/locales";
import { definitionReviewContentIdentity, definitionReviewStatus } from "./definitionReviewPresentation";
import { PlanConfirmationCard } from "./PlanConfirmationCard";
import { DefinitionCreationProgress } from "./DefinitionCreationProgress";
import { DefinitionSaveContent } from "./DefinitionSaveContent";
import { definitionSaveObservation } from "./definitionSavePresentation";
import type { DefinitionRecoveryFeedback } from "./useDefinitionRecovery";
import { selectDefinitionSaveResult } from "../projects/definitionSaveSubmission";

function planProjection(record: DefinitionPlanRecord): DefinitionReviewProjection {
  return {
    state: record.versionConfirmed ? "confirmed" : record.reviewReason ? "historical" : "validated",
    reason: record.reviewReason ?? null,
    diagnostics: record.diagnostics ?? [],
    ...(record.qualificationStale === undefined ? {} : { qualificationStale: record.qualificationStale }),
  };
}

export function DefinitionReviewActions({ proposalEventId, review, placement = "positioned", projectPlan, decision,
  projectId, sessionId, commands, actions, results, onOpenChange, creatingChange = false, locale, recoveryFeedback, onResume, onSubmit, revisionDisabled, revisionNotice }: {
  proposalEventId: string; review: DefinitionReview; placement?: "positioned" | "readOnly";
  projectPlan?: DefinitionPlanRecord | undefined;
  decision?: ReactNode;
  projectId: string; sessionId: string; commands: DefinitionSaveCommand[]; actions: ActionExecution[]; results: DefinitionSaveResult[]; onOpenChange: (id: string) => void;
  creatingChange?: boolean;
  revisionDisabled?: boolean; revisionNotice?: ReactNode;
  locale: Locale; recoveryFeedback: DefinitionRecoveryFeedback | null; onResume: (sessionId: string, commandId: string) => Promise<void>;
  onSubmit: (planId: string, proposalEventId: string, fingerprint: string, content: string, approved: boolean, modificationTargetEventId?: string) => Promise<void | DefinitionConfirmationResponse>;
}) {
  const t = locales[locale], zh = locale === "zh-CN";
  const identity = `${projectId}:${sessionId}:${proposalEventId}`;
  const project = useProjectScope(projectId);
  const reader = useDefinitionPlans();
  const liveExecutions = useStore(project.store, state => state.facts.executions);
  const operation = useStore(project.store, state => state.sessions.definitionOperations[`${sessionId}:${proposalEventId}`]);
  const submission = useStore(project.store, state => state.sessions.definitionSaves[proposalEventId]);
  const stale = submission?.stateChanged ?? false;
  const adjustment = useStore(project.store, state => state.sessions.adjustments[identity]);
  const recoveries = useStore(project.store, state => state.sessions.recoveries);
  const retainedDraft = useDefinitionDraft(identity).draft.content;
  const [progressFor, setProgressFor] = useState<string | null>(null);
  const [submitErrorFor, setSubmitErrorFor] = useState<{ proposalEventId: string; error: unknown } | null>(null);
  const progressOpen = progressFor === proposalEventId;
  const submitError = submitErrorFor?.proposalEventId === proposalEventId ? submitErrorFor.error : null;
  const setProgressOpen = (open: boolean) => setProgressFor(open ? proposalEventId : null);
  const submitting = useRef(false);
  useEffect(() => {
    if (stale) setProgressFor(null);
  }, [stale]);
  useEffect(() => {
    setProgressFor(null);
    setSubmitErrorFor(null);
    submitting.current = false;
  }, [proposalEventId]);
  const draftReader = retainedDraft ? <section>
    <p>{zh ? "未发送的修改意见（只读）" : "Unsent revision instructions (read only)"}</p>
    <pre aria-label={t.planConfirmationPlaceholder}>{retainedDraft}</pre>
  </section> : null;
  const retained = submission?.acceptedSave;
  const existing = retained && results.find(result => result.command.commandId === retained.command.commandId);
  const selected = retained && existing ? selectDefinitionSaveResult(retained, existing) : retained;
  const observedCommands = selected ? [...commands.filter(command => command.commandId !== selected.command.commandId), selected.command] : commands;
  const observedResults = selected ? [...results.filter(result => result.command.commandId !== selected.command.commandId), selected] : results;
  const selectedAction = selected?.action;
  const existingAction = selectedAction && actions.find(action => action.id === selectedAction.id);
  const observedActions = selectedAction && (!existingAction || selectedAction.revision > existingAction.revision)
    ? [...actions.filter(action => action.id !== selectedAction.id), selectedAction] : actions;
  const saves = observedCommands.filter(command => command.proposal.eventId === proposalEventId && definitionReviewContentIdentity(command.proposal.review) === definitionReviewContentIdentity(review));
  const creationSubmission = creatingChange ? submission : undefined;
  const creationCommand = creationSubmission
    ? saves.find(command => command.commandId === creationSubmission.commandId) : undefined;
  const creationObservation = creationCommand
    ? definitionSaveObservation(projectId, sessionId, creationCommand, observedActions, observedResults, locale) : null;
  const creationStarted = !!creationSubmission && (creationSubmission.uncertain === true || (operation?.busy ?? false) || !!creationObservation?.result);
  const creationComplete = !!creationObservation?.created && creationObservation.saved;
  const creationPending = progressOpen && !creationSubmission && operation?.error == null && submitError == null;
  const inlineCommands = creationSubmission ? saves.filter(command => command.commandId !== creationSubmission.commandId) : saves;
  const saveContent = inlineCommands.map(command => <DefinitionSaveContent key={command.commandId} projectId={projectId} sessionId={sessionId}
    command={command} actions={observedActions} results={observedResults} locale={locale} feedback={recoveries[sessionId + ":" + command.commandId] ?? recoveryFeedback}
    onResume={onResume} onOpenChange={onOpenChange} creatingChange={creatingChange} />);
  const retainedFeedback = operation?.error != null ? <ErrorProjection error={toAppResponseError(operation.error, t.unknownError)} locale={locale} /> : null;
  if (placement === "readOnly") return <>
    {stale && <p role="status">{zh ? "方案状态已更新，本次未保存" : "The proposal changed. This version was not saved."}</p>}
    {draftReader}{!saves.length && retainedFeedback}{saveContent}
  </>;
  if (!projectPlan?.review || projectPlan.latestProposalEventId !== proposalEventId
    || definitionReviewContentIdentity(projectPlan.review) !== definitionReviewContentIdentity(review)) return <>
    {draftReader}{!saves.length && retainedFeedback}{saveContent}
    <small>{zh ? "此材料未登记或存在身份冲突，只供阅读，不能在此确认。" : "This material is unregistered or has an identity conflict; it is read only."}</small>
  </>;
  const fingerprint = projectPlan.fingerprint;
  const canRequestRevision = !stale && !projectPlan.versionConfirmed && !saves.length && !projectPlan.terminal && !!fingerprint;
  const canConfirm = canRequestRevision && !projectPlan.confirmationInitiative && !projectPlan.reviewReason
    && projectPlan.currentProposalEventId === proposalEventId;
  const confirmationReason = projectPlan && (projectPlan.reviewReason || projectPlan.qualificationStale || projectPlan.versionConfirmed)
    ? definitionReviewStatus(planProjection(projectPlan), locale) : undefined;
  const openInitiative = (planId: string, initiative: NonNullable<ProjectPlanAnchorSummary["initiative"]>) => {
    setProgressOpen(false);
    reader?.openInitiativePlan?.(initiative.initiativeId, { planId, kind: initiative.kind });
  };
  const submit = async (content: string, approved: boolean, exactFingerprint: string) => {
    const redirect = approved ? reader?.captureInitiativeRedirect?.(proposalEventId) : undefined;
    const result = await onSubmit(projectPlan.planId, proposalEventId, exactFingerprint, content, approved,
      approved ? undefined : proposalEventId);
    if (result?.kind === "initiative") {
      setProgressOpen(false);
      redirect?.(result.initiative.initiativeId, { planId: result.planId, kind: result.initiative.kind });
    }
    return result;
  };
  const initiative = canRequestRevision && reader?.openInitiativePlan ? projectPlan.confirmationInitiative : undefined;
  if (initiative) return <>
    {saveContent}{decision}
    <ActionButton purpose="advance" disabled={projectPlan.qualificationStale} onClick={() => openInitiative(projectPlan.planId, initiative)}>
      {zh ? "打开专项" : "Open initiative"}
    </ActionButton>
  </>;
  const startCreation = (exactFingerprint: string) => {
    if (submitting.current) { setProgressOpen(true); return; }
    const targetProposalEventId = proposalEventId;
    submitting.current = true;
    setSubmitErrorFor(null);
    setProgressOpen(true);
    void submit(t.planConfirmationApproveMessage, true, exactFingerprint)
      .catch((reason: unknown) => setSubmitErrorFor({ proposalEventId: targetProposalEventId, error: reason }))
      .finally(() => { submitting.current = false; });
  };
  if (creatingChange) {
    const creationFailed = operation?.error != null || submitError != null;
    const showCreate = canRequestRevision || creationStarted || creationFailed;
    const openCreated = () => {
      const created = creationObservation?.created;
      if (created) onOpenChange(created.id);
    };
    return <>
      {stale && <p role="status">{zh ? "方案状态已更新，本次未保存" : "The proposal changed. This version was not saved."}</p>}
      {saveContent}
      {!creationStarted && decision}
      {showCreate && <ActionButton purpose="advance" aria-busy={(creationStarted && !creationComplete) || undefined}
        disabled={!creationStarted && !creationComplete && !canConfirm}
        aria-describedby={!creationStarted && confirmationReason ? `${identity}:reason` : undefined}
        title={!creationStarted ? confirmationReason : undefined}
        onClick={() => {
          if (creationComplete) { openCreated(); return; }
          if (creationStarted) { setProgressOpen(true); return; }
          if (fingerprint && canConfirm) startCreation(fingerprint);
        }}>
        {creationComplete ? (zh ? "打开 Change" : "Open Change")
          : creationStarted ? (zh ? "创建中" : "Creating")
          : zh ? "确认并创建" : "Confirm and create"}
      </ActionButton>}
      {showCreate && !creationStarted && confirmationReason && <span id={`${identity}:reason`} className="sr-only">{confirmationReason}</span>}
      {progressOpen && <DefinitionCreationProgress sessionId={sessionId} locale={locale}
        observation={creationObservation} submission={creationSubmission}
        liveExecution={creationSubmission
          ? liveExecutions.find(action => action.projectId === projectId && action.sourceCommandId === creationSubmission.commandId)
          : undefined}
        busy={creationPending || (operation?.busy ?? false)}
        operationError={operation?.error ?? submitError} feedback={recoveryFeedback} onResume={onResume} onClose={() => setProgressOpen(false)} />}
    </>;
  }
  return <>
    {stale && <p role="status">{zh ? "方案状态已更新，本次未保存" : "The proposal changed. This version was not saved."}</p>}
    {!canRequestRevision && <>{draftReader}{!saves.length && retainedFeedback}</>}
    {saveContent}
    {decision}
    {canRequestRevision && <PlanConfirmationCard key={identity} identity={identity} locale={locale} pending={operation?.busy ?? false} submissionError={operation?.error}
      approveLabel={creatingChange ? (zh ? "确认并创建" : "Confirm and create") : t.planConfirmationApprove}
      revisionDisabled={revisionDisabled} revisionNotice={<>
        {adjustment && !operation?.busy && <p role="status">{zh
          ? "调整的接纳结果尚未确认；已保留原稿与提交身份，请重试核对。"
          : "Adjustment admission is unknown; the draft and original request identity are retained. Retry to reconcile."}</p>}
        {revisionNotice}
      </>} allowApproval={canConfirm} revisionOnly={!canConfirm} onSubmit={(content, approved) => submit(content, approved, fingerprint)} />}
  </>;
}
