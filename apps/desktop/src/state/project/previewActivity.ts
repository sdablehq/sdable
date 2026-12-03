import type { ProjectStore } from "./projectStore";
import type { AttemptServiceBinding, PreviewActivity } from "../../types/runtime";
import { getPreviewActivity } from "../../lib/desktop";
import { listen } from "../../lib/events";
import { reportError } from "../../lib/errorReporting";

export function previewActivityIdentity(binding: AttemptServiceBinding) {
  return JSON.stringify([binding.attemptId, binding.serviceId, binding.runtimeRevision, binding.runtimeBasisDigest]);
}
type Reader = { consumers: number; pending: Promise<void> | null; failed: boolean; read: () => void; releaseIfUnused: () => void };
const readers = new WeakMap<ProjectStore, Map<string, Reader>>();
export function retainPreviewActivity(scope: ProjectStore, binding: AttemptServiceBinding) {
  let owned = readers.get(scope);
  if (!owned) { owned = new Map(); readers.set(scope, owned); }
  const identity = previewActivityIdentity(binding);
  let reader = owned.get(identity);
  if (!reader) {
    let active = true;
    let eventVersion = 0;
    let dispose: (() => void) | undefined;
    const release = scope.retain();
    const publish = (activity: PreviewActivity) => {
      if (!active) return;
      scope.store.setState(state => ({ operations: { ...state.operations, activities: { ...state.operations.activities, [identity]: activity } } }));
    };
    const entries = owned;
    const entry: Reader = { consumers: 0, pending: null, failed: false, read: () => {
      if (entry.pending) return;
      const releaseRequest = scope.holdRequest();
      const version = eventVersion;
      entry.pending = Promise.resolve().then(async () => {
        try {
          if (!dispose) dispose = await listen<{ projectId: string; attemptId: string; serviceId: string; activity: PreviewActivity }>("sdable-preview-activity", ({ payload }) => {
            if (!active || payload.projectId !== scope.projectId || payload.attemptId !== binding.attemptId || payload.serviceId !== binding.serviceId) return;
            eventVersion++;
            entry.failed = false;
            publish(payload.activity);
          });
          const activity = await getPreviewActivity(scope.projectId, binding.attemptId, binding.serviceId);
          if (eventVersion === version) publish(activity);
          entry.failed = false;
        } catch (error) {
          entry.failed = eventVersion === version;
          reportError(error);
        } finally {
          entry.pending = null;
          releaseRequest();
          entry.releaseIfUnused();
        }
      });
    }, releaseIfUnused: () => {
      if (entry.consumers || entry.pending) return;
      active = false; dispose?.(); release();
      scope.store.setState(state => {
        const activities = { ...state.operations.activities };
        delete activities[identity];
        return { operations: { ...state.operations, activities } };
      });
      entries.delete(identity);
      if (!entries.size) readers.delete(scope);
    } };
    reader = entry;
    owned.set(identity, reader);
    reader.read();
  }
  reader.consumers++;
  if (reader.failed) reader.read();
  return () => {
    reader.consumers--;
    reader.releaseIfUnused();
  };
}
