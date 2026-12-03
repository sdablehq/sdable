import { useMemo, useSyncExternalStore } from "react";
import type { ActionExecution } from "../../types/action";
import type { ProjectStore } from "../../state/project/projectStore";
import { publishScopedExecutions } from "../../state/project/projectStore";
import { listActionExecutions } from "../../lib/desktop";
import type { DefinitionOperation } from "./DefinitionOperationProgress";
import type { GitMaterialChange } from "../../lib/lifecycleResult";
import { executionErrorObserver } from "../../actions/executionErrorObserver";

export type ActionOperation = "approveAndRun" | "resume" | "rework" | "accept" | "integratePreview";
export type ActionPresentation = { projectId: string; changeId: string | null; commandId: string; operation?: ActionOperation; definition?: DefinitionOperation; previousExecution?: Pick<ActionExecution, "id" | "revision">; unknown?: boolean; observationPending?: boolean; readError?: unknown };
export type ActionReadbackState = "unknown" | "readPending" | "readFailed";
export type ActionReadback = { value: ActionPresentation; state: ActionReadbackState };
let current: ActionPresentation | null = null;
const listeners = new Set<() => void>();
type Request = { value: ActionPresentation; scope: ProjectStore; release: (() => void) | null; releaseObservation: (() => void) | null; read: Promise<void> | null; releaseExecution: (() => void) | null; responsePending: boolean; execution: (Pick<ActionExecution, "id" | "revision" | "status"> & { changeId: string | null }) | null; unknown: boolean };
const pending = new Map<string, Request>();
let unknowns: ActionPresentation[] = [];
let readbacks: ActionReadback[] = [];
const key = (projectId: string, commandId: string) => JSON.stringify([projectId, commandId]);
function readbackState(item: Request): ActionReadbackState | null {
  if (item.unknown) return "unknown";
  if (item.value.readError) return "readFailed";
  if (item.releaseObservation) return "readPending";
  return null;
}
function changed() {
  readbacks = [...pending.values()].flatMap(item => {
    const state = readbackState(item);
    return state ? [{ state, value: { ...item.value, unknown: item.unknown, observationPending: state === "readPending" } }] : [];
  });
  unknowns = readbacks.map(item => item.value);
  listeners.forEach(listener => listener());
}
function publish(value: ActionPresentation | null) {
  current = value;
  changed();
}
export function presentAction(value: ActionPresentation) {
  if (current && (current.projectId !== value.projectId || current.commandId !== value.commandId)) closeAction(current.projectId, current.commandId);
  publish(value);
}
export function updateDefinitionPresentation(projectId: string, commandId: string, definition: DefinitionOperation) {
  if (current?.projectId === projectId && current.commandId === commandId && current.definition?.kind === definition.kind) {
    publish({ ...current, definition });
  }
}

export function isActionRequestObservation(value: ActionPresentation, execution: ActionExecution) {
  const previous = value.previousExecution;
  return execution.projectId === value.projectId
    && execution.sourceCommandId === value.commandId
    && (value.changeId === null || execution.changeId === value.changeId)
    && (!previous || execution.id === previous.id && execution.revision > previous.revision);
}

export function beginActionRequest(scope: ProjectStore, value: ActionPresentation) {
  const identity = key(value.projectId, value.commandId);
  const existing = pending.get(identity);
  if (!existing || value.previousExecution) {
    pending.set(identity, { value, scope, read: null, releaseExecution: null, releaseObservation: null, responsePending: true, execution: null, unknown: false, release: scope.holdRequest() });
    existing?.release?.();
    existing?.releaseObservation?.();
    existing?.releaseExecution?.();
  }
  presentAction(value);
}
export function reopenUnknownActionRequest(projectId: string, changeId: string, operation: ActionOperation): boolean {
  const original = readbacks.find(({ state, value }) =>
    state === "unknown" && value.projectId === projectId && value.changeId === changeId && value.operation === operation);
  if (!original) return false;
  presentAction(original.value);
  return true;
}

export function settleActionRequest(projectId: string, commandId: string) {
  const identity = key(projectId, commandId);
  const entry = pending.get(identity);
  entry?.release?.();
  entry?.releaseObservation?.();
  if (entry) { entry.release = null; entry.releaseObservation = null; entry.unknown = false; cleanup(identity, entry); }
  changed();
}
export function markActionResultKnown(projectId: string, commandId: string) {
  const entry = pending.get(key(projectId, commandId));
  if (!entry) return;
  entry.responsePending = false;
  if (entry.execution && entry.execution.status !== "active") { settleActionRequest(projectId, commandId); return; }
  entry.releaseObservation ??= entry.scope.holdRequest();
  entry.release?.();
  entry.release = null;
  entry.unknown = false;
  entry.value = { ...entry.value, unknown: false, observationPending: true };
  if (current?.projectId === projectId && current.commandId === commandId) publish({ ...current, unknown: false, observationPending: true });
  else changed();
}
export function markActionUnknown(projectId: string, commandId: string) {
  const entry = pending.get(key(projectId, commandId));
  if (entry) {
    entry.responsePending = false;
    if (entry.execution && entry.execution.status !== "active") { settleActionRequest(projectId, commandId); return; }
    entry.unknown = true;
  }
  if (current?.projectId === projectId && current.commandId === commandId) publish({ ...current, unknown: true });
  else changed();
}
export function observeActionSignal(projectId: string, execution: ActionExecution) {
  const commandId = execution.sourceCommandId;
  if (!commandId) return;
  const entry = pending.get(key(projectId, commandId));
  if (!entry || !isActionRequestObservation(entry.value, execution)) return;
  receiveProgress(projectId, commandId, entry, execution);
}
function receiveProgress(projectId: string, commandId: string, entry: Request, execution: ActionExecution) {
  if (entry.execution && entry.execution.id !== execution.id) return;
  const drafted = entry.execution?.revision === execution.revision && entry.execution.id === execution.id
    && entry.execution.changeId == null && execution.changeId != null;
  if (!entry.execution || entry.execution.revision < execution.revision || drafted) {
    entry.releaseExecution ??= entry.scope.retainExecution(execution.id);
    entry.execution = { id: execution.id, revision: execution.revision, status: execution.status, changeId: execution.changeId ?? null };
    publishScopedExecutions(entry.scope, { kind: "action", actionId: execution.id }, [execution]);
    executionErrorObserver.observe(execution, "current");
  }
  const presented = current?.projectId === projectId && current.commandId === commandId;
  if (!presented) {
    entry.releaseExecution?.();
    entry.releaseExecution = null;
  }
  if (entry.execution?.status === "active") {
    if (entry.value.readError) {
      entry.value = { ...entry.value, readError: null };
      if (presented && current) publish({ ...current, readError: null });
      else changed();
    }
    return;
  }
  entry.value = { ...entry.value, readError: null };
  if (!entry.responsePending) settleActionRequest(projectId, commandId);
  if (presented && current) publish({ ...current, unknown: false, observationPending: false, readError: null });
}
function cleanup(identity: string, entry: Request) {
  if (!entry.release && !entry.releaseObservation && !entry.releaseExecution && !entry.read) pending.delete(identity);
}
export function readActionRequest(projectId: string, commandId: string) {
  const entry = pending.get(key(projectId, commandId));
  if (!entry) return Promise.resolve();
  if (entry.read) return entry.read;
  if (entry.execution && !entry.unknown && !entry.releaseObservation) return Promise.resolve();
  const releaseRead = entry.scope.holdRequest();
  const identity = key(projectId, commandId);
  entry.read = listActionExecutions(projectId, { kind: "command", commandId }).then(executions => {
    if (pending.get(identity) !== entry) return;
    if (executions.some(item => item.projectId !== projectId || item.sourceCommandId !== commandId
      || entry.value.changeId !== null && item.changeId !== entry.value.changeId
      || entry.value.previousExecution && item.id !== entry.value.previousExecution.id)) {
      throw new Error("Action read returned a different request scope");
    }
    if (executions.length > 1) throw new Error("Multiple executions match the same command");
    const item = executions[0];
    if (item && isActionRequestObservation(entry.value, item)) receiveProgress(projectId, commandId, entry, item);
  }).catch(error => {
    if (pending.get(identity) !== entry || entry.execution && entry.execution.status !== "active") return;
    entry.value = { ...entry.value, readError: error };
    if (current?.projectId === projectId && current.commandId === commandId) publish({ ...current, readError: error });
    throw error;
  }).finally(() => {
    entry.read = null;
    releaseRead();
    if (pending.get(identity) === entry) { cleanup(identity, entry); changed(); }
  });
  return entry.read;
}
export async function presentActionMaterialChange(projectId: string, commandId: string, change: GitMaterialChange) {
  const entry = pending.get(key(projectId, commandId));
  if (!entry) return;
  markActionResultKnown(projectId, commandId);
  if (entry.execution && entry.execution.status !== "active") return;
  try { await readActionRequest(projectId, commandId); }
  catch { return; }
  if (entry.execution) return;
  settleActionRequest(projectId, commandId);
  if (current?.projectId === projectId && current.commandId === commandId) {
    publish({ ...current, observationPending: false, readError: change });
  }
}

export function closeAction(projectId: string, commandId: string) {
  if (current?.projectId === projectId && current.commandId === commandId) {
    const identity = key(projectId, commandId);
    const entry = pending.get(identity);
    entry?.releaseExecution?.();
    if (entry) { entry.releaseExecution = null; cleanup(identity, entry); }
    publish(null);
  }
}
export function clearActionPresentation() { if (current) closeAction(current.projectId, current.commandId); }
export function useActionPresentation() {
  return useSyncExternalStore(listener => { listeners.add(listener); return () => listeners.delete(listener); }, () => current, () => current);
}
export function useUnknownActionRequests() {
  return useSyncExternalStore(listener => { listeners.add(listener); return () => listeners.delete(listener); }, () => unknowns, () => unknowns);
}
export function actionReadbacksFor(changeId: string) {
  return readbacks.filter(item => item.value.changeId === changeId);
}
export function useActionReadbacks(changeId: string | null) {
  const all = useSyncExternalStore(listener => { listeners.add(listener); return () => listeners.delete(listener); }, () => readbacks, () => readbacks);
  return useMemo(() => changeId ? all.filter(item => item.value.changeId === changeId) : [], [all, changeId]);
}
