import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "./readAdmission.ts";
import { listen } from "../lib/events";
import { getProjectionInvalidationRevision } from "../lib/desktop";
import type { BoardCard, WorkRoundListSummary } from "../types/projection";
import type { WorkflowControl } from "../lib/workRound";
import type { ActionModuleDomain } from "./moduleRegistry";

export type { ActionModuleDomain } from "./moduleRegistry";

export type WorkRoundSummaryUpdate = { summary: WorkRoundListSummary | null } | {
  scope: { roundId: string; sessionId: string };
  status: NonNullable<BoardCard["workRound"]>;
};

type WorkRoundHistoryUpdate = { boundSessionId?: string; roundIds: string[] };

export type ProjectionSignal = {
  sequence: number;
  revision: number;
  domain: ActionModuleDomain | "acceptance" | null;
  projectId: string | null;
  resourceId: string | null;
  reason: "initial" | "invalidation" | "visibility";
  coordinatorOnly?: boolean;
  workflowControl?: WorkflowControl;
  workRoundSummary?: WorkRoundSummaryUpdate;
  workRoundHistory?: WorkRoundHistoryUpdate & { revision: number };
};

type ProjectionInvalidationPayload = {
  revision: number;
  domain: ActionModuleDomain | "acceptance";
  projectId: string;
  resourceId?: string | null;
  coordinatorOnly?: boolean;
  workflowControl?: WorkflowControl;
  workRoundSummary?: WorkRoundSummaryUpdate;
  workRoundHistory?: WorkRoundHistoryUpdate;
};

export { ordinaryProjectionReadsPaused } from "./readAdmission.ts";

subscribeReadAdmission(() => {
  if (!ordinaryProjectionReadsPaused() && listeners.size) {
    const deferred = [...deferredInvalidations.values()];
    deferredInvalidations.clear();
    for (const signal of deferred) publish({ ...signal, revision: Math.max(signal.revision, snapshot.revision) });
    void publishVisibilityRevision().catch(() => undefined);
  }
});

let snapshot: ProjectionSignal = {
  sequence: 0,
  revision: 0,
  domain: null,
  projectId: null,
  resourceId: null,
  reason: "initial",
};
const listeners = new Set<(signal: ProjectionSignal) => void>();
const deferredInvalidations = new Map<string, Omit<ProjectionSignal, "sequence">>();
let disposeBackend: (() => void) | null = null;
let starting: Promise<void> | null = null;
let consumerGeneration = 0;
let visibilityTimer: ReturnType<typeof setTimeout> | null = null;

export const VISIBILITY_RECONCILE_DEBOUNCE_MS = 180;

function publish(next: Omit<ProjectionSignal, "sequence">) {
  snapshot = { ...next, sequence: snapshot.sequence + 1 };
  for (const listener of listeners) listener(snapshot);
}

function disposeBackendIfUnused() {
  if (listeners.size) return;
  const dispose = disposeBackend;
  disposeBackend = null;
  dispose?.();
}

async function start() {
  if (!listeners.size || starting || disposeBackend) return starting;
  let active = true;
  starting = listen<ProjectionInvalidationPayload>("sdable-projection-invalidated", (event) => {
    if (!active || !listeners.size) return;
    const payload = event.payload;
    if (!Number.isFinite(payload.revision) || payload.revision < 0) return;
    const gap = payload.revision > snapshot.revision + 1;
    const signal: Omit<ProjectionSignal, "sequence"> = {
      revision: Math.max(payload.revision, snapshot.revision),
      domain: payload.domain,
      projectId: payload.projectId,
      resourceId: payload.resourceId ?? null,
      reason: "invalidation",
      ...(payload.coordinatorOnly ? { coordinatorOnly: true } : {}),
      ...(payload.workflowControl ? { workflowControl: payload.workflowControl } : {}),
      ...(payload.workRoundSummary ? { workRoundSummary: payload.workRoundSummary } : {}),
      ...(payload.workRoundHistory ? { workRoundHistory: { ...payload.workRoundHistory, revision: payload.revision } } : {}),
    };
    const affected: Omit<ProjectionSignal, "sequence">[] = gap
      ? [{ revision: signal.revision, reason: signal.reason, domain: null, projectId: null, resourceId: null }, signal]
      : [signal];
    for (const invalidation of affected) {
      if (ordinaryProjectionReadsPaused()) {
        const key = JSON.stringify([invalidation.domain, invalidation.projectId, invalidation.resourceId, invalidation.coordinatorOnly === true,
          invalidation.workRoundHistory ? invalidation.workRoundHistory.boundSessionId ?? true : false]);
        const previous = deferredInvalidations.get(key);
        const history = invalidation.workRoundHistory;
        const previousHistory = previous?.workRoundHistory;
        deferredInvalidations.set(key, {
          ...invalidation,
          revision: Math.max(invalidation.revision, previous?.revision ?? 0),
          ...(history && previousHistory ? { workRoundHistory: {
            ...history,
            revision: Math.max(history.revision, previousHistory.revision),
            roundIds: [...new Set([...history.roundIds, ...previousHistory.roundIds])],
          } } : {}),
        });
      } else publish(invalidation);
    }
  })
    .then((dispose) => {
      disposeBackend = () => { active = false; dispose(); };
    })
    .finally(() => {
      starting = null;
      if (!disposeBackend) active = false;
      disposeBackendIfUnused();
      if (listeners.size && !ordinaryProjectionReadsPaused()) publish({ ...snapshot, reason: "initial" });
    });
  return starting;
}

async function publishVisibilityRevision() {
  if (!listeners.size || ordinaryProjectionReadsPaused()) return;
  void start().catch(() => undefined);
  const generation = consumerGeneration;
  let revision: number | null = null;
  try {
    const observed = await getProjectionInvalidationRevision();
    if (Number.isFinite(observed) && observed >= 0) revision = observed;
  } catch {
  }
  if (generation !== consumerGeneration || !listeners.size || ordinaryProjectionReadsPaused()) return;
  publish({
    revision: Math.max(revision ?? snapshot.revision, snapshot.revision),
    domain: null,
    projectId: null,
    resourceId: null,
    reason: "visibility",
  });
}

function onVisibilityChange() {
  if (document.visibilityState !== "visible") {
    if (visibilityTimer) clearTimeout(visibilityTimer);
    visibilityTimer = null;
    return;
  }
  if (visibilityTimer) clearTimeout(visibilityTimer);
  visibilityTimer = setTimeout(() => {
    visibilityTimer = null;
    void publishVisibilityRevision().catch(() => undefined);
  }, VISIBILITY_RECONCILE_DEBOUNCE_MS);
}

export function subscribeProjectionSignals(
  listener: (signal: ProjectionSignal) => void,
  onListening?: () => void,
  options?: { workRoundHistory: true } | { workRoundBindingSessionId: string },
) {
  const receive = (signal: ProjectionSignal) => {
    const history = signal.workRoundHistory;
    if (!history || options && ("workRoundHistory" in options || history.boundSessionId === options.workRoundBindingSessionId)) {
      listener(signal);
    }
  };
  listeners.add(receive);
  if (listeners.size === 1) {
    document.addEventListener("visibilitychange", onVisibilityChange);
  }
  let released = false;
  const installation = start();
  if (onListening) {
    const read = () => { if (!released) onListening(); };
    void installation.then(read, read);
  } else {
    void installation.catch(() => undefined);
  }
  return () => {
    if (released) return;
    released = true;
    listeners.delete(receive);
    if (listeners.size > 0) return;
    consumerGeneration++;
    document.removeEventListener("visibilitychange", onVisibilityChange);
    if (visibilityTimer) clearTimeout(visibilityTimer);
    visibilityTimer = null;
    deferredInvalidations.clear();
    disposeBackendIfUnused();
  };
}

export function getProjectionSignal() {
  return snapshot;
}
