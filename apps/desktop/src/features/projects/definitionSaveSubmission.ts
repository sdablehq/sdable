import type { DefinitionConfirmationResponse, DefinitionSaveResult } from "../../types/session";
import { AppResponseError, retainHandlingError, toAppResponseError } from "../../lib/errors";
import type { ProjectStore } from "../../state/project/projectStore";
import { updateSessionData } from "../../state/project/sessionState";

export type DefinitionSaveRequest = { projectId: string; planId: string; proposalEventId: string; fingerprint: string; commandId: string; uncertain: boolean; stateChanged?: boolean; acceptedSave?: DefinitionSaveResult };
type SaveBoundary = {
  read: (projectId: string, commandId: string) => Promise<DefinitionSaveResult | null>;
  confirm: (projectId: string, planId: string, proposalEventId: string, fingerprint: string, commandId: string) => Promise<DefinitionConfirmationResponse>;
};

export function definitionSaveCommandId(request: Pick<DefinitionSaveRequest, "projectId" | "planId" | "proposalEventId" | "fingerprint">) {
  return `definition-save:${request.projectId}:${request.planId}:${request.proposalEventId}:${request.fingerprint}`;
}

export function retainDefinitionSaveResult(project: ProjectStore, save: DefinitionSaveResult) {
  const command = save.command;
  const key = command.proposal.eventId;
  updateSessionData(project, state => {
    const previous = state.definitionSaves[key];
    const acceptedSave = selectDefinitionSaveResult(previous?.acceptedSave, save, true);
    const request = previous?.commandId === command.commandId ? previous : {
      projectId: project.projectId, planId: save.planId ?? "", proposalEventId: command.proposal.eventId,
      fingerprint: command.proposal.fingerprint, commandId: command.commandId, uncertain: false,
    };
    return { ...state, definitionSaves: { ...state.definitionSaves, [key]: { ...request, uncertain: false, acceptedSave } } };
  });
}

export function selectDefinitionSaveResult(previous: DefinitionSaveResult | undefined, next: DefinitionSaveResult, preferNextOnTie = false): DefinitionSaveResult {
  if (!previous || previous.command.commandId !== next.command.commandId
    || previous.command.proposal.eventId !== next.command.proposal.eventId || previous.command.actionExecutionId !== next.command.actionExecutionId) return next;
  if (previous.result?.status === "completed" && previous.result.actionExecutionId === previous.command.actionExecutionId) return previous;
  if (next.result?.status === "completed" && next.result.actionExecutionId === next.command.actionExecutionId) return next;
  const oldRevision = previous.action?.revision ?? -1;
  const newRevision = next.action?.revision ?? -1;
  return newRevision > oldRevision || (preferNextOnTie && newRevision === oldRevision) ? next : previous;
}

export async function submitDefinitionSave(request: DefinitionSaveRequest, boundary: SaveBoundary): Promise<DefinitionConfirmationResponse> {
  if (request.uncertain) {
    const observed = await boundary.read(request.projectId, request.commandId);
    if (observed !== null) { request.uncertain = false; return { kind: "accepted", save: observed }; }
    request.uncertain = false;
  }
  request.uncertain = true;
  try {
    const result = await boundary.confirm(request.projectId, request.planId, request.proposalEventId, request.fingerprint, request.commandId);
    request.uncertain = false;
    return result;
  } catch (reason) {
    let observed: DefinitionSaveResult | null;
    try { observed = await boundary.read(request.projectId, request.commandId); }
    catch (readError) {
      const primary = toAppResponseError(reason, "Confirmation failed");
      const secondary = toAppResponseError(readError, "Confirmation reconciliation failed");
      if (primary instanceof AppResponseError && secondary instanceof AppResponseError) retainHandlingError(primary, secondary);
      throw primary;
    }
    request.uncertain = false;
    if (observed === null) throw reason;
    return { kind: "accepted", save: observed };
  }
}
