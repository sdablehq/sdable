import type { AcceptPreflight } from "../../types/change";
import { useCallback, useSyncExternalStore } from "react";
import { listen } from "../../lib/events";
import { invoke } from "../../lib/desktop";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
export const POLICY = "change-orchestration-v1";
export interface HumanStart {
  id: string;
  kind: "humanStart";
  state: "recorded" | "accepted" | "unknown";
  source: { kind: "human"; commandId: string; startedAtMs: number; reason: string };
  result: unknown;
}
export interface Task { id: string; changeId: string; group: "work" | "blocked" | "settled"; waitingReason: string | null; operation: string | null; lastOperation: string | null; handedOver: boolean; settledReason: string | null; temporary: boolean; humanStart: HumanStart | null; acceptanceWait: AcceptPreflight | null }
export interface AdoptionCandidate { projectId: string; changeId: string; revision: number; stage: "Running" | "Ready" }
export type QueueZone = "work" | "blocked" | "waiting" | "outside";
export interface QueueObject {
  kind: "change" | "initiative";
  id: string;
  title: string | null;
  zone: QueueZone;
  waitingPosition: number | null;
  manuallyRemoved: boolean;
  advancing: boolean;
  members: { changeId: string; title?: string | null; stage: string; group: "work" | "blocked" | "settled" | null }[];
}
export interface QueueReceipt {
  queue: QueueObject[];
  admitted: boolean;
  anchorMissing: boolean;
}
type Membership = Pick<Task, "changeId" | "group" | "handedOver" | "temporary"> & Partial<Pick<Task, "settledReason">>;
export function isCurrentTask(task: Membership) {
  return !task.handedOver && task.group !== "settled" && task.settledReason == null;
}
interface Summary {
  snapshot: {
    configuration: { projectId: string; revision: number; workLimit: number; blockedLimit: number; authorization: { policy: string } | null };
    tasks: Membership[];
    backpressure: boolean;
    humanStartCount: number;
  };
  paused: boolean;
  failure: unknown;
}
export interface Projection extends Summary {
  titles?: Record<string, { title: string | null; error: unknown; stage: string | null; canRetryAcceptance: boolean; humanStartPaused: boolean }>;
  snapshot: Omit<Summary["snapshot"], "tasks"> & { tasks: Task[]; requests: { id: string; kind: string; state: string; result: unknown }[] };
}

interface State {
  summary: Summary | null;
  detail: Projection | null;
  summaryError: unknown;
  detailError: unknown;
  operationError: unknown;
  busy: ReadonlySet<string>;
}

interface Entry {
  generation: number;
  state: State;
  listeners: Set<() => void>;
  detailConsumers: number;
  flight: Promise<void> | null;
  dirty: boolean;
  installation: Promise<(() => void)> | null;
  stopChanges: (() => void) | null;
  detailListening: Promise<void> | null;
}

const entries = new Map<string, Entry>();
function entry(projectId: string) {
  let current = entries.get(projectId);
  if (!current) {
    current = {
      generation: 0,
      state: { summary: null, detail: null, summaryError: null, detailError: null, operationError: null, busy: new Set() },
      listeners: new Set(),
      detailConsumers: 0,
      flight: null,
      dirty: false,
      installation: null,
      stopChanges: null,
      detailListening: null,
    };
    entries.set(projectId, current);
  }
  return current;
}

function publish(entry: Entry, patch: Partial<State>) {
  entry.state = { ...entry.state, ...patch };
  entry.listeners.forEach(listener => listener());
}

function compact(value: Projection): Summary {
  const { configuration, tasks, backpressure, humanStartCount } = value.snapshot;
  return {
    snapshot: {
      configuration,
      tasks: tasks.filter(isCurrentTask).map(({ changeId, group, handedOver, temporary }) => ({ changeId, group, handedOver, temporary })),
      backpressure,
      humanStartCount,
    },
    paused: value.paused,
    failure: value.failure,
  };
}

function install(projectId: string, current: Entry) {
  const installation = listen<string>("sdable-orchestration-updated", event => {
    if (event.payload === projectId) void refresh(projectId);
  }).catch(error => {
    if (current.installation === installation) current.installation = null;
    throw error;
  });
  current.installation = installation;
  return installation;
}

export async function refresh(projectId: string): Promise<void> {
  const current = entry(projectId);
  current.dirty = true;
  if (current.flight) return current.flight;
  current.flight = (async () => {
    while (current.dirty && current.listeners.size) {
      current.dirty = false;
      const generation = current.generation;
      const withDetail = current.detailConsumers > 0;
      try {
        await (current.installation ?? install(projectId, current));
        if (withDetail) await current.detailListening;
        if (generation !== current.generation) continue;
        if (withDetail !== (current.detailConsumers > 0)) {
          current.dirty = true;
          continue;
        }
        if (withDetail) {
          const detail = await invoke<Projection>("get_orchestration", { projectId, summaryOnly: false });
          if (generation === current.generation && !current.dirty) {
            publish(current, {
              summary: compact(detail),
              summaryError: null,
              ...(current.detailConsumers ? { detail, detailError: null } : {}),
            });
          }
        } else {
          const summary = await invoke<Summary>("get_orchestration", { projectId, summaryOnly: true });
          if (generation === current.generation && !current.dirty) publish(current, { summary, summaryError: null });
        }
      } catch (error) {
        if (generation === current.generation) {
          publish(current, withDetail && current.state.summary
            ? { detailError: error }
            : { summaryError: error, ...(withDetail ? { detailError: error } : {}) });
        }
      }
    }
  })().finally(() => { current.flight = null; });
  return current.flight;
}

function subscribe(projectId: string, detail: boolean, listener: () => void) {
  const current = entry(projectId);
  const first = current.listeners.size === 0;
  current.listeners.add(listener);
  if (detail && ++current.detailConsumers === 1) {
    let listening = false;
    let ready!: () => void;
    current.detailListening = new Promise<void>(resolve => { ready = resolve; });
    const stopChanges = subscribeProjectionSignals(signal => {
      if (!listening) return;
      if (signal.reason !== "invalidation") { void refresh(projectId); return; }
      if (signal.projectId !== projectId || signal.domain && signal.domain !== "change" && signal.domain !== "acceptance") return;
      const tasks = current.state.detail?.snapshot.tasks;
      if (!signal.resourceId || !tasks || tasks.some(task => task.changeId === signal.resourceId)) {
        void refresh(projectId);
      }
    }, () => {
      listening = true;
      ready();
    });
    current.stopChanges = () => {
      stopChanges();
      ready();
    };
  }
  if (first || detail) void refresh(projectId);
  return () => {
    current.listeners.delete(listener);
    if (detail && --current.detailConsumers === 0) {
      current.stopChanges?.();
      current.stopChanges = null;
      current.detailListening = null;
      publish(current, { detail: null, detailError: null });
    }
    if (!current.listeners.size) {
      current.generation++;
      current.dirty = false;
      const installation = current.installation;
      current.installation = null;
      void installation?.then(dispose => dispose(), () => {});
      publish(current, { summary: null, summaryError: null, operationError: null });
    }
  };
}

function useRead(projectId: string, detail: boolean) {
  return useSyncExternalStore(
    useCallback(listener => subscribe(projectId, detail, listener), [projectId, detail]),
    useCallback(() => entry(projectId).state, [projectId]),
  );
}

export function useOrchestrationSummary(projectId: string) {
  const { summary, summaryError, operationError, busy } = useRead(projectId, false);
  return { value: summary, error: operationError ?? summaryError, busy };
}

export function useOrchestration(projectId: string) {
  const { detail, detailError, operationError, busy } = useRead(projectId, true);
  return { value: detail, error: operationError, readError: detailError, busy };
}

async function mutate(projectId: string, key: string, operation: () => Promise<unknown>) {
  const current = entry(projectId);
  if (current.state.busy.has(key)) return false;
  publish(current, { busy: new Set([...current.state.busy, key]), operationError: null });
  let failure: unknown = null;
  try { await operation(); } catch (error) { failure = error; }
  await refresh(projectId);
  const busy = new Set(current.state.busy);
  busy.delete(key);
  publish(current, { busy, operationError: failure });
  return failure == null && current.state.summaryError == null && current.state.detailError == null;
}

function holdsTemporarySlot(task: Summary["snapshot"]["tasks"][number] | Task) {
  return task.temporary && !("humanStart" in task && task.humanStart);
}
export function adoptionBlockReason(candidate: Pick<AdoptionCandidate, "changeId"> & { stage?: string | null }, value: Summary | null) {
  if (candidate.stage != null && candidate.stage !== "Running" && candidate.stage !== "Ready") return "notEligible" as const;
  if (!value) return "notRead" as const;
  const { configuration, tasks, backpressure } = value.snapshot;
  const current = tasks.filter(isCurrentTask);
  if (current.some(task => task.changeId === candidate.changeId)) return "alreadyManaged" as const;
  if (backpressure) return "backpressure" as const;
  if (current.filter(task => task.group === "work" && !holdsTemporarySlot(task)).length >= configuration.workLimit) return "workFull" as const;
  return null;
}
export function control(projectId: string, operation: "play" | "pause" | "configure" | "handover" | "adopt", extra: { workLimit?: number; blockedLimit?: number; changeId?: string } = {}) {
  const configuration = entry(projectId).state.summary?.snapshot.configuration;
  if (!configuration) return Promise.resolve(false);
  const key = operation === "adopt" ? `adopt:${extra.changeId}` : "control";
  return mutate(projectId, key, () => invoke("control_orchestration", { projectId, operation, expectedRevision: configuration.revision, policy: POLICY, ...extra }));
}
export function readOrchestrationQueue(projectId: string) {
  return invoke<QueueObject[]>("get_orchestration_queue", { projectId }, { reportFailure: false });
}
export type QueueAnchor = { kind: QueueObject["kind"]; id: string };
/** Drag and keyboard share this one move command and its authoritative receipt. */
export function moveQueueObject(
  projectId: string,
  kind: QueueObject["kind"],
  id: string,
  target: QueueZone,
  anchor: QueueAnchor | null,
  commandId: string,
) {
  return invoke<QueueReceipt>("move_orchestration_queue_object", { projectId, commandId, kind, id, target, anchor }, { reportFailure: false });
}
/** One explicit advance for a top-level Change or Initiative. */
export function advanceQueueObject(projectId: string, kind: QueueObject["kind"], id: string, commandId: string) {
  return invoke<QueueReceipt>("advance_orchestration_object", { projectId, commandId, kind, id }, { reportFailure: false });
}
export function rebuildOrchestrationQueue(projectId: string) {
  return mutate(projectId, "queue-rebuild", () => invoke("rebuild_orchestration_queue", { projectId }));
}
