import type { ProjectStore } from "./projectStore";
import { emptyContentRead, type ContentRead, type ProjectContent } from "./contentData";
import { isNotAdmitted } from "../../lib/errors";
import { ordinaryProjectionReadsPaused } from "../../actions/readAdmission";

type Bucket = keyof ProjectContent;
type Value<K extends Bucket> = ProjectContent[K][string] extends ContentRead<infer T> ? T : never;
type Slot = { consumers: number; request: Promise<void> | null; desired: string; generation: number; load: (() => Promise<unknown>) | null };
const slots = new WeakMap<ProjectStore, Map<string, Slot>>();
function slotFor(scope: ProjectStore, bucket: Bucket, identity: string) {
  let entries = slots.get(scope);
  if (!entries) { entries = new Map(); slots.set(scope, entries); }
  const key = JSON.stringify([bucket, identity]);
  let slot = entries.get(key);
  if (!slot) {
    slot = { consumers: 0, request: null, desired: "", generation: 0, load: null };
    entries.set(key, slot);
  }
  return { entries, key, slot };
}
function read<K extends Bucket>(scope: ProjectStore, bucket: K, identity: string): ContentRead<Value<K>> {
  return (scope.store.getState().content[bucket][identity] as ContentRead<Value<K>> | undefined) ?? emptyContentRead<Value<K>>();
}
function publish<K extends Bucket>(scope: ProjectStore, bucket: K, identity: string, value: ContentRead<Value<K>>) {
  scope.store.setState(state => ({ content: { ...state.content, [bucket]: { ...state.content[bucket], [identity]: value } } }));
}
function releaseUnused(scope: ProjectStore, bucket: Bucket, identity: string) {
  const { entries, key, slot } = slotFor(scope, bucket, identity);
  if (slot.consumers || slot.request) return;
  entries.delete(key);
  scope.store.setState(state => {
    const values = { ...state.content[bucket] };
    delete values[identity];
    return { content: { ...state.content, [bucket]: values } };
  });
}

export function retainContent(scope: ProjectStore, bucket: Bucket, identity: string) {
  const { slot } = slotFor(scope, bucket, identity);
  slot.consumers += 1;
  const release = scope.retain();
  return () => {
    slot.consumers -= 1;
    release();
    releaseUnused(scope, bucket, identity);
  };
}

export function readContent<K extends Bucket>(
  scope: ProjectStore, bucket: K, identity: string, basis: string, load: () => Promise<Value<K>>, force = false,
): Promise<void> {
  const { slot } = slotFor(scope, bucket, identity);
  const changed = slot.desired !== basis;
  if (changed || force) { slot.desired = basis; slot.generation += 1; }
  slot.load = load;
  if (slot.request) return slot.request;
  if (ordinaryProjectionReadsPaused()) return Promise.resolve();
  const previous = read(scope, bucket, identity);
  if (!force && previous.loaded && previous.basis === basis) return Promise.resolve();
  // Joining the same failed read (e.g. inline evidence → dialog) is not a retry.
  // Admission failures still recover when the host resumes accepting reads.
  if (!force && !changed && slot.consumers > 1 && previous.error && !isNotAdmitted(previous.error)) {
    return Promise.resolve();
  }
  const release = scope.holdRequest();
  slot.request = Promise.resolve().then(async () => {
    try {
      do {
        const generation = slot.generation;
        const requestedBasis = slot.desired;
        const requestedLoad = slot.load!;
        publish(scope, bucket, identity, { ...read(scope, bucket, identity), loading: true, error: null });
        try {
          const value = await requestedLoad() as Value<K>;
          if (generation === slot.generation) publish(scope, bucket, identity, {
            value, loading: false, loaded: true, error: null, basis: requestedBasis,
          });
        } catch (error) {
          if (generation === slot.generation) {
            const current = read(scope, bucket, identity);
            publish(scope, bucket, identity, {
              ...current, loading: false, error: isNotAdmitted(error) && current.loaded ? current.error : error,
            });
          }
        }
        if (generation === slot.generation || !slot.consumers || ordinaryProjectionReadsPaused()) break;
      } while (true);
    } finally {
      slot.request = null;
      release();
      releaseUnused(scope, bucket, identity);
    }
  });
  return slot.request;
}
