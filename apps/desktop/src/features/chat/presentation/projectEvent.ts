import { primeDisplayArray, updateDisplayArray, truncateDisplayArray } from "../../projects/history/persistentDisplayArray";
import { historyWorkMetrics } from "../../projects/history/historyWorkMetrics";
import { hasFinalAnswerText } from "../../../lib/sessionPartText.ts";
import type { AgentTurn, SessionEvent, SessionMessagePart, SessionMessagePartStatus } from "../../../types/session";
import { activityHasDetail, displayPartText, planWindow, reasoningActivityVisible } from "../activityParts.ts";
import type { PresentedGroup, PresentedPart } from "./contract";
import { activityCover, activityStaticCover, coverAnimates, isActiveSideEffect, joinsActivity, latestActiveSideEffect, parentActivityTitle } from "./policy.ts";
import { presentationWorkMetrics } from "./workMetrics.ts";

const normalizedParts = new WeakMap<SessionMessagePart, SessionMessagePart>();
const plansByPart = new WeakMap<SessionMessagePart, ReturnType<typeof planWindow>>();
const projectedSources = new WeakMap<PresentedPart, SessionMessagePart>();
const mcpCalls = new WeakMap<SessionMessagePart, boolean>();

export type ProjectionIndex = {
  readonly parts: readonly SessionMessagePart[];
  readonly groupStarts: readonly number[];
  readonly counts: { readonly failed: number; readonly incomplete: number; readonly running: number };
  readonly hasPlan: boolean;
  readonly currentIndex: number | null;
  readonly byId: Map<string, SessionMessagePart>;
};

export type Projection = { groups: PresentedGroup[]; processIds: Set<string>; index: ProjectionIndex | null };

export const projectionMetrics = { visits: 0, incremental: 0, full: 0 };

export function resetProjectionMetrics(): void {
  projectionMetrics.visits = 0;
  projectionMetrics.incremental = 0;
  projectionMetrics.full = 0;
}

function isMcpCall(part: SessionMessagePart): boolean {
  if (part.kind !== "toolCall") return false;
  const cached = mcpCalls.get(part);
  if (cached !== undefined) return cached;
  if (typeof part.toolData?.name === "string"
    && (part.toolData.name.startsWith("mcp.") || part.toolData.name.startsWith("mcp__"))) {
    mcpCalls.set(part, true);
    return true;
  }
  try {
    const input = JSON.parse(part.arguments ?? "null");
    const result = typeof input?.server === "string" && typeof input?.tool === "string";
    mcpCalls.set(part, result);
    return result;
  } catch {
    mcpCalls.set(part, false);
    return false;
  }
}

function visible(part: SessionMessagePart, current = false): boolean {
  return part.kind !== "reasoning" || reasoningActivityVisible(part, current);
}

function normalize(part: SessionMessagePart): SessionMessagePart {
  if (typeof part.text === "string") return part;
  const old = normalizedParts.get(part);
  if (old) return old;
  const normalized = { ...part, text: displayPartText(part.text) };
  normalizedParts.set(part, normalized);
  return normalized;
}

function planOf(part: SessionMessagePart): ReturnType<typeof planWindow> {
  if (plansByPart.has(part)) return plansByPart.get(part) ?? null;
  const plan = planWindow(part);
  plansByPart.set(part, plan);
  return plan;
}

export function latestProviderPart(parts: readonly SessionMessagePart[]): SessionMessagePart | undefined {
  for (let index = parts.length - 1; index >= 0; index--) {
    const part = parts[index]!;
    if (part.kind !== "actionExecution") return part;
  }
  return undefined;
}

function latestIndex(parts: readonly SessionMessagePart[], latest: SessionMessagePart | undefined): number {
  if (!latest) return -1;
  for (let index = parts.length - 1; index >= 0; index--) if (parts[index] === latest) return index;
  return -1;
}

function statusOf(failed: number, incomplete: number, running: number): SessionMessagePartStatus {
  return failed > 0 ? "failed" : incomplete > 0 ? "incomplete" : running > 0 ? "running" : "complete";
}

type ActivityGroup = Extract<PresentedGroup, { kind: "agentActivity" }>;

function updateActivityItem(items: PresentedPart[], position: number, item: PresentedPart): PresentedPart[] {
  const copied = historyWorkMetrics.slotsCopied;
  const next = updateDisplayArray(items, position, item, Math.max(items.length, position + 1));
  presentationWorkMetrics.groupItemsCopied += historyWorkMetrics.slotsCopied - copied;
  return next;
}

function activeItem(item: PresentedPart): boolean {
  return item.current === true && item.status === "running" && item.activityKind !== "approvalReview";
}

export function activityGroupSummary(items: readonly PresentedPart[]):
Pick<ActivityGroup, "cover" | "staticCover" | "genericCover" | "lastTool" | "lastReasoning" | "activeTool" | "activeCount" | "runningCount" | "detailCount" | "coverActive"> {
  let activeCount = 0;
  let runningCount = 0;
  let detailCount = 0;
  let genericCover: PresentedPart | null = null;
  let lastTool: PresentedPart | null = null;
  let lastReasoning: PresentedPart | null = null;
  let activeTool: PresentedPart | null = null;
  presentationWorkMetrics.summaryScanItems += items.length;
  for (const item of items) {
    if (activeItem(item)) { activeCount += 1; genericCover = item; }
    else if (!genericCover || !activeItem(genericCover)) genericCover = item;
    if (item.current === true && item.status === "running") runningCount += 1;
    if (activityHasDetail(item)) detailCount += 1;
    if (item.kind === "toolCall") { lastTool = item; if (isActiveSideEffect(item)) activeTool = item; }
    if (item.kind === "reasoning" && (item.text ?? "").trim()) lastReasoning = item;
  }
  const staticCover = activityStaticCover(lastTool, lastReasoning, genericCover);
  return { cover: activityCover(lastTool, lastReasoning, genericCover, activeTool), staticCover, genericCover, lastTool, lastReasoning,
    activeTool, activeCount, runningCount, detailCount, coverActive: false };
}

function finalizeCoverLiveness(groups: PresentedGroup[], active: boolean): void {
  const last = groups.at(-1);
  const currentId = active && last?.kind === "agentActivity" ? last.id : null;
  for (let index = 0; index < groups.length; index++) {
    const group = groups[index]!;
    if (group.kind !== "agentActivity") continue;
    const coverActive = group.id === currentId && coverAnimates(group.cover);
    if (group.coverActive !== coverActive) groups[index] = { ...group, coverActive };
  }
}

function collectProcessIds(groups: PresentedGroup[], event: SessionEvent, turn: AgentTurn | undefined): Set<string> {
  const processIds = new Set<string>();
  if (!turn || turn.eventId !== event.eventId || event.interrupted
    || (turn.phase === "terminal" && turn.outcome !== "completed")) return processIds;
  let finalIndex = -1;
  for (let index = 0; index < groups.length; index++) {
    const group = groups[index]!;
    if (group.kind === "part" && hasFinalAnswerText(group.part)
      && group.part.status !== "incomplete" && group.part.status !== "failed") {
      finalIndex = index;
      break;
    }
  }
  if (finalIndex < 0) return processIds;
  for (let index = 0; index < finalIndex; index++) {
    const group = groups[index]!;
    if (group.kind === "agentActivity" && group.items.every(part => part.activityKind !== "contextCompaction")) processIds.add(group.id);
  }
  return processIds;
}

export function projectEvent(event: SessionEvent | undefined, turn: AgentTurn | undefined, _adapter: string | null | undefined, active = false, previous?: Projection, changedFrom?: number): Projection {
  if (!event?.parts?.length) {
    return {
      groups: [], processIds: new Set(),
      index: { parts: event?.parts ?? [], groupStarts: [], counts: { failed: 0, incomplete: 0, running: 0 }, hasPlan: false, byId: new Map(), currentIndex: null },
    };
  }
  if (previous?.index && changedFrom !== undefined) {
    const incremental = projectIncremental(event, turn, active, previous, changedFrom);
    if (incremental) return incremental;
  }
  return projectFull(event, turn, active, previous);
}

function projectFull(event: SessionEvent, turn: AgentTurn | undefined, active: boolean, previous?: Projection): Projection {
  projectionMetrics.full += 1;
  projectionMetrics.visits += event.parts.length;
  const parts = event.parts.map(normalize);
  const byId = new Map(parts.map(part => [part.id, part]));
  const previousParts = new Map<string, PresentedPart>();
  for (const group of previous?.groups ?? []) {
    if (group.kind === "part") previousParts.set(group.part.id, group.part);
    else if (group.kind === "planActivity") {
      previousParts.set(group.part.id, group.part);
      for (const item of group.items) previousParts.set(item.id, item);
    } else for (const item of group.items) previousParts.set(item.id, item);
  }
  const latest = latestProviderPart(parts);
  const plans = new Map(parts.flatMap(part => {
    const plan = planOf(part);
    return plan ? [[part.id, plan] as const] : [];
  }));
  const planOwner = new Map<string, string>();
  for (const [id, plan] of plans) for (const callId of plan.toolCallIds) if (!planOwner.has(callId)) planOwner.set(callId, id);
  const groups: PresentedGroup[] = [];
  const groupStarts: number[] = [];
  const previousGroups = new Map((previous?.groups ?? []).map(group => [group.kind === "agentActivity" ? group.id : group.part.id, group]));
  let failed = 0;
  let incomplete = 0;
  let running = 0;
  let activeGroup: ActivityGroup | null = null;
  const count = (part: SessionMessagePart) => {
    if (part.status === "failed") failed += 1;
    else if (part.status === "incomplete") incomplete += 1;
    else if (part.status === "running") running += 1;
  };
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index]!;
    const plan = plans.get(part.id);
    if (plan) {
      const items = parts.filter(call => isMcpCall(call) && planOwner.get(call.id) === part.id);
      const old = previousGroups.get(part.id);
      groups.push(old?.kind === "planActivity" && old.part === part && old.items.length === items.length
        && old.items.every((item, itemIndex) => item === items[itemIndex]) && old.plan === plan
        ? old : { kind: "planActivity", part, plan, items });
      groupStarts.push(index);
      activeGroup = null;
      continue;
    }
    if (isMcpCall(part) && planOwner.has(part.id)) continue;
    if (part.kind !== "toolCall" && part.kind !== "reasoning") {
      const old = previousGroups.get(part.id);
      groups.push(old?.kind === "part" && old.part === part ? old : { kind: "part", part });
      groupStarts.push(index);
      activeGroup = null;
      continue;
    }
    const current = active && part.id === latest?.id && part.status === "running";
    if (!visible(part, current)) continue;
    const parentToolName = parentActivityTitle(part, byId);
    const oldPart = previousParts.get(part.id);
    const projected: PresentedPart = oldPart && projectedSources.get(oldPart) === part
      && oldPart.current === current && (oldPart.parentToolName ?? null) === parentToolName
      ? oldPart : { ...part, current, ...(parentToolName ? { parentToolName } : {}) };
    projectedSources.set(projected, part);
    const tail = activeGroup?.items.at(-1);
    if (activeGroup && tail && joinsActivity(tail, part)) {
      activeGroup.items.push(projected);
      count(projected);
      if (activeItem(projected)) activeGroup.activeCount += 1;
      if (projected.current === true && projected.status === "running") activeGroup.runningCount += 1;
      if (activityHasDetail(projected)) activeGroup.detailCount += 1;
      if (projected.kind === "toolCall") activeGroup.lastTool = projected;
      if (projected.kind === "reasoning" && (projected.text ?? "").trim()) activeGroup.lastReasoning = projected;
      if (activeItem(projected)) activeGroup.genericCover = projected;
      else if (!activeGroup.genericCover || !activeItem(activeGroup.genericCover)) activeGroup.genericCover = projected;
      if (isActiveSideEffect(projected)) activeGroup.activeTool = projected;
      activeGroup.staticCover = activityStaticCover(activeGroup.lastTool, activeGroup.lastReasoning, activeGroup.genericCover);
      activeGroup.cover = activityCover(activeGroup.lastTool, activeGroup.lastReasoning, activeGroup.genericCover, activeGroup.activeTool);
      activeGroup.status = statusOf(failed, incomplete, running);
    } else {
      failed = 0;
      incomplete = 0;
      running = 0;
      count(projected);
      activeGroup = { kind: "agentActivity", id: `activity:${part.id}`, items: [projected], status: part.status,
        ...activityGroupSummary([projected]) };
      groups.push(activeGroup);
      groupStarts.push(index);
    }
  }

  const windowStart = event.partWindow?.start ?? 0;
  if (windowStart > 0) {
    const first = parts[0];
    const continuing = groups.find((group): group is ActivityGroup =>
      group.kind === "agentActivity" && group.items[0]?.id === first?.id);
    if (continuing && continuing.status !== "failed") continuing.status = "unknown";
  }

  finalizeCoverLiveness(groups, active);
  for (let index = 0; index < groups.length; index++) {
    const group = groups[index]!;
    if (group.kind !== "agentActivity") continue;
    const old = previousGroups.get(group.id);
    if (old?.kind === "agentActivity" && old.status === group.status
      && old.activeCount === group.activeCount && old.runningCount === group.runningCount
      && old.detailCount === group.detailCount && old.cover === group.cover && old.staticCover === group.staticCover
      && old.coverActive === group.coverActive && old.activeTool === group.activeTool
      && old.genericCover === group.genericCover && old.lastTool === group.lastTool && old.lastReasoning === group.lastReasoning
      && old.items.length === group.items.length && old.items.every((item, itemIndex) => item === group.items[itemIndex])) groups[index] = old;
  }

  for (const group of groups) if (group.kind === "agentActivity") primeDisplayArray(group.items);
  return {
    groups,
    processIds: collectProcessIds(groups, event, turn),
    index: { parts: event.parts, groupStarts, counts: { failed, incomplete, running }, hasPlan: plans.size > 0, byId, currentIndex: active && latest?.status === "running" ? latestIndex(parts, latest) : null },
  };
}

function projectIncremental(event: SessionEvent, turn: AgentTurn | undefined,
  active: boolean, previous: Projection, changedFrom: number): Projection | null {
  const index = previous.index!;
  const oldLength = index.parts.length;
  const sourceParts = event.parts;
  if (index.hasPlan || oldLength === 0 || changedFrom < 0 || changedFrom > sourceParts.length) return null;
  for (let position = changedFrom; position < sourceParts.length; position++) {
    if (planOf(sourceParts[position]!)) return null;
  }
  const byId = index.byId;
  const groups = previous.groups.slice();
  const groupStarts = index.groupStarts.slice();
  const oldGroups = new Map(previous.groups.map(group => [group.kind === "agentActivity" ? group.id : group.part.id, group]));
  let previousItems: Map<string, PresentedPart> | null = null;
  let failed = index.counts.failed;
  let incomplete = index.counts.incomplete;
  let running = index.counts.running;
  let replayFrom = changedFrom;
  const restoreTrailingCounts = () => {
    failed = 0;
    incomplete = 0;
    running = 0;
    for (let position = groups.length - 1; position >= 0; position--) {
      const group = groups[position]!;
      if (group.kind !== "agentActivity") continue;
      for (const item of group.items) {
        if (item.status === "failed") failed += 1;
        else if (item.status === "incomplete") incomplete += 1;
        else if (item.status === "running") running += 1;
      }
      groups[position] = { ...group, ...activityGroupSummary(group.items) };
      break;
    }
  };

  const latest = latestProviderPart(sourceParts);
  const tailChanged = changedFrom >= oldLength - 1;
  const oldTailId = index.parts[oldLength - 1]?.id;
  const tailCandidate = groups.at(-1);
  const droppedCandidate = tailCandidate?.kind === "agentActivity" ? tailCandidate.items.at(-1) : undefined;
  const replacementSource = changedFrom === oldLength - 1 ? sourceParts[oldLength - 1] : undefined;
  const replaceTail = Boolean(tailChanged && changedFrom === oldLength - 1 && tailCandidate?.kind === "agentActivity"
    && droppedCandidate && replacementSource && droppedCandidate.id === replacementSource.id
    && droppedCandidate.kind === replacementSource.kind
    && (replacementSource.kind !== "reasoning" || (replacementSource.text ?? "").trim().length > 0)
    && joinsActivity(droppedCandidate, replacementSource)
    && visible(normalize(replacementSource),
      active && replacementSource.id === latest?.id && replacementSource.status === "running"));
  let droppedTail: PresentedPart | null = null;
  if (tailChanged && changedFrom === oldLength - 1) {
    if (!replaceTail) {
      const tail = groups.at(-1);
      if (tail?.kind === "agentActivity") {
        const dropped = tail.items.at(-1);
        if (dropped && dropped.id === oldTailId) {
          const items = tail.items.slice(0, -1);
          if (dropped.status === "failed") failed = Math.max(0, failed - 1);
          else if (dropped.status === "incomplete") incomplete = Math.max(0, incomplete - 1);
          else if (dropped.status === "running") running = Math.max(0, running - 1);
          if (!items.length) {
            groups.pop();
            restoreTrailingCounts();
          } else {
            groups[groups.length - 1] = { ...tail, items, status: statusOf(failed, incomplete, running),
              ...activityGroupSummary(items) };
          }
        }
      } else if (tail?.kind === "part" && tail.part.id === oldTailId) {
        groups.pop();
      }
      if (groupStarts.length > groups.length) groupStarts.length = groups.length;
    }
  } else if (!tailChanged) {
    let owner = -1;
    for (let position = 0; position < groupStarts.length; position++) {
      if (groupStarts[position]! <= changedFrom) owner = position; else break;
    }
    if (owner < 0) return null;
    replayFrom = groupStarts[owner]!;
    previousItems = new Map<string, PresentedPart>();
    for (let position = owner; position < previous.groups.length; position++) {
      const group = previous.groups[position]!;
      if (group.kind === "agentActivity") for (const item of group.items) previousItems.set(item.id, item);
      else if (group.kind === "planActivity") for (const item of group.items) previousItems.set(item.id, item);
    }
    groups.length = owner;
    groupStarts.length = owner;
    failed = 0;
    incomplete = 0;
    running = 0;
    for (let position = groups.length - 1; position >= 0; position--) {
      const retained = groups[position]!;
      if (retained.kind !== "agentActivity") continue;
      for (const item of retained.items) {
        if (item.status === "failed") failed += 1;
        else if (item.status === "incomplete") incomplete += 1;
        else if (item.status === "running") running += 1;
      }
      break;
    }
  }

  projectionMetrics.incremental += 1;
  projectionMetrics.visits += sourceParts.length - replayFrom;
  const currentLatest = active && latest?.status === "running" ? latestIndex(sourceParts, latest) : -1;
  if (currentLatest >= 0 && currentLatest < replayFrom) return null;
  if (index.currentIndex !== null && index.currentIndex < replayFrom
    && (currentLatest !== index.currentIndex || !active)) {
    let owner = -1;
    for (let position = 0; position < groupStarts.length; position++) {
      if (groupStarts[position]! <= index.currentIndex) owner = position; else break;
    }
    const group = groups[owner];
    const tail = group?.kind === "agentActivity" ? group.items.at(-1) : undefined;
    if (group?.kind === "agentActivity" && tail && tail.id === index.parts[index.currentIndex]?.id) {
      const kept = truncateDisplayArray(group.items, group.items.length - 1);
      const demoted: PresentedPart = { ...tail, current: false };
      const demotedSummary = updateActivityItem(group.items, group.items.length - 1, demoted);
      if (visible(demoted)) {
        const lastTool = group.lastTool === tail ? demoted : group.lastTool;
        const lastReasoning = group.lastReasoning === tail ? demoted : group.lastReasoning;
        const genericCover = group.genericCover === tail ? demoted : group.genericCover;
        const activeTool = group.activeTool === tail ? demoted : group.activeTool;
        groups[owner] = { ...group, items: demotedSummary,
          activeCount: group.activeCount - (activeItem(tail) ? 1 : 0),
          runningCount: group.runningCount - (tail.current === true && tail.status === "running" ? 1 : 0),
          detailCount: group.detailCount,
          lastTool, lastReasoning, genericCover, activeTool,
          staticCover: activityStaticCover(lastTool, lastReasoning, genericCover),
          cover: activityCover(lastTool, lastReasoning, genericCover, activeTool) };
      } else {
        if (tail.status === "failed") failed = Math.max(0, failed - 1);
        else if (tail.status === "incomplete") incomplete = Math.max(0, incomplete - 1);
        else if (tail.status === "running") running = Math.max(0, running - 1);
        if (kept.length) {
          groups[owner] = { ...group, items: kept, status: owner === groups.length - 1 ? statusOf(failed, incomplete, running)
            : kept.some(item => item.status === "failed") ? "failed"
            : kept.some(item => item.status === "incomplete") ? "incomplete"
              : kept.some(item => item.status === "running") ? "running" : "complete", ...activityGroupSummary(kept) };
        } else {
          const wasTrailing = owner === groups.length - 1;
          groups.splice(owner, 1);
          groupStarts.splice(owner, 1);
          if (wasTrailing) restoreTrailingCounts();
          else { failed = 0; incomplete = 0; running = 0; }
        }
      }
    }
  }
  let workingTail: PresentedPart[] | null = null;
  for (let position = replayFrom; position < sourceParts.length; position++) {
    const part = normalize(sourceParts[position]!);
    if (byId) byId.set(part.id, part);
    if (part.kind !== "toolCall" && part.kind !== "reasoning") {
      const old = oldGroups.get(part.id);
      groups.push(old?.kind === "part" && old.part === part ? old : { kind: "part", part });
      groupStarts.push(position);
      workingTail = null;
      continue;
    }
    const current = active && part.id === latest?.id && part.status === "running";
    if (!visible(part, current)) continue;
    const parentToolName = parentActivityTitle(part, byId);
    const oldPart = previousItems?.get(part.id);
    const projected: PresentedPart = oldPart && projectedSources.get(oldPart) === part
      && oldPart.current === current && (oldPart.parentToolName ?? null) === parentToolName
      ? oldPart : { ...part, current, ...(parentToolName ? { parentToolName } : {}) };
    projectedSources.set(projected, part);
    const tail = groups.at(-1);
    const tailItem = workingTail ? workingTail.at(-1) : tail?.kind === "agentActivity" ? tail.items.at(-1) : undefined;
    if (tail?.kind === "agentActivity" && tailItem && joinsActivity(tailItem, part)) {
      if (!workingTail) workingTail = tail.items;
      const replace = replaceTail && position === oldLength - 1 && !droppedTail;
      if (replace) droppedTail = tail.items.at(-1) ?? null;
      workingTail = updateActivityItem(workingTail, replace ? workingTail.length - 1 : workingTail.length, projected);
      const removed = droppedTail;
      if (removed) {
        if (removed.status === "failed") failed = Math.max(0, failed - 1);
        else if (removed.status === "incomplete") incomplete = Math.max(0, incomplete - 1);
        else if (removed.status === "running") running = Math.max(0, running - 1);
      }
      if (projected.status === "failed") failed += 1;
      else if (projected.status === "incomplete") incomplete += 1;
      else if (projected.status === "running") running += 1;
      const previousGroup = groups[groups.length - 1] as ActivityGroup;
      const lastTool = projected.kind === "toolCall" ? projected
        : removed && previousGroup.lastTool === removed ? null : previousGroup.lastTool;
      const lastReasoning = projected.kind === "reasoning" && (projected.text ?? "").trim()
        ? projected : removed && previousGroup.lastReasoning === removed ? null : previousGroup.lastReasoning;
      const genericCover = activeItem(projected) ? projected
        : removed && previousGroup.genericCover === removed ? projected
          : !previousGroup.genericCover || !activeItem(previousGroup.genericCover) ? projected : previousGroup.genericCover;
      const activeTool = isActiveSideEffect(projected) ? projected
        : removed && previousGroup.activeTool === removed ? latestActiveSideEffect(workingTail) : previousGroup.activeTool;
      groups[groups.length - 1] = {
        ...previousGroup, items: workingTail, status: statusOf(failed, incomplete, running),
        activeCount: previousGroup.activeCount - (removed && activeItem(removed) ? 1 : 0) + (activeItem(projected) ? 1 : 0),
        runningCount: previousGroup.runningCount
          - (removed && removed.current === true && removed.status === "running" ? 1 : 0)
          + (projected.current === true && projected.status === "running" ? 1 : 0),
        detailCount: previousGroup.detailCount - (removed && activityHasDetail(removed) ? 1 : 0)
          + (activityHasDetail(projected) ? 1 : 0),
        lastTool, lastReasoning, genericCover, activeTool,
        staticCover: activityStaticCover(lastTool, lastReasoning, genericCover),
        cover: activityCover(lastTool, lastReasoning, genericCover, activeTool),
      };
      droppedTail = null;
    } else {
      failed = 0;
      incomplete = 0;
      running = 0;
      if (projected.status === "failed") failed = 1;
      else if (projected.status === "incomplete") incomplete = 1;
      else if (projected.status === "running") running = 1;
      groups.push({ kind: "agentActivity", id: `activity:${part.id}`, items: [projected], status: part.status,
        ...activityGroupSummary([projected]) });
      groupStarts.push(position);
      workingTail = null;
    }
  }

  const windowStart = event.partWindow?.start ?? 0;
  if (windowStart > 0) {
    const first = sourceParts[0];
    const continuing = groups.findIndex((group): group is ActivityGroup =>
      group.kind === "agentActivity" && group.items[0]?.id === first?.id);
    if (continuing >= 0 && groups[continuing]!.kind === "agentActivity" && groups[continuing]!.status !== "failed") {
      groups[continuing] = { ...groups[continuing]!, status: "unknown" } as ActivityGroup;
    }
  }

  finalizeCoverLiveness(groups, active);
  for (const group of groups) if (group.kind === "agentActivity") primeDisplayArray(group.items);
  return {
    groups,
    processIds: collectProcessIds(groups, event, turn),
    index: { parts: sourceParts, groupStarts, counts: { failed, incomplete, running }, hasPlan: false, byId, currentIndex: active && latest?.status === "running" ? latestIndex(sourceParts, latest) : null },
  };
}
