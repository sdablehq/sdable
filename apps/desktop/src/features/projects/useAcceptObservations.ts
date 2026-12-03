import { useCallback, useEffect, useMemo, useState } from "react";
import { useStore } from "zustand";
import { getAcceptProgress } from "../../lib/desktop";
import { listen } from "../../lib/events";
import { reportError } from "../../lib/errorReporting";
import { useProjectScope } from "../../state/project/useProjectStore";
import { publishAcceptObservation, type ProjectStore } from "../../state/project/projectStore";
import type { ActionExecution } from "../../types/action";
import { publishScopedExecutions } from "../../state/project/projectStore";
import type { AcceptObservation } from "../../types/acceptObservation";
import type { AcceptTarget } from "./AcceptInteraction";
import { executeAcceptClosureForce, type AcceptPendingCommand } from "./acceptExecution";
import { acceptObservationKey, acceptObservationNeedsRead } from "./acceptObservation";
import { closeAction, presentAction } from "../actions/actionPresentation";

const heldRequests = new Map<string, { scope: ProjectStore; release: () => void; command: AcceptPendingCommand }>();
const requestKey = (projectId: string, commandId: string) => JSON.stringify([projectId, commandId]);

export function useAcceptObservations(projectId: string | null, desktop: boolean) {
  const projectScope = useProjectScope(projectId);
  const observations = useStore(projectScope.store, data => data.acceptObservations);
  const [state, setState] = useState<{
    pending: Record<string, AcceptPendingCommand>; requests: Record<string, string>; capturedByScope: Record<string, string>;
  }>(() => ({ pending: Object.fromEntries([...heldRequests.values()].filter(item => item.command.projectId === projectId).map(item => [requestKey(item.command.projectId, item.command.commandId), item.command])), requests: {}, capturedByScope: {} }));
  const settleObservation = useCallback((view: AcceptObservation) => {
    if (!acceptObservationNeedsRead(view)) {
      heldRequests.get(requestKey(view.progress.projectId, view.requestCommandId))?.release();
      heldRequests.delete(requestKey(view.progress.projectId, view.requestCommandId));
    }
    setState(current => {
      const key = JSON.stringify([view.progress.projectId, view.progress.changeId]);
      const pendingKey = requestKey(view.progress.projectId, view.requestCommandId);
      const receiptKey = requestKey(view.progress.projectId, view.progress.commandId);
      const captured = current.capturedByScope[key];
      const requests = captured === view.requestCommandId && current.requests[receiptKey] !== captured
        ? { ...current.requests, [receiptKey]: captured } : current.requests;
      if (requests === current.requests && (acceptObservationNeedsRead(view) || !current.pending[pendingKey])) return current;
      const pending = { ...current.pending };
      if (!acceptObservationNeedsRead(view)) delete pending[pendingKey];
      return { ...current, requests, pending };
    });
  }, []);
  const applyAcceptObservation = useCallback((view: AcceptObservation, capturedRequest?: string) => {
    if (capturedRequest && view.requestCommandId !== capturedRequest) return;
    const scope = view.progress.projectId === projectScope.projectId ? projectScope : heldRequests.get(requestKey(view.progress.projectId, view.requestCommandId))?.scope;
    if (!scope || scope.projectId !== view.progress.projectId) return;
    const previous = scope.store.getState().acceptObservations[acceptObservationKey(view)];
    if (previous && previous.observationRevision > view.observationRevision) return;
    publishAcceptObservation(scope, view);
    settleObservation(view);
  }, [projectScope, settleObservation]);
  const retainRequest = useCallback((command: AcceptPendingCommand) => {
    if (command.projectId !== projectScope.projectId) return;
    const key = requestKey(command.projectId, command.commandId);
    if (heldRequests.has(key)) return;
    const releaseRequest = projectScope.holdRequest();
    const releaseDemand = projectScope.retainChangeDemand(command.changeId);
    heldRequests.set(key, { scope: projectScope, release: () => { releaseDemand(); releaseRequest(); }, command });
  }, [projectScope]);
  const captureAcceptRequest = useCallback((command: AcceptPendingCommand) => {
    if (command.projectId !== projectScope.projectId) return null;
    const original = [...heldRequests.values()].find(item =>
      item.command.projectId === command.projectId && item.command.changeId === command.changeId);
    if (original) {
      presentAction({ ...original.command, operation: "accept" });
      return null;
    }
    presentAction({ ...command, operation: "accept" });
    retainRequest(command);
    const held = heldRequests.get(requestKey(command.projectId, command.commandId));
    if (held) held.command = command;
    setState(current => ({ ...current, capturedByScope: { ...current.capturedByScope, [JSON.stringify([command.projectId, command.changeId])]: command.commandId } }));
    return (exactAction?: ActionExecution) => {
      if (exactAction) publishScopedExecutions(projectScope, { kind: "action", actionId: exactAction.id }, [exactAction]);
      heldRequests.get(requestKey(command.projectId, command.commandId))?.release();
      heldRequests.delete(requestKey(command.projectId, command.commandId));
      const observed = Object.values(projectScope.store.getState().acceptObservations).some(view =>
        view.progress.changeId === command.changeId && view.requestCommandId === command.commandId);
      if (!observed && !exactAction) closeAction(command.projectId, command.commandId);
    };
  }, [projectScope, retainRequest]);
  const observePendingAccept = useCallback((command: AcceptPendingCommand) => {
    if (command.projectId !== projectScope.projectId) return;
    const known = Object.values(projectScope.store.getState().acceptObservations).find(view => view.progress.changeId === command.changeId && view.requestCommandId === command.commandId);
    if (known && !acceptObservationNeedsRead(known)) return;
    retainRequest(command);
    const key = requestKey(command.projectId, command.commandId);
    const held = heldRequests.get(key);
    if (held) held.command = command;
    setState(current => ({ ...current, pending: { ...current.pending, [key]: command } }));
  }, [projectScope, retainRequest]);
  const refreshPendingAccept = useCallback(async (command: AcceptPendingCommand) => {
    try {
      const view = await getAcceptProgress(command.projectId, command.changeId, command.commandId);
      if (view?.requestCommandId === command.commandId) applyAcceptObservation(view, command.commandId);
    } catch (reason) { reportError(reason); }
  }, [applyAcceptObservation]);
  useEffect(() => {
    for (const held of heldRequests.values()) {
      if (held.command.projectId === projectId) void refreshPendingAccept(held.command);
    }
  }, [projectId, refreshPendingAccept]);
  useEffect(() => {
    if (!desktop) return;
    let active = true; let dispose: (() => void) | undefined;
    void listen<AcceptObservation>("sdable-accept-observation", event => { if (active) applyAcceptObservation(event.payload); })
      .then(value => { if (active) dispose = value; else value(); }).catch(reportError);
    return () => { active = false; dispose?.(); };
  }, [desktop, applyAcceptObservation]);
  useEffect(() => { Object.values(observations).forEach(settleObservation); }, [observations, settleObservation]);
  const acceptObservations = useMemo(() => Object.values(observations), [observations]);
  const acceptedRequestByCommand = useMemo(() => Object.fromEntries(Object.entries(state.requests).flatMap(([key, command]) => {
    const [owner, receipt] = JSON.parse(key) as [string, string];
    return owner === projectId ? [[receipt, command]] : [];
  })), [state.requests, projectId]);
  const pendingAcceptCommands = state.pending;
  const selected = acceptObservations.filter(view => view.requestCommandId === (acceptedRequestByCommand[view.progress.commandId] ?? view.progress.commandId));
  const acceptedResults = Object.fromEntries(selected.map(view => [`${view.progress.projectId}:${view.progress.changeId}`, view.progress]));
  async function forceAcceptRemaining(view: AcceptObservation, target: AcceptTarget, changedMessage: string) {
    if (target.projectId !== view.progress.projectId || target.id !== view.progress.changeId) return;
    await executeAcceptClosureForce(target, view.closingObservation?.remaining ?? [], changedMessage, applyAcceptObservation, observePendingAccept, captureAcceptRequest);
  }
  return { captureAcceptRequest, acceptObservations, acceptedResults, acceptedRequestByCommand, pendingAcceptCommands, applyAcceptProgress: applyAcceptObservation, applyAcceptObservation, observePendingAccept, refreshPendingAccept, forceAcceptRemaining };
}
