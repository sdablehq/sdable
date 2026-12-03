import { acceptChange, recoverAccept, forceAcceptClosure, preflightAccept, getAcceptProgress, listActionExecutions } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import { gitMaterialChangeFromReceipt, isGitMaterialChange, isNotAdmitted } from "../../lib/lifecycleResult";
import { blockedAction, commandOutcomeIsUnknown } from "../../lib/errors";
import { ERROR_CODES } from "../../lib/errorCatalog";
import type { AcceptPreflight, AcceptClosingRemaining } from "../../types/change";
import { acceptObservationNeedsRead } from "./acceptObservation";
import type { AcceptObservation } from "../../types/acceptObservation";
import type { ActionExecution } from "../../types/action";
import type { AcceptTarget } from "./AcceptInteraction";

export type AcceptPendingCommand = { projectId: string; changeId: string; commandId: string; diagnostic: unknown };
export type CaptureAcceptRequest = (command: AcceptPendingCommand) => null | void | ((exactAction?: ActionExecution) => void);

export async function executeQualifiedAccept(target: AcceptTarget, preflight: AcceptPreflight,
  changedMessage: string, preparationId: string | null = null, consume: (observation: AcceptObservation, commandId: string) => void = () => undefined, observePending: (command: AcceptPendingCommand) => void = () => undefined, forceRemaining?: AcceptClosingRemaining[], captureRequest: CaptureAcceptRequest = () => undefined) {
  const { projectId, id, revision } = target;
  if (!preflight.eligible || !preflight.acceptanceBasis
    || forceRemaining?.length && preflight.operation !== "recover"
    || preflight.operation === "accept" && preflight.basisChanges && !preparationId
    || preflight.projectId !== projectId
    || preflight.changeId !== id || preflight.revision !== revision) {
    throw blockedAction(ERROR_CODES.changeStaleRevision, changedMessage);
  }
  const commandId = crypto.randomUUID();
  const releaseRequest = captureRequest({ projectId, changeId: id, commandId, diagnostic: null });
  if (releaseRequest === null) return null;
  const consumeResult = (result: AcceptObservation) => {
    try { consume(result, commandId); }
    catch (renderError) { reportError(renderError); }
  };
  const retainPending = (diagnostic: unknown) => {
    try { observePending({ projectId, changeId: id, commandId, diagnostic }); }
    catch (renderError) { reportError(renderError); }
  };
  let pendingDiagnostic: unknown = null;
  let observation: AcceptObservation;
  try {
    observation = forceRemaining?.length
      ? await forceAcceptClosure(projectId, id, revision, preflight.acceptanceBasis, forceRemaining, commandId)
      : preflight.operation === "recover"
      ? await recoverAccept(projectId, id, revision, preflight.acceptanceBasis, commandId)
      : await acceptChange(projectId, id, revision, preflight.acceptanceBasis, preparationId, commandId);
  } catch (reason: unknown) {
    if (isNotAdmitted(reason)) { releaseRequest?.(); throw reason; }
    let observed: AcceptObservation | null = null;
    try { observed = await getAcceptProgress(projectId, id, commandId); }
    catch (readError) {
      reportError(readError);
      if (isGitMaterialChange(reason)) {
        retainPending(readError);
        return null;
      }
    }
    if (observed?.progress.failed) {
      consumeResult(observed);
      releaseRequest?.();
      if (isGitMaterialChange(reason)) return observed.progress;
      throw reason;
    }
    if (!observed && isGitMaterialChange(reason)) {
      try {
        const actions = await listActionExecutions(projectId, { kind: "command", commandId });
        const action = actions.find(item => item.projectId === projectId && item.changeId === id && item.sourceCommandId === commandId);
        if (action && gitMaterialChangeFromReceipt(action.resultSummary)) {
          releaseRequest?.(action);
          return null;
        }
      } catch (readError) {
        reportError(readError);
        retainPending(readError);
        return null;
      }
    }
    if (observed) {
      observation = observed; pendingDiagnostic = reason;
    } else {
      if (!commandOutcomeIsUnknown(reason)) { releaseRequest?.(); throw reason; }
      retainPending(reason);
      return null;
    }
  }
  consumeResult(observation);
  if (acceptObservationNeedsRead(observation)) retainPending(pendingDiagnostic);
  else releaseRequest?.();
  return observation.progress;
}


export async function executeAcceptClosureForce(target: AcceptTarget, remaining: AcceptClosingRemaining[], changedMessage: string,
  consume: (observation: AcceptObservation, commandId: string) => void,
  observePending: (command: AcceptPendingCommand) => void, captureRequest: CaptureAcceptRequest = () => undefined) {
  if (!remaining.length || remaining.some(item => item.phase === "ownershipUnknown" || !item.instanceId || !item.observationId)) return;
  const preflight = await preflightAccept(target.projectId, target.id, false);
  return executeQualifiedAccept(target, preflight, changedMessage, null, consume, observePending, remaining, captureRequest);
}
