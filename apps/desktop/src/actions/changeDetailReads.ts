import type { ChangeProjection } from "../types/projection";
import { publishChangeDetail, type ChangeDetailRead, type ProjectStore } from "../state/project/projectStore";
import { ordinaryProjectionReadsPaused } from "./readAdmission";
import { reportError } from "../lib/errorReporting";
import { acceptObservationKey } from "../features/projects/acceptObservation";
import type { AcceptObservation } from "../types/acceptObservation";

type DetailResult = ChangeProjection | { unsupportedContentFormat: true };
type Request = {
  observation: number;
  invalidation: number;
  generation: number;
  applied: number;
  promise: Promise<void> | null;
  consumers: number;
  dispose: (() => void) | null;
  releaseScope: (() => void) | null;
  idleSince: number | null;
  timer: ReturnType<typeof setTimeout> | null;
  staleGeneration: number;
};

const IDLE_MS = 30 * 60 * 1000;

export const emptyChangeDetail: ChangeDetailRead = {
  value: null, loading: false, error: null, unsupportedContentFormat: false, invalidated: false, requiredRevision: null, observation: -1,
};

export function currentChangeDetail(read: ChangeDetailRead, revision: number | null = null) {
  const requiredRevision = Math.max(read.requiredRevision ?? -1, revision ?? -1);
  return !read.invalidated && read.value && read.value.change.revision >= requiredRevision ? read.value : null;
}

type ObservationVerdict = "ok" | "stale";
function validateObservation(scope: ProjectStore, changeId: string, result: { change: Pick<ChangeProjection["change"], "id" | "projectId">; acceptObservation?: AcceptObservation | null | undefined; actionExecutions: ChangeProjection["actionExecutions"] }): ObservationVerdict {
  if (result.change.projectId !== scope.projectId || result.change.id !== changeId) throw new Error("Change read belongs to another resource");
  if (result.acceptObservation && (result.acceptObservation.progress.projectId !== scope.projectId || result.acceptObservation.progress.changeId !== changeId)) throw new Error("Acceptance observation belongs to another resource");
  if (result.actionExecutions.some(action => action.projectId !== scope.projectId || action.changeId !== changeId)) throw new Error("Action observations belong to another resource");
  if (result.acceptObservation) {
    const known = scope.store.getState().acceptObservations[acceptObservationKey(result.acceptObservation)];
    if (known && known.observationRevision > result.acceptObservation.observationRevision) return "stale";
  }
  const knownActions = scope.store.getState().facts.executions;
  if (result.actionExecutions.some(action => knownActions.some(known => known.id === action.id && known.revision > action.revision))) return "stale";
  return "ok";
}

export class ChangeDetailReads {
  private readonly requests = new WeakMap<ProjectStore, Map<string, Request>>();
  constructor(
    private readonly query: (projectId: string, changeId: string) => Promise<DetailResult>,
    private readonly subscribe?: (scope: ProjectStore, changeId: string, invalidate: (sequence: number) => void) => () => void,
  ) {}

  private publish(scope: ProjectStore, changeId: string, patch: Partial<ChangeDetailRead>) {
    scope.store.setState(current => ({
      details: { ...current.details, [changeId]: { ...(current.details[changeId] ?? emptyChangeDetail), ...patch } },
    }));
  }

  private entry(scope: ProjectStore, changeId: string): Request {
    let entries = this.requests.get(scope);
    if (!entries) { entries = new Map(); this.requests.set(scope, entries); }
    let request = entries.get(changeId);
    if (!request) {
      request = { observation: -1, invalidation: 0, generation: 0, applied: -1, promise: null, consumers: 0, dispose: null, releaseScope: scope.retain(), idleSince: Date.now(), timer: null, staleGeneration: -1 };
      entries.set(changeId, request);
      this.release(scope, changeId, request);
    } else if (!request.consumers && request.idleSince !== null && Date.now() - request.idleSince >= IDLE_MS) {
      this.release(scope, changeId, request);
      if (!entries.has(changeId)) return this.entry(scope, changeId);
    }
    return request;
  }
  private observe(scope: ProjectStore, changeId: string, request: Request) {
    if (request.dispose || !this.subscribe) return;
    request.dispose = this.subscribe(scope, changeId, sequence => {
      if (!this.invalidate(scope, changeId, sequence)) return;
      if (request.consumers) void this.read(scope, changeId, null, request.observation);
    });
  }
  private release(scope: ProjectStore, changeId: string, request: Request) {
    if (request.consumers || request.idleSince === null) return;
    if (request.timer) clearTimeout(request.timer);
    request.timer = null;
    const remaining = IDLE_MS - (Date.now() - request.idleSince);
    if (remaining > 0) {
      request.timer = setTimeout(() => this.release(scope, changeId, request), remaining);
      return;
    }
    if (request.promise) return;
    request.dispose?.();
    request.releaseScope?.();
    this.requests.get(scope)?.delete(changeId);
    scope.store.setState(state => {
      const details = { ...state.details };
      delete details[changeId];
      const acceptObservations = Object.fromEntries(Object.entries(state.acceptObservations)
        .filter(([, view]) => view.progress.changeId !== changeId || scope.hasChangeDemand(changeId) || !!view.actionExecution && scope.isExecutionObserved(view.actionExecution) || state.facts.executions.some(execution =>
          scope.isExecutionObserved(execution) && (execution.id === view.actionExecution?.id || execution.sourceCommandId === view.requestCommandId))));
      const receipts = Object.fromEntries(Object.entries(state.operations.receipts)
        .filter(([, receipt]) => receipt.kind !== "change" || receipt.value.id !== changeId));
      return { details, acceptObservations, operations: { ...state.operations, receipts }, facts: { ...state.facts,
        executions: state.facts.executions.filter(execution => execution.changeId !== changeId || scope.hasChangeDemand(changeId) || scope.isExecutionObserved(execution)),
      } };
    });
  }
  retain(scope: ProjectStore, changeId: string) {
    const request = this.entry(scope, changeId);
    if (request.timer) clearTimeout(request.timer);
    request.timer = null;
    request.idleSince = null;
    request.consumers++;
    const releaseDemand = scope.retainChangeDemand(changeId);
    if (!scope.store.getState().details[changeId]) this.publish(scope, changeId, {});
    this.observe(scope, changeId, request);
    return () => {
      releaseDemand();
      request.consumers--;
      if (!request.consumers) request.idleSince = Date.now();
      this.release(scope, changeId, request);
    };
  }

  invalidate(scope: ProjectStore, changeId: string, sequence: number) {
    const request = this.requests.get(scope)?.get(changeId);
    if (!request) return false;
    this.release(scope, changeId, request);
    if (this.requests.get(scope)?.get(changeId) !== request) return false;
    if (sequence <= request.invalidation) return false;
    request.invalidation = sequence;
    request.generation += 1;
    this.publish(scope, changeId, { invalidated: true });
    return true;
  }

  read(scope: ProjectStore, changeId: string, revision: number | null, observation: number, retry = false): Promise<void> {
    const request = this.entry(scope, changeId);
    const publish = (patch: Partial<ChangeDetailRead>) => this.publish(scope, changeId, patch);
    const knownRevision = scope.store.getState().details[changeId]?.requiredRevision ?? null;
    const revisionAdvanced = revision !== null && (knownRevision === null || revision > knownRevision);
    if (revisionAdvanced) publish({ requiredRevision: revision });
    if (request.observation !== observation || revisionAdvanced || retry) {
      request.observation = observation;
      request.generation += 1;
    }
    if (request.promise) return request.promise;
    if (ordinaryProjectionReadsPaused()) return Promise.resolve();
    if (request.applied === request.generation) return Promise.resolve();
    const currentRequest = request;
    const release = scope.holdRequest();
    const generation = currentRequest.generation;
    const requestedObservation = currentRequest.observation;
    let reconcile = false;
    publish({ loading: true, error: null, unsupportedContentFormat: false });
    currentRequest.promise = Promise.resolve().then(async () => {
      try {
        const result = await this.query(scope.projectId, changeId);
        if (generation !== currentRequest.generation) { reconcile = true; return; }
        if ("unsupportedContentFormat" in result) {
          publish({ value: null, unsupportedContentFormat: true, invalidated: false, error: null, observation: requestedObservation });
        } else {
          const verdict = validateObservation(scope, changeId, result);
          const state = scope.store.getState();
          const previous = state.details[changeId] ?? emptyChangeDetail;
          if (verdict === "stale" || !currentChangeDetail({ ...previous, value: result, invalidated: false })) {
            publish({ invalidated: true });
            if (currentRequest.staleGeneration !== generation && currentRequest.consumers && !ordinaryProjectionReadsPaused()) {
              currentRequest.staleGeneration = generation;
              reconcile = true;
            } else {
              currentRequest.applied = generation;
            }
            return;
          }
          publishChangeDetail(scope, changeId, result, { requiredRevision: result.change.revision, unsupportedContentFormat: false, invalidated: false, error: null, observation: requestedObservation });
          currentRequest.staleGeneration = -1;
        }
        currentRequest.applied = generation;
      } catch (error) {
        if (generation !== currentRequest.generation) { reconcile = true; return; }
        if (!currentRequest.consumers) reportError(error);
        publish({ error, unsupportedContentFormat: false, invalidated: true });
        currentRequest.applied = generation;
      }
    }).finally(() => {
      currentRequest.promise = null;
      release();
      if ((reconcile || generation !== currentRequest.generation) && currentRequest.consumers && !ordinaryProjectionReadsPaused()) {
        return this.read(scope, changeId, null, currentRequest.observation);
      }
      publish({ loading: false });
      this.release(scope, changeId, currentRequest);
      return undefined;
    });
    this.observe(scope, changeId, currentRequest);
    return currentRequest.promise;
  }
}
