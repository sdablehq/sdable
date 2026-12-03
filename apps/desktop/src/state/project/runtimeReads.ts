import { getPreviewRuntimeStatus, listAttemptServices, previewRuntimeAction, type PreviewRuntimeStatus } from "../../lib/desktop";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { isServiceExecution, mergeExactExecution, mergeExecutionEventList } from "../../features/actions/executionReadMerge";
import { runProjectTask } from "./projectOperations";
import { publishExecutionProgress, type ProjectStore } from "./projectStore";
import type { ActionExecution } from "../../types/action";
import { emptyRuntimeRead, previewRuntimeIdentity, previewActionIdentity, type PreviewStatusData, type RuntimeTarget } from "./runtimeData";
import { serviceReadIsCurrent, projectServiceSnapshot, previewServiceSnapshot } from "./serviceProjection";
import { reportError } from "../../lib/errorReporting";

type Request = { consumers: number; generation: number; promise: Promise<PreviewStatusData | null> | null;
  executionId: string | null; releaseExecution: (() => void) | null };
type ServiceRequest = { explicit: boolean; promise: Promise<void> | null };
type Owner = { previews: Map<string, Request>; services: ServiceRequest | null;
  serviceConsumers: number; servicesDeferred: boolean; stopServiceAdmission: (() => void) | null };
const owners = new WeakMap<ProjectStore, Owner>();
function ownerFor(scope: ProjectStore) {
  let owner = owners.get(scope);
  if (!owner) { owner = { previews: new Map(), services: null, serviceConsumers: 0, servicesDeferred: false, stopServiceAdmission: null }; owners.set(scope, owner); }
  return owner;
}
function requestFor(scope: ProjectStore, key: string) {
  const owner = ownerFor(scope);
  let request = owner.previews.get(key);
  if (!request) { request = { consumers: 0, generation: 0, promise: null, executionId: null, releaseExecution: null }; owner.previews.set(key, request); }
  return { owner, request };
}
function releaseOwnerIfUnused(scope: ProjectStore, owner: Owner) {
  if (!owner.serviceConsumers && !owner.services) {
    owner.stopServiceAdmission?.(); owner.stopServiceAdmission = null;
  }
  if (!owner.previews.size && !owner.services && !owner.serviceConsumers) owners.delete(scope);
}
export function retainAttemptServiceCatalog(scope: ProjectStore) {
  const owner = ownerFor(scope);
  owner.serviceConsumers++;
  const release = scope.retain();
  owner.stopServiceAdmission ??= subscribeReadAdmission(() => {
    if (owner.serviceConsumers && owner.servicesDeferred && !ordinaryProjectionReadsPaused()) {
      void readAttemptServiceCatalog(scope).catch(() => undefined);
    }
  });
  return () => { owner.serviceConsumers--; release(); releaseOwnerIfUnused(scope, owner); };
}
function releasePreviewIfUnused(scope: ProjectStore, key: string, owner: Owner, request: Request) {
  if (request.consumers || request.promise) return;
  owner.previews.delete(key);
  request.releaseExecution?.();
  scope.store.setState(state => {
    if (!(key in state.runtime.previews)) return state;
    const previews = { ...state.runtime.previews };
    delete previews[key];
    return { runtime: { ...state.runtime, previews } };
  });
  releaseOwnerIfUnused(scope, owner);
}
export function retainPreviewRuntime(scope: ProjectStore, target: RuntimeTarget, executionId?: string) {
  const key = previewRuntimeIdentity(target, executionId);
  const { owner, request } = requestFor(scope, key);
  request.consumers++;
  const release = scope.retain();
  return () => {
    request.consumers--;
    release();
    releasePreviewIfUnused(scope, key, owner, request);
  };
}
export function invalidatePreviewRuntime(scope: ProjectStore, target: RuntimeTarget) {
  const request = owners.get(scope)?.previews.get(previewRuntimeIdentity(target));
  if (request) request.generation++;
}
function admitsExecution(next: ActionExecution, scope: ProjectStore, target: RuntimeTarget) {
  return next.projectId === scope.projectId && next.changeId === target.changeId && isServiceExecution(next)
    && (!target.attemptId || !next.attemptId || next.attemptId === target.attemptId);
}
function mergeStatusExecution(previous: ActionExecution[], next: ActionExecution | null | undefined, scope: ProjectStore, target: RuntimeTarget) {
  if (!next || !admitsExecution(next, scope, target)) return previous;
  const existing = previous.find(value => value.id === next.id) ?? null;
  const exact = mergeExactExecution(existing, next, { projectId: scope.projectId, changeId: target.changeId });
  if (!exact) return previous;
  return existing ? mergeExecutionEventList(previous, exact, { projectId: scope.projectId }) : [...previous, exact];
}
export function publishRuntimeExecutionEvent(scope: ProjectStore, target: RuntimeTarget, execution: ActionExecution) {
  if (!admitsExecution(execution, scope, target)) return;
  publishExecutionProgress(scope, execution);
}
function stillOwned(scope: ProjectStore, target: RuntimeTarget, status: PreviewRuntimeStatus) {
  const data = scope.store.getState();
  const declaredAttempt = data.details[target.changeId]?.value?.change.attemptId;
  if (target.attemptId && declaredAttempt && declaredAttempt !== target.attemptId) return false;
  const basis = status.previewContext.selection?.basisDigest;
  if (target.basisDigest && basis && basis !== target.basisDigest) return false;
  return status.services.every(value => value.projectId === scope.projectId && value.changeId === target.changeId
    && (!target.attemptId || value.attemptId === target.attemptId)
    && (!target.basisDigest || value.runtimeBasisDigest === target.basisDigest));
}
function publishStatus(scope: ProjectStore, target: RuntimeTarget, key: string, request: Request, status: PreviewRuntimeStatus) {
  const { services, execution, ...independent } = status;
  const executionId = execution && admitsExecution(execution, scope, target) ? execution.id : null;
  let releasePrevious: (() => void) | null = null;
  if (request.executionId !== executionId) {
    const release = executionId ? scope.retainExecution(executionId) : null;
    releasePrevious = request.releaseExecution;
    request.executionId = executionId;
    request.releaseExecution = release;
  }
  const value: PreviewStatusData = { ...independent, executionId };
  scope.store.setState(state => ({
    facts: { ...state.facts,
      executions: mergeStatusExecution(state.facts.executions, execution, scope, target),
      attemptServices: previewServiceSnapshot(scope, state.facts.attemptServices, services, target),
    },
    runtime: { ...state.runtime, previews: { ...state.runtime.previews,
      [key]: { value, loaded: true, loading: true, error: null },
    } },
  }));
  releasePrevious?.();
  return value;
}

export function readPreviewRuntime(
  scope: ProjectStore, target: RuntimeTarget, executionId?: string, receipt = false,
  stillObserving?: () => boolean,
): Promise<PreviewStatusData | null> {
  const key = previewRuntimeIdentity(target, executionId);
  const pending = owners.get(scope)?.previews.get(key)?.promise;
  if (pending) return pending;
  if (!receipt && ordinaryProjectionReadsPaused()) return Promise.resolve(null);
  const { owner, request } = requestFor(scope, key);
  const release = scope.holdRequest();
  const feedback = (patch: { loading?: boolean; error?: unknown }) => scope.store.setState(state => ({ runtime: {
    ...state.runtime, previews: { ...state.runtime.previews, [key]: { ...(state.runtime.previews[key] ?? emptyRuntimeRead), ...patch } },
  } }));
  request.promise = Promise.resolve().then(async () => {
    try {
      const canReadAgain = () => receipt || (!ordinaryProjectionReadsPaused() && request.consumers > 0
        && (stillObserving?.() ?? true));
      feedback({ loading: true });
      do {
        const generation = request.generation;
        const servicesAreCurrent = serviceReadIsCurrent(scope, target.changeId);
        try {
          const status = await getPreviewRuntimeStatus(scope.projectId, target.changeId, executionId);
          if (generation !== request.generation || !servicesAreCurrent()) {
            if (!canReadAgain()) return null;
            continue;
          }
          if (!stillOwned(scope, target, status)) return null;
          return publishStatus(scope, target, key, request, executionId && status.execution?.id !== executionId
            ? { ...status, execution: null } : status);
        } catch (error) {
          if (!request.consumers) reportError(error);
          if (generation !== request.generation) {
            if (!canReadAgain()) return null;
            continue;
          }
          feedback({ error });
          return null;
        }
      } while (true);
    } finally {
      request.promise = null;
      feedback({ loading: false });
      release();
      releasePreviewIfUnused(scope, key, owner, request);
    }
  });
  return request.promise;
}

export function readAttemptServiceCatalog(scope: ProjectStore, explicit = false): Promise<void> {
  const owner = ownerFor(scope);
  if (owner.services) {
    if (explicit) owner.services.explicit = true;
    return owner.services.promise!;
  }
  if (!explicit && ordinaryProjectionReadsPaused()) {
    owner.servicesDeferred = true;
    releaseOwnerIfUnused(scope, owner);
    return Promise.resolve();
  }
  const request: ServiceRequest = { explicit, promise: null };
  owner.services = request;
  const release = scope.holdRequest();
  const feedback = (patch: Partial<{ loading: boolean; loaded: boolean; error: unknown }>) => scope.store.setState(state => ({ runtime: {
    ...state.runtime, serviceCatalog: { ...state.runtime.serviceCatalog, ...patch },
  } }));
  request.promise = Promise.resolve().then(async () => {
    try {
      feedback({ loading: true });
      do {
        owner.servicesDeferred = false;
        const servicesAreCurrent = serviceReadIsCurrent(scope);
        try {
          const services = await listAttemptServices(scope.projectId);
          if (!servicesAreCurrent()) {
            owner.servicesDeferred = true;
            if (!request.explicit && (ordinaryProjectionReadsPaused() || !owner.serviceConsumers)) return;
            continue;
          }
          scope.store.setState(state => ({
            facts: { ...state.facts, attemptServices: projectServiceSnapshot(scope, state.facts.attemptServices, services) },
            runtime: { ...state.runtime, serviceCatalog: { loaded: true, loading: true, error: null } },
          }));
        } catch (error) { feedback({ error }); throw error; }
        break;
      } while (true);
    } finally {
      owner.services = null;
      feedback({ loading: false });
      release();
      releaseOwnerIfUnused(scope, owner);
    }
  });
  return request.promise;
}
export function runPreviewRuntimeAction(scope: ProjectStore, target: RuntimeTarget, action: "start" | "stop") {
  invalidatePreviewRuntime(scope, target);
  return runProjectTask(scope, previewActionIdentity(target, action), () => previewRuntimeAction(scope.projectId, target.changeId, action));
}
