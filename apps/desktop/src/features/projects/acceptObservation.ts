import { acceptReceiptCommand } from "./acceptancePresentation";
import type { AcceptObservation } from "../../types/acceptObservation";

export const acceptObservationKey = (view: AcceptObservation) => JSON.stringify([view.progress.projectId, view.progress.changeId, view.requestCommandId]);

export function mergeAcceptObservation(previous: Record<string, AcceptObservation>, next: AcceptObservation) {
  const key = acceptObservationKey(next);
  const old = previous[key];
  return old === next || old && old.observationRevision > next.observationRevision ? previous : { ...previous, [key]: next };
}

export function selectAcceptObservation(views: readonly AcceptObservation[], projectId: string, changeId: string, requestCommandId: string) {
  return views.find(view => view.progress.projectId === projectId && view.progress.changeId === changeId && view.requestCommandId === requestCommandId);
}


export function acceptObservationInterrupted(view: AcceptObservation) {
  const action = view.actionExecution;
  return Boolean(action && action.kind === "acceptChange" && action.projectId === view.progress.projectId
    && action.changeId === view.progress.changeId && action.sourceCommandId === view.requestCommandId
    && acceptReceiptCommand(action) === view.progress.commandId
    && (action.status === "failed" || action.status === "cancelled") && action.blocker === "actionExecution.interrupted");
}

export function acceptObservationNeedsRead(view: AcceptObservation) {
  return !view.progress.done && !view.progress.failed && !acceptObservationInterrupted(view)
    && view.closingState !== "awaitingDecision" && view.closingState !== "failed";
}
