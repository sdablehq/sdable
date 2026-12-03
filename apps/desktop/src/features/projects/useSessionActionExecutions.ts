import { useEffect } from "react";
import { listActionExecutions } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { publishScopedExecutions, type ProjectStore } from "../../state/project/projectStore";

type Entry = { consumers: number; generation: number; applied: number; sequence: number; read: Promise<void> | null; stop: (() => void) | null };
const scopes = new WeakMap<ProjectStore, Map<string, Entry>>();

function readSession(scope: ProjectStore, sessionId: string, entry: Entry) {
  if (entry.read || !entry.consumers || ordinaryProjectionReadsPaused()) return;
  const release = scope.retainSessionExecutions(sessionId);
  let lastGeneration = entry.generation;
  entry.read = (async () => {
    do {
      const generation = entry.generation;
      lastGeneration = generation;
      try {
        const executions = await listActionExecutions(scope.projectId, { kind: "session", sessionId });
        publishScopedExecutions(scope, { kind: "session", sessionId }, executions);
        entry.applied = generation;
      } catch (error) { reportError(error); break; }
    } while (entry.consumers > 0 && !ordinaryProjectionReadsPaused() && entry.applied !== entry.generation);
  })().finally(() => {
    entry.read = null;
    release();
    if (!entry.consumers) scopes.get(scope)?.delete(sessionId);
    else if (lastGeneration !== entry.generation && !ordinaryProjectionReadsPaused()) readSession(scope, sessionId, entry);
  });
}

export function useSessionActionExecutions(scope: ProjectStore, sessionId: string | null) {
  useEffect(() => {
    if (!sessionId) return;
    let entries = scopes.get(scope);
    if (!entries) { entries = new Map(); scopes.set(scope, entries); }
    let entry = entries.get(sessionId);
    if (!entry) {
      entry = { consumers: 0, generation: 0, applied: -1, sequence: -1, read: null, stop: null };
      entries.set(sessionId, entry);
    }
    const active = entry;
    active.consumers++;
    const release = scope.retainSessionExecutions(sessionId);
    if (!active.stop) {
      const stopSignals = subscribeProjectionSignals(signal => {
        if (signal.sequence <= active.sequence || signal.projectId && signal.projectId !== scope.projectId) return;
        active.sequence = signal.sequence;
        if (signal.reason === "invalidation" && signal.domain) return;
        active.generation++;
        readSession(scope, sessionId, active);
      });
      const stopAdmission = subscribeReadAdmission(() => readSession(scope, sessionId, active));
      active.stop = () => { stopSignals(); stopAdmission(); };
    }
    readSession(scope, sessionId, active);
    return () => {
      release();
      if (--active.consumers === 0) {
        active.stop?.(); active.stop = null;
        if (!active.read) scopes.get(scope)?.delete(sessionId);
      }
    };
  }, [scope, sessionId]);
}
