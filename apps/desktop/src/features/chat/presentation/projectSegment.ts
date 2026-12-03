import type { TimelineEvent } from "../interactionTimeline.ts";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import type { PresentedGroup } from "./contract.ts";
import { activityGroupSummary, projectEvent } from "./projectEvent.ts";
import { coverAnimates } from "./policy.ts";

type Projection = ReturnType<typeof projectEvent>;
const groupId = (group: PresentedGroup) => group.kind === "agentActivity" ? group.id : group.part.id;

export function projectSteeringRegion(source: SessionEvent, members: readonly TimelineEvent[], whole: Projection,
  turn: AgentTurn | undefined, adapter: string, active: boolean, previous?: Projection, changedFrom?: number): Projection {
  const region = { ...source, parts: members.flatMap(member => member.parts) };
  const identical = region.parts.length === source.parts.length
    && region.parts.every((part, index) => part === source.parts[index]);
  const projection = identical ? whole
    : projectEvent(region, turn, adapter, active && members.some(member => member.presentationLastSegment), previous, changedFrom);
  return projection;
}

export function projectSegment(segment: TimelineEvent, whole: Projection, previous?: Projection): Projection {
  if (!segment.presentationOwnerEventId) return whole;
  const partIds = new Set(segment.parts.map(part => part.id));
  const processIds = new Set<string>();
  const groups: PresentedGroup[] = [];
  const oldById = new Map((previous?.groups ?? []).map(group => [groupId(group), group]));
  const reuse = (group: PresentedGroup): PresentedGroup => {
    const old = oldById.get(groupId(group));
    if (!old || old.kind !== group.kind) return group;
    if (group.kind === "part") return old.kind === "part" && old.part === group.part ? old : group;
    if (group.kind === "planActivity") return old.kind === "planActivity" && old.part === group.part
      && old.plan === group.plan && old.items.length === group.items.length
      && old.items.every((item, index) => item === group.items[index]) ? old : group;
    return old.kind === "agentActivity" && old.status === group.status
      && old.cover === group.cover && old.staticCover === group.staticCover
      && old.coverActive === group.coverActive && old.activeTool === group.activeTool
      && old.genericCover === group.genericCover
      && old.lastTool === group.lastTool && old.lastReasoning === group.lastReasoning
      && old.activeCount === group.activeCount && old.runningCount === group.runningCount
      && old.detailCount === group.detailCount && old.items.length === group.items.length
      && old.items.every((item, index) => item === group.items[index]) ? old : group;
  };
  for (const group of whole.groups) {
    const process = whole.processIds.has(groupId(group));
    if (group.kind !== "agentActivity") {
      if (partIds.has(group.part.id)) {
        groups.push(reuse(group));
        if (process) processIds.add(groupId(group));
      }
    } else {
      const items = group.items.filter(part => partIds.has(part.id));
      if (!items.length) continue;
      if (items.length === group.items.length) {
        groups.push(group);
        if (process) processIds.add(group.id);
        continue;
      }
      const id = `activity:${items[0]!.id}`;
      if (process) processIds.add(id);
      const old = previous?.groups.find(item => item.kind === "agentActivity" && item.id === id);
      const status = items.some(part => part.status === "failed") ? "failed"
        : items.some(part => part.status === "incomplete") ? "incomplete"
        : items.some(part => part.status === "running") ? "running" : "complete";
      const summary = activityGroupSummary(items);
      const coverActive = group.coverActive && coverAnimates(summary.cover);
      groups.push(old?.kind === "agentActivity" && old.status === status
        && old.cover === summary.cover && old.staticCover === summary.staticCover
        && old.coverActive === coverActive && old.activeTool === summary.activeTool
        && old.genericCover === summary.genericCover
        && old.lastTool === summary.lastTool && old.lastReasoning === summary.lastReasoning
        && old.activeCount === summary.activeCount
        && old.runningCount === summary.runningCount && old.detailCount === summary.detailCount
        && old.items.length === items.length && old.items.every((item, index) => item === items[index])
        ? old : { ...group, id, items, status, ...summary, coverActive });
    }
  }
  const last = groups.at(-1);
  const currentId = last?.kind === "agentActivity" && last.coverActive ? last.id : null;
  for (let index = 0; index < groups.length; index++) {
    const group = groups[index]!;
    if (group.kind !== "agentActivity") continue;
    const coverActive = group.id === currentId;
    if (group.coverActive !== coverActive) groups[index] = { ...group, coverActive };
  }
  return { groups, processIds, index: null };
}
