import { changeDetailReads } from "../../actions/sharedChangeDetailReads";
import { startupCheckFailure, type StartupCheckPresentation } from "./startupChecks";
import type { CardActionFeedback } from "./cardActionFeedback";
import { reportError } from "../../lib/errorReporting";
import type { BoardChange, ChangeSummary } from "../../types/change";
import { useEffect, useRef, type SetStateAction } from "react";
import type { LifecycleActionScope } from "./lifecycleActionScope";
import { capabilityRetainsPendingOperation, changeStageLabel as lifecycleStageLabel, workspaceRecoveryCanContinue, type ChangeLifecycleOperation } from "./changeLifecycle";
import { admitPreviewCaptureEvidence, approveAndRunChange as runApprovedChange, captureAttemptPreview, deletePreviewCapture, getProjectExecutionReadiness, readStartupRecoveryOperation, recoverStartup, refreshAttemptService, reworkChangeExecution, verifyCandidate } from "../../lib/desktop";
import { getWorkRoundPlayRoute, setWorkRoundPlayback, startWorkRoundPlayback } from "../../lib/workRound";
import type { ChangeRuntimeSummary } from "../../types/projection";
import { recoverChangeExecution } from "../../lib/executionRecovery";
import type { AcceptProgress, AcceptStep, AttemptState, Change, ChangeStage, ExecutionPreflight, Requirement } from "../../types/change";
import { sessionStatusText } from "../../components/agent/agentCatalog";
import type { SessionStatus } from "../../types/session";
import type { EvidenceRecord } from "../../types/evidence";
import type { PreviewCapture } from "../../types/runtime";
import { blockedAction, commandOutcomeIsUnknown, toAppResponseError, isNotAdmitted } from "../../lib/errors";
import { ERROR_CODES } from "../../lib/errorCatalog";
import { useApproveAndRunConfirmation } from "./useApproveAndRunConfirmation";
import { useStore } from "zustand";
import { beginChangeOperation as beginOperation, clearChangeOperation, finishChangeOperation as finishOperation, runProjectTask } from "../../state/project/projectOperations";
import { publishReadiness, updateRegisteredCaptures } from "../../state/project/projectStore";
import { publishServiceReceipt, serviceReadIsCurrent } from "../../state/project/serviceProjection";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import { previewActivityIdentity } from "../../state/project/previewActivity";
import { readAttemptServiceCatalog } from "../../state/project/runtimeReads";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { saveChatRailLayout } from "./sessionRailPresentation";
import { beginActionRequest, closeAction, markActionResultKnown, markActionUnknown, presentActionMaterialChange, readActionRequest, reopenUnknownActionRequest, settleActionRequest } from "../actions/actionPresentation";









export function useProjectEntryLifecycleActions(scope: LifecycleActionScope) {
  const { locale } = scope;
  const { selectedProject, t, changeRuntimeById, acceptProgress, setSelectedChangeId, navigatePage, setSessionActivationError, selectedProjectIdRef, selectedChatSessionIdRef, setChatSurface, setWorkspaceView, selectedChange, selectedAttempt, selectedAttemptService } = scope;
  const projectScope = scope.projectScope;
  const workspace = useWorkspaceOwner();
  const setRegisteredPreviewCaptures = (value: Parameters<typeof updateRegisteredCaptures>[1]) => updateRegisteredCaptures(projectScope, value);
  const approval = useApproveAndRunConfirmation(scope.activeSessionSpace === "changes" ? selectedProject?.id ?? null : null, locale,
    changeId => { setSelectedChangeId(changeId); setWorkspaceView("detail"); });
  const pendingChangeOperations = useStore(projectScope.store, state => state.operations.changes);
  const startupRecoveries = useRef(new Set<string>());
  const executionUnreadyComponents = useStore(projectScope.store, state => {
    const check = selectedChange && state.operations.startupChecks[selectedChange.id];
    return check && check.revision === selectedChange?.revision ? check.value : null;
  });
  function recordStartupCheck(changeId: string, revision: number, value: SetStateAction<StartupCheckPresentation | null>) {
    projectScope.store.setState(state => ({
      operations: { ...state.operations, startupChecks: {
        ...state.operations.startupChecks,
        [changeId]: { revision, value: typeof value === "function" ? value(state.operations.startupChecks[changeId]?.value ?? null) : value },
      } },
    }));
  }
  function presentStartupCheck(change: Pick<ChangeSummary, "id" | "revision">, value: StartupCheckPresentation, feedback?: CardActionFeedback) {
    if (feedback) feedback({ kind: "startup", report: value });
    else recordStartupCheck(change.id, change.revision, value);
  }
  function presentCardFailure(feedback: CardActionFeedback | undefined, reason: unknown) {
    if (feedback && !isNotAdmitted(reason) && !commandOutcomeIsUnknown(reason)) feedback({ kind: "failure", reason });
  }
  function setExecutionUnreadyComponents(value: SetStateAction<StartupCheckPresentation | null>) {
    if (selectedChange) recordStartupCheck(selectedChange.id, selectedChange.revision, value);
  }
  function beginChangeOperation(changeId: string, operation: ChangeLifecycleOperation): boolean {
    return Boolean(selectedProject && selectedProjectIdRef.current === selectedProject.id && beginOperation(projectScope, changeId, operation));
  }
  function finishChangeOperation(changeId: string, operation: ChangeLifecycleOperation) {
    finishOperation(projectScope, changeId, operation);
  }

  useEffect(() => {
    for (const [changeId, operation] of Object.entries(pendingChangeOperations)) {
      if (!operation || operation === "accept" || operation === "approveAndRun") continue;
      if (operation === "resume" && startupRecoveries.current.has(changeId)) continue;
      const decision = changeRuntimeById[changeId]?.capabilities[operation];
      if (decision && !capabilityRetainsPendingOperation(operation, decision)) clearChangeOperation(projectScope, changeId, operation);
    }
  }, [projectScope, changeRuntimeById, pendingChangeOperations]);

  function selectExecutionSession(changeId: string, sessionId: string) {
    const view = workspace.read(projectScope.projectId);
    if (selectedProjectIdRef.current !== projectScope.projectId || view.selectedChangeId !== changeId) return;
    const sessions = { ...view.chatRailSessionOrder, [changeId]: [sessionId, ...(view.chatRailSessionOrder[changeId] ?? []).filter(id => id !== sessionId)] };
    workspace.orderRailSessions(projectScope.projectId, sessions);
    saveChatRailLayout(projectScope.projectId, { changes: view.chatRailChangeOrder, sessions });
    selectedChatSessionIdRef.current = sessionId;
    setChatSurface({ kind: "established", sessionId });
    setWorkspaceView("chat");
  }
  function captureView(changeId: string) {
    const view = workspace.read(projectScope.projectId);
    return () => {
      const current = workspace.read(projectScope.projectId);
      return view.route.view !== "board" && selectedProjectIdRef.current === projectScope.projectId && current.selectedChangeId === changeId
        && current.route === view.route && current.chatSurface === view.chatSurface;
    };
  }
  function captureOperationScope() {
    const initial = workspace.read(projectScope.projectId);
    return () => {
      const current = workspace.read(projectScope.projectId);
      return selectedProjectIdRef.current === projectScope.projectId && current.route === initial.route
        && current.selectedChangeId === initial.selectedChangeId && current.chatSurface === initial.chatSurface;
    };
  }
  function preflightBlockerLabel(blocker: ExecutionPreflight["blockers"][number]): string {
    switch (blocker) {
      case "notFrozen": return t.preflightNotFrozen;
      case "noAttempt": return t.preflightNoAttempt;
      case "worktreeMissing": return t.preflightWorktreeMissing;
      case "destinationAdvanced": return t.preflightDestinationAdvanced;
    }
  }

  function changeStageLabel(stage: ChangeStage): string {
    return lifecycleStageLabel(stage, t);
  }

  function executionStateLabel(state: Change["executionState"]): string {
    switch (state) {
      case "idle": return t.executionIdle;
      case "active": return t.executionActive;
    }
  }

  function attemptStateLabel(state: AttemptState): string {
    switch (state) {
      case "Allocating": return t.attemptAllocating;
      case "Bound": return t.attemptBound;
      case "Failed": return t.attemptFailed;
      case "Retired": return t.attemptRetired;
    }
  }

  function evidenceKindLabel(kind: EvidenceRecord["kind"]): string {
    switch (kind) {
      case "text": return t.evidenceText;
      case "code": return t.evidenceCode;
      case "terminal": return t.evidenceTerminal;
      case "image": return t.evidenceImage;
    }
  }

  function acceptStepLabel(step: AcceptStep): string {
    return t.acceptStepLabel(step);
  }

  function acceptStepStateLabel(state: NonNullable<AcceptProgress["steps"]>[number]["state"]): string {
    return t.acceptStepState(state);
  }

  function humanAcceptStateLabel(): string {
    if (acceptProgress?.failed) return t.acceptFailed;
    if (acceptProgress && !acceptProgress.done) return t.acceptRunning;
    return t.humanAcceptPending;
  }

  const runtimeRead = useRef(0);
  async function refreshExecutionReadiness(changeId?: string) {
    if (!selectedProject) return;
    const changeIds = changeId ? [changeId] : selectedChange?.stage === "Draft" ? [selectedChange.id] : [];
    if (!changeIds.length) return;
    const initial = projectScope.store.getState();
    const revisions = changeIds.map(id => initial.details[id]?.value?.change.revision ?? null);
    const key = JSON.stringify(["readiness", changeIds, revisions]);
    try {
      await runProjectTask(projectScope, key, async () => {
        const readiness = await getProjectExecutionReadiness(projectScope.projectId, changeIds);
        const current = projectScope.store.getState();
        const admitted = Object.fromEntries(Object.entries(readiness).filter(([id]) => {
          const revision = current.details[id]?.value?.change.revision ?? null;
          return revision === revisions[changeIds.indexOf(id)];
        }));
        publishReadiness(projectScope, { ...current.readiness, ...admitted });
      });
      if (selectedProjectIdRef.current === projectScope.projectId) scope.setError(null);
    } catch (reason) {
      if (selectedProjectIdRef.current === projectScope.projectId) scope.setError(toAppResponseError(reason, t.unknownError));
    }
  }

  async function refreshPreviewRuntime() {
    const request = ++runtimeRead.current;
    const projectId = selectedProject?.id ?? null;
    const isCurrent = () => request === runtimeRead.current && selectedProjectIdRef.current === projectId;
    let failure = null;
    try {
      await runProjectTask(projectScope, "previewRefresh", () => projectId ? readAttemptServiceCatalog(projectScope, true) : Promise.resolve());
    } catch (reason) {
      failure = toAppResponseError(reason, t.unknownError);
    }
    if (isCurrent()) scope.setError(failure);
    if (!failure && projectId && isCurrent()) await refreshExecutionReadiness();
  }

  async function refreshSelectedAttemptService() {
    if (!selectedProject || !selectedAttempt || !selectedAttemptService) return;

    const projectId = selectedProject.id;
    const attemptId = selectedAttempt.id;
    const serviceId = selectedAttemptService.serviceId;
    const observedBinding = projectScope.store.getState().facts.attemptServices.find(binding => binding.projectId === projectId && binding.attemptId === attemptId && binding.serviceId === serviceId);
    if (!observedBinding) return;
    const serviceIsCurrent = serviceReadIsCurrent(projectScope, observedBinding.changeId);
    try {
      const binding = await refreshAttemptService(projectId, attemptId, serviceId);
      if (binding.projectId !== projectId || binding.attemptId !== attemptId || binding.serviceId !== serviceId) return;
      if (serviceIsCurrent() && projectScope.store.getState().facts.attemptServices.includes(observedBinding)) {
        publishServiceReceipt(projectScope, observedBinding.changeId, [binding]);
      }
    } catch {  }
  }

  async function captureCurrentPreview() {
    if (!selectedProject || !selectedAttempt || !selectedAttemptService) {
      navigatePage({ space: "settings", section: "workspace" }); return;
    }
    try {
      await runProjectTask(projectScope, `capture:${previewActivityIdentity(selectedAttemptService)}`, async () => {
        await captureAttemptPreview(projectScope.projectId, selectedAttempt.id, selectedAttemptService.serviceId);
      });
    } catch {  }
  }

  async function admitPreviewCapture(capture: PreviewCapture, requirements: Requirement[], summary: string) {
    if (!selectedChange || !selectedAttempt || !requirements.length) return;
    const requirementKeys = requirements.map(requirement => requirement.id);
    const key = JSON.stringify(["admitCapture", selectedChange.id, capture.id, requirementKeys]);
    try {
      await runProjectTask(projectScope, key, async () => {
        await admitPreviewCaptureEvidence(projectScope.projectId, selectedChange.id, requirementKeys, capture.id, summary, locale);
      });
    } catch {  }
  }

  async function verifySelectedCandidate() {
    if (!selectedChange) return;
    try {
      await runProjectTask(projectScope, `verify:${selectedChange.id}`, async () => {
        await verifyCandidate(projectScope.projectId, selectedChange.id, locale);
      });
    } catch {  }
  }

  async function removePreviewCapture(captureId: string) {
    if (!selectedAttempt) return;
    try {
      await runProjectTask(projectScope, `deleteCapture:${selectedAttempt.id}:${captureId}`, async () => {
        await deletePreviewCapture(projectScope.projectId, selectedAttempt.id, captureId);
        setRegisteredPreviewCaptures(current => current.filter(registered => registered.attemptId !== selectedAttempt.id || registered.capture.id !== captureId));
      });
    } catch {  }
  }

  async function continueChangeFor(change: Pick<ChangeSummary, "id" | "projectId" | "revision">, operation: "resume" | "rework", feedback?: CardActionFeedback, playCommandId?: string) {
    if (reopenUnknownActionRequest(change.projectId, change.id, operation)) return;
    if (!selectedProject || change.projectId !== selectedProject.id || !beginChangeOperation(change.id, operation)) {
      const reason = blockedAction(ERROR_CODES.changeStaleRevision, t.unknownError);
      if (feedback) feedback({ kind: "failure", reason }); else reportError(reason);
      return;
    }
    const projectId = selectedProject.id;
    const ownsView = captureView(change.id);
    const stillNeeded = captureOperationScope();
    let commandId: string | null = null;
    let commandReturned = false;
    let actionRequested = false;

    try {
      const basis = await approval.requestRecovery(change, operation);
      if (!basis || !stillNeeded()) return;
      commandId = playCommandId ?? crypto.randomUUID();
      const recovery = basis.kind === "recovery" ? basis : null;
      const rework = operation === "rework";
      if (!rework || recovery) {
        beginActionRequest(projectScope, { projectId, changeId: change.id, commandId, operation });
        actionRequested = true;
      }
      const result = basis.kind === "recovery"
        ? await recoverChangeExecution(projectId, change.id, basis.observation.recovery!.confirmationBasis, locale, commandId)
        : rework
          ? await reworkChangeExecution(projectId, change.id, basis.change.revision, locale, commandId)
          : await startWorkRoundPlayback(projectId, change.id, basis.change.revision, locale, commandId);
      commandReturned = true;
      if ("unready" in result) { settleActionRequest(projectId, commandId); closeAction(projectId, commandId); presentStartupCheck(change, result.unready, feedback); return; }
      if (rework) {
        if (recovery) {
          markActionResultKnown(projectId, commandId);
          void readActionRequest(projectId, commandId).catch(reportError);
        }
        if (ownsView()) setSessionActivationError(null);
        await changeDetailReads.read(projectScope, change.id, null, 0, true);
        return;
      }
      if (!("sessionId" in result)) { settleActionRequest(projectId, commandId); closeAction(projectId, commandId); return; }
      markActionResultKnown(projectId, commandId);
      void readActionRequest(projectId, commandId).catch(reportError);
      publishServiceReceipt(projectScope, change.id, result.services);
      if (ownsView()) setSessionActivationError(null);
      if (ownsView()) selectExecutionSession(change.id, result.sessionId);
    } catch (reason: unknown) {
      if (commandId && !commandReturned && actionRequested && isGitMaterialChange(reason)) {
        await presentActionMaterialChange(projectId, commandId, reason);
        return;
      }
      if (commandId && !commandReturned && !commandOutcomeIsUnknown(reason)) { settleActionRequest(projectId, commandId); closeAction(projectId, commandId); }
      else if (commandId && !commandReturned) { markActionUnknown(projectId, commandId); void readActionRequest(projectId, commandId).catch(reportError); }
      const report = commandReturned ? null : startupCheckFailure(reason, t.unknownError);
      if (report) presentStartupCheck(change, report, feedback);
      else if (!commandReturned) presentCardFailure(feedback, reason);

      if (!feedback && projectScope.hasChangeDemand(change.id)) {
        await changeDetailReads.read(projectScope, change.id, null, 0, true);
      }
    } finally {
      finishChangeOperation(change.id, operation);
    }
  }

  async function resumeChangeFor(change: ChangeSummary, operation: "rework", feedback?: CardActionFeedback) { await continueChangeFor(change, operation, feedback); }

  async function startBoardDraft(change: BoardChange, stillNeeded: () => boolean, feedback: CardActionFeedback, start: (change: BoardChange, feedback: CardActionFeedback) => Promise<void>) {
    const original = await readStartupRecoveryOperation(change.projectId, change.id);
    if (!stillNeeded()) return;
    if (original) await recoverStartupFor(change, feedback, false, original);
    else await start(change, feedback);
  }

  async function playBoardChange(change: BoardChange, playing: boolean, commandId: string, feedback: CardActionFeedback) {
    if (!playing) return setWorkRoundPlayback(change.projectId, change.id, false, commandId);
    if (reopenUnknownActionRequest(change.projectId, change.id, "resume")) return null;
    const stillNeeded = captureOperationScope();
    try {
      const route = await getWorkRoundPlayRoute(change.projectId, change.id);
      if (!stillNeeded()) return null;
      if (route === "recoverStartup") await recoverStartupFor(change, feedback, true);
      else if (route === "resume") await continueChangeFor(change, "resume", feedback, commandId);
      else return await setWorkRoundPlayback(change.projectId, change.id, true, commandId);
      return null;
    } catch (reason) {
      if (stillNeeded()) feedback({ kind: "failure", reason });
      return null;
    }
  }

  async function playRunningChangeFor(change: ChangeSummary, runtime: Pick<ChangeRuntimeSummary, "state" | "capabilities"> | null, playing: boolean, commandId: string, feedback?: CardActionFeedback) {
    if (change.stage !== "Running" || selectedProject?.id !== change.projectId) return null;
    if (!playing) return setWorkRoundPlayback(change.projectId, change.id, false, commandId);
    if (reopenUnknownActionRequest(change.projectId, change.id, "resume")) return null;
    if (runtime?.state.stage === "running" && runtime.state.activity.kind === "recoverableStartup") {
      await recoverStartupFor(change, feedback, true);
      return null;
    }
    if (change.executionState === "idle" || (runtime && workspaceRecoveryCanContinue(runtime.capabilities.resume))) {
      await continueChangeFor(change, "resume", feedback, commandId);
      return null;
    }
    return setWorkRoundPlayback(change.projectId, change.id, true, commandId);
  }

  async function recoverStartupFor(change: Pick<ChangeSummary, "projectId" | "id" | "revision">, feedback?: CardActionFeedback, play = false, known?: Awaited<ReturnType<typeof readStartupRecoveryOperation>>) {
    if (reopenUnknownActionRequest(change.projectId, change.id, "resume")
      || reopenUnknownActionRequest(change.projectId, change.id, "approveAndRun")) return;
    if (!selectedProject || change.projectId !== selectedProject.id || !beginChangeOperation(change.id, "resume")) {
      feedback?.({ kind: "failure", reason: blockedAction(ERROR_CODES.changeStaleRevision, t.unknownError) });
      return;
    }
    startupRecoveries.current.add(change.id);
    const projectId = selectedProject.id;
    const ownsView = captureView(change.id);
    const stillNeeded = captureOperationScope();
    let commandId: string | null = null;
    let commandReturned = false;
    try {
      const original = known ?? await readStartupRecoveryOperation(projectId, change.id);
      if (!stillNeeded()) return;
      if (!original?.sourceCommandId || original.projectId !== projectId || original.changeId !== change.id) {
        throw blockedAction(ERROR_CODES.changeStaleRevision, t.unknownError);
      }
      commandId = original.sourceCommandId;
      beginActionRequest(projectScope, { projectId, changeId: change.id, commandId, operation: "resume",
        previousExecution: { id: original.id, revision: original.revision } });
      const result = await recoverStartup(projectId, change.id, locale, commandId, play);
      commandReturned = true;
      if ("unready" in result) {
        settleActionRequest(projectId, commandId);
        closeAction(projectId, commandId);
        presentStartupCheck(change, result.unready, feedback);
        return;
      }
      markActionResultKnown(projectId, commandId);
      void readActionRequest(projectId, commandId).catch(reportError);
      publishServiceReceipt(projectScope, change.id, result.services);
      if (ownsView()) selectExecutionSession(change.id, result.sessionId);
    } catch (reason) {
      if (commandId && !commandReturned && isGitMaterialChange(reason)) {
        await presentActionMaterialChange(projectId, commandId, reason);
        return;
      }
      if (commandId && !commandReturned) {
        if (commandOutcomeIsUnknown(reason)) {
          markActionUnknown(projectId, commandId);
          void readActionRequest(projectId, commandId).catch(reportError);
        } else {
          settleActionRequest(projectId, commandId);
          closeAction(projectId, commandId);
        }
      }
      const report = startupCheckFailure(reason, t.unknownError);
      if (feedback && report) presentStartupCheck(change, report, feedback);
      else { presentCardFailure(feedback, reason); reportError(reason); }
      if (!feedback && projectScope.hasChangeDemand(change.id)) {
        await changeDetailReads.read(projectScope, change.id, null, 0, true);
      }
    } finally { startupRecoveries.current.delete(change.id); finishChangeOperation(change.id, "resume"); }
  }

  async function approveAndRunChange(change: Pick<ChangeSummary, "projectId" | "id" | "revision">, feedback?: CardActionFeedback) {
    if (reopenUnknownActionRequest(change.projectId, change.id, "approveAndRun")) return;
    if (!selectedProject || change.projectId !== selectedProject.id || !beginChangeOperation(change.id, "approveAndRun")) {
      feedback?.({ kind: "failure", reason: blockedAction(ERROR_CODES.changeStaleRevision, t.unknownError) });
      return;
    }
    const projectId = selectedProject.id;
    const ownsView = captureView(change.id);
    const stillNeeded = captureOperationScope();
    let commandId: string | null = null;
    let commandReturned = false;
    let approvedRevision = change.revision;

    try {
      const basis = await approval.requestApproval(change);
      if (!basis || basis.kind !== "draft" || !stillNeeded()) return;
      approvedRevision = basis.change.revision;
      commandId = crypto.randomUUID();
      beginActionRequest(projectScope, { projectId, changeId: change.id, commandId, operation: "approveAndRun" });
      const result = await runApprovedChange(
        projectId,
        basis.change.id,
        basis.change.revision,
        basis.graph.currentCommit,
        basis.locale,
        commandId,
      );
      commandReturned = true;
      if ("unready" in result) { settleActionRequest(projectId, commandId); closeAction(projectId, commandId); presentStartupCheck({ ...change, revision: approvedRevision }, result.unready, feedback); return; }
      markActionResultKnown(projectId, commandId);
      void readActionRequest(projectId, commandId).catch(reportError);
      publishServiceReceipt(projectScope, basis.change.id, result.services);
      if (ownsView()) selectExecutionSession(change.id, result.sessionId);
    } catch (reason: unknown) {
      if (commandId && !commandReturned && isGitMaterialChange(reason)) {
        await presentActionMaterialChange(projectId, commandId, reason);
        return;
      }
      if (commandId && !commandReturned && !commandOutcomeIsUnknown(reason)) { settleActionRequest(projectId, commandId); closeAction(projectId, commandId); }
      else if (commandId && !commandReturned) { markActionUnknown(projectId, commandId); void readActionRequest(projectId, commandId).catch(reportError); }
      const report = commandReturned ? null : startupCheckFailure(reason, t.unknownError);
      if (report) presentStartupCheck({ ...change, revision: approvedRevision }, report, feedback);
      else if (!commandReturned) presentCardFailure(feedback, reason);

      if (!feedback && projectScope.hasChangeDemand(change.id)) {
        await changeDetailReads.read(projectScope, change.id, null, 0, true);
      }
    } finally {
      finishChangeOperation(change.id, "approveAndRun");
    }
  }

  return { approveAndRunDialog: approval.confirmationDialog, pendingChangeOperations, executionUnreadyComponents, setExecutionUnreadyComponents, beginChangeOperation, finishChangeOperation, selectExecutionSession, preflightBlockerLabel, changeStageLabel, executionStateLabel, attemptStateLabel, sessionStatusLabel: (status: SessionStatus) => sessionStatusText(status, t), evidenceKindLabel, acceptStepLabel, acceptStepStateLabel, humanAcceptStateLabel, refreshExecutionReadiness, refreshPreviewRuntime, refreshSelectedAttemptService, captureCurrentPreview, admitPreviewCapture, verifySelectedCandidate, removePreviewCapture, playRunningChangeFor, playBoardChange, startBoardDraft, resumeChangeFor, recoverStartupFor, approveAndRunChange };
}

export type ProjectEntryLifecycleActions = ReturnType<typeof useProjectEntryLifecycleActions>;
