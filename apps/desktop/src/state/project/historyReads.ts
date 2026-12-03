import type { ProjectStore } from "./projectStore";
import { createHistoryReadingData, type HistoryReadingData } from "./historyData";
import type { HistoryReadPage } from "../../types/history";
import { getProjectionSignal, subscribeProjectionSignals } from "../../actions/subscriptions";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";

const empty = createHistoryReadingData();
export type HistoryPageLocation = "main" | "raw" | ["steps" | "members", string];
type HistoryMode = "timeline" | "raw";
type HistoryRetry =
  | { kind: "page"; location: HistoryPageLocation; cursor: unknown;
      read: () => Promise<HistoryReadPage<unknown, unknown>>; identify: (item: unknown) => string;
      preserveCursor: boolean; resumeStepNodeId: string | undefined }
  | { kind: "nodes"; ids: string[] };
type HistoryReadOwner = {
  epoch: number; consumers: Set<() => void>; pending: number;
  requests: Map<string, number>; retries: Map<string, HistoryRetry>;
  dirty: Record<HistoryMode, boolean>; revision: number | null; refreshing: Set<HistoryMode>;
  scheduled: boolean; dispose: (() => void) | null;
};
const owners = new WeakMap<ProjectStore, Map<string, HistoryReadOwner>>();
export function historyReadOwner(scope: ProjectStore, changeId: string): HistoryReadOwner {
  let entries = owners.get(scope);
  if (!entries) { entries = new Map(); owners.set(scope, entries); }
  let owner = entries.get(changeId);
  if (!owner) {
    owner = { epoch: 0, consumers: new Set(), pending: 0, requests: new Map(), retries: new Map(),
      dirty: { timeline: false, raw: false }, revision: null, refreshing: new Set(), scheduled: false, dispose: null };
    entries.set(changeId, owner);
  }
  return owner;
}
export function scheduleHistoryRead(scope: ProjectStore, changeId: string) {
  const owner = owners.get(scope)?.get(changeId);
  if (!owner || owner.scheduled || !owner.consumers.size) return;
  owner.scheduled = true;
  queueMicrotask(() => {
    owner.scheduled = false;
    if (owners.get(scope)?.get(changeId) !== owner || ordinaryProjectionReadsPaused()) return;
    for (const consume of owner.consumers) consume();
  });
}
function invalidate(scope: ProjectStore, changeId: string, owner: HistoryReadOwner) {
  owner.dirty = { timeline: true, raw: true };
  scheduleHistoryRead(scope, changeId);
}
export function observeHistoryRevision(scope: ProjectStore, changeId: string, revision: number) {
  const owner = historyReadOwner(scope, changeId);
  if (owner.revision !== null && revision <= owner.revision) return;
  const changed = owner.revision !== null;
  owner.revision = revision;
  if (changed) invalidate(scope, changeId, owner);
}
function observe(scope: ProjectStore, changeId: string, owner: HistoryReadOwner) {
  if (owner.dispose) return;
  const stopSignals = subscribeProjectionSignals(() => {
    const signal = getProjectionSignal();
    if (signal.reason === "initial" || signal.projectId && signal.projectId !== scope.projectId) return;
    invalidate(scope, changeId, owner);
  });
  const stopAdmission = subscribeReadAdmission(() => {
    if (!ordinaryProjectionReadsPaused()) invalidate(scope, changeId, owner);
  });
  owner.dispose = () => { stopSignals(); stopAdmission(); };
}
export function readHistoryData(scope: ProjectStore, changeId: string) {
  return scope.store.getState().history[changeId] ?? empty;
}
export function updateHistoryData(scope: ProjectStore, changeId: string, update: (current: HistoryReadingData) => HistoryReadingData) {
  scope.store.setState(state => ({ history: { ...state.history, [changeId]: update(state.history[changeId] ?? empty) } }));
}
function releaseUnused(scope: ProjectStore, changeId: string, owner: HistoryReadOwner) {
  if (owner.consumers.size || owner.pending) return;
  owner.epoch++;
  owner.dispose?.();
  owners.get(scope)?.delete(changeId);
  scope.store.setState(state => {
    const history = { ...state.history };
    delete history[changeId];
    return { history };
  });
}
export function retainHistoryRead(scope: ProjectStore, changeId: string, consume: () => void) {
  const owner = historyReadOwner(scope, changeId);
  const release = scope.retain();
  owner.consumers.add(consume);
  observe(scope, changeId, owner);
  return () => { owner.consumers.delete(consume); release(); releaseUnused(scope, changeId, owner); };
}
export function holdHistoryRequest(scope: ProjectStore, changeId: string) {
  const owner = historyReadOwner(scope, changeId);
  const release = scope.holdRequest();
  owner.pending++;
  observe(scope, changeId, owner);
  return () => {
    owner.pending--; release(); releaseUnused(scope, changeId, owner);
    scheduleHistoryRead(scope, changeId);
  };
}
