import type { Locale } from "../../i18n/locales";
import { orchestrationCopy } from "./orchestrationCopy";
import { isCurrentTask, type Projection, type QueueObject, type QueueZone, type Task } from "./store";

type Copy = (typeof orchestrationCopy)[Locale];

export const queueZones: QueueZone[] = ["work", "blocked", "waiting", "outside"];

export const waitingReasons = ["humanDecision", "operationFailed", "acceptanceBlocked",
  "explicitContinuationRequired", "noProgress", "humanStopped", "humanPaused"] as const;

export function queueKey(object: Pick<QueueObject, "kind" | "id">) {
  return `${object.kind}:${object.id}`;
}

export function queueMoveTargets(zone: QueueZone): QueueZone[] {
  switch (zone) {
    case "outside": return ["waiting", "work"];
    case "waiting": return ["waiting", "work", "outside"];
    case "work":
    case "blocked": return ["outside"];
  }
}

export function queueDropAllowed(object: Pick<QueueObject, "zone" | "advancing">, target: QueueZone) {
  return !object.advancing && queueMoveTargets(object.zone).includes(target);
}

export function adoptionEligible(stage: string | null | undefined) {
  return stage === "Running" || stage === "Ready";
}

export function zoneObjects(queue: QueueObject[], zone: QueueZone): QueueObject[] {
  const objects = zone === "work"
    ? queue.filter(object => object.zone === "work" || object.advancing)
    : queue.filter(object => object.zone === zone && !object.advancing);
  return [...objects].sort((left, right) => {
    if (zone === "waiting") return (left.waitingPosition ?? 0) - (right.waitingPosition ?? 0);
    if (zone === "outside" && left.manuallyRemoved !== right.manuallyRemoved) {
      return left.manuallyRemoved ? -1 : 1;
    }
    return (left.title ?? left.id).localeCompare(right.title ?? right.id);
  });
}

export function advancingObjects(queue: QueueObject[]) {
  return queue.filter(object => object.advancing);
}

export type StatusTone = "work" | "blocked" | "ready" | "pending" | "neutral";

export interface ObjectStatus {
  label: string;
  detail: string;
  tone: StatusTone;
  manual: string | null;
}

function taskForChange(value: Projection | null, changeId: string): Task | undefined {
  return value?.snapshot.tasks.find(task => task.changeId === changeId && isCurrentTask(task));
}

function operationLabel(task: Task | undefined, value: Projection | null, copy: Copy) {
  const operation = task?.operation
    ? value?.snapshot.requests.find(request => request.id === task.operation)
    : undefined;
  const kind = operation?.kind;
  return operation && operation.state !== "unknown" && (kind === "start" || kind === "prepareAccept" || kind === "accept")
    ? copy[kind]
    : copy.operationPending;
}

function manualLabel(task: Task, humanStartPaused: boolean, overCapacity: boolean, copy: Copy) {
  if (!task.humanStart) return null;
  return humanStartPaused ? copy.manualPaused : overCapacity ? copy.manualTemp : null;
}

function stageLabel(stage: string | null | undefined, copy: Copy) {
  if (stage === "Draft") return copy.stageDraft;
  if (stage === "Running") return copy.stageRunning;
  if (stage === "Ready") return copy.stageReady;
  return copy.unknownStatus;
}

export function changeStatus(value: Projection | null, object: QueueObject, copy: Copy, overCapacity: boolean): ObjectStatus {
  const task = taskForChange(value, object.id);
  const title = value?.titles?.[object.id];
  const member = object.members.find(entry => entry.changeId === object.id);
  const stage = title?.stage ?? member?.stage ?? null;
  const reason = waitingReasons.find(candidate => candidate === task?.waitingReason);
  const label = object.advancing
    ? copy.pendingAdvance
    : reason ? copy[reason]
      : task?.operation ? operationLabel(task, value, copy)
        : stageLabel(stage, copy);
  const tone: StatusTone = object.advancing || task?.operation
    ? "pending"
    : reason ? object.zone === "work" ? "work" : "blocked"
      : object.zone === "work" ? "work"
        : object.zone === "blocked" ? "blocked"
          : stage === "Ready" ? "ready" : "neutral";
  return {
    label,
    detail: copy.statusHint(copy.zoneLabel(object.zone), label),
    tone,
    manual: task ? manualLabel(task, Boolean(title?.humanStartPaused), overCapacity, copy) : null,
  };
}

export function memberStatus(value: Projection | null, member: QueueObject["members"][number], copy: Copy): string {
  const task = taskForChange(value, member.changeId);
  const reason = waitingReasons.find(candidate => candidate === task?.waitingReason);
  const label = reason ? copy[reason]
    : task?.operation ? operationLabel(task, value, copy)
      : stageLabel(member.stage, copy);
  const group = member.group === "work" ? copy.zoneLabel("work") : member.group === "blocked" ? copy.zoneLabel("blocked") : null;
  return group ? `${label} · ${group}` : label;
}

export function memberTitle(value: Projection | null, member: QueueObject["members"][number]) {
  return member.title ?? value?.titles?.[member.changeId]?.title ?? member.changeId;
}

export function anchorForIndex(waiting: QueueObject[], index: number, moving: QueueObject | null) {
  const remaining = moving
    ? waiting.filter(object => object.kind !== moving.kind || object.id !== moving.id)
    : waiting;
  const current = moving ? waiting.findIndex(object => object.kind === moving.kind && object.id === moving.id) : -1;
  const adjusted = moving && current >= 0 && current < index ? index - 1 : index;
  const anchor = remaining[adjusted];
  return anchor ? { kind: anchor.kind, id: anchor.id } : null;
}
