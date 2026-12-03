import { updateDefinitionPresentation } from "../actions/actionPresentation";

type Retained = { source: "form" | "cancelled"; start: () => void; serviceSave?: () => Promise<void> };

const retained = new Map<string, Retained>();
const identity = (projectId: string, commandId: string) => `${projectId}:${commandId}`;

export function retainDraftCreation(projectId: string, commandId: string, request: Retained) {
  retained.set(identity(projectId, commandId), request);
}

export function forgetDraftCreation(projectId: string, commandId: string) {
  retained.delete(identity(projectId, commandId));
}

export function resumeDraftCreation(projectId: string, commandId: string) {
  retained.get(identity(projectId, commandId))?.start();
}

export function retryDraftServiceSave(projectId: string, commandId: string) {
  const request = retained.get(identity(projectId, commandId));
  return request?.serviceSave?.();
}

export function markDraftCreationFailed(projectId: string, commandId: string, error: unknown) {
  const source = retained.get(identity(projectId, commandId))?.source ?? "form";
  updateDefinitionPresentation(projectId, commandId, { kind: "draftCreation", source, busy: false, readOnOpen: true, error });
}
