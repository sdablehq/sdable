import { sameTurn } from "./sessionIndexInputs";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import type { PresentedGroup } from "./contract.ts";
import { projectEvent } from "./projectEvent.ts";
import { clearPresentationChange, presentationChangedFrom } from "../../projects/chatEventProjection.ts";
import { projectSegment, projectSteeringRegion } from "./projectSegment.ts";
import type { TimelineEvent } from "../interactionTimeline.ts";
import { presentationWorkMetrics } from "./workMetrics.ts";

type Projection = ReturnType<typeof projectEvent>;
type Converter<T> = (event: SessionEvent, groups: PresentedGroup[]) => T;

type Entry<T> = {
  source: TimelineEvent;
  event: TimelineEvent;
  turn: AgentTurn | undefined;
  adapter: string;
  active: boolean;
  projection: Projection;
  converted: T;
};

function sameEvent(a: TimelineEvent, b: TimelineEvent): boolean {
  return a === b || ((a.presentationOwnerEventId !== undefined || b.presentationOwnerEventId !== undefined || a.liveRevision === b.liveRevision)
    && a.eventId === b.eventId && a.kind === b.kind && a.content === b.content
    && (a.images ?? []).length === (b.images ?? []).length
    && (a.images ?? []).every((image, index) => image === b.images?.[index])
    && a.sequence === b.sequence && a.source === b.source && a.providerTurnId === b.providerTurnId && a.providerTurns === b.providerTurns && a.providerDurationMs === b.providerDurationMs
    && a.steeringBoundary === b.steeringBoundary
    && a.inputPositionUnverified === b.inputPositionUnverified
    && a.interrupted === b.interrupted && a.replacesEventId === b.replacesEventId
    && a.partWindow?.start === b.partWindow?.start && a.partWindow?.total === b.partWindow?.total
    && a.contentRange === b.contentRange && a.imageRanges === b.imageRanges
    && a.presentationOwnerEventId === b.presentationOwnerEventId && a.presentationLastSegment === b.presentationLastSegment
    && a.presentationFirstSegment === b.presentationFirstSegment && a.presentationRegionId === b.presentationRegionId
    && a.presentationEndsAfterPartId === b.presentationEndsAfterPartId
    && a.parts.length === b.parts.length && a.parts.every((part, index) => part === b.parts[index]));
}


export class MessagePresentationCache<T> {
  private entries = new Map<string, Entry<T>>();
  private originals = new Map<string, Omit<Entry<T>, "converted" | "event">>();
  private convertedByEvent = new WeakMap<SessionEvent, T>();
  private segmentsByOwner = new Map<string, string[]>();
  private regions = new Map<string, TimelineEvent[]>();
  private readonly convert: Converter<T>;

  constructor(convert: Converter<T>) { this.convert = convert; }

  private convertEvent(source: SessionEvent, groups: PresentedGroup[]): T {
    presentationWorkMetrics.conversions += 1;
    return this.convert(source, groups);
  }

  reconcile(events: TimelineEvent[], turns: Map<string, AgentTurn>, adapter: string, runningEventId: string | null, originals: SessionEvent[] = events, selectedIds?: ReadonlySet<string>): TimelineEvent[] {
    presentationWorkMetrics.reconcileFull += 1;
    presentationWorkMetrics.reconcileVisits += events.length;
    const nextOriginals = new Map<string, Omit<Entry<T>, "converted" | "event">>();
    for (const source of originals) {
      const turn = turns.get(source.eventId);
      const active = source.eventId === runningEventId;
      const old = this.originals.get(source.eventId);
      const changedFrom = presentationChangedFrom(source);
      if (changedFrom !== undefined) clearPresentationChange(source);
      nextOriginals.set(source.eventId, old && changedFrom === undefined && sameEvent(old.source, source) && sameTurn(old.turn, turn)
        && old.adapter === adapter && old.active === active ? old
        : { source, turn, active, adapter, projection: projectEvent(source, turn, adapter, active, old?.projection, changedFrom) });
    }
    const regions = new Map<string, TimelineEvent[]>();
    for (const source of events) if (source.presentationRegionId) {
      const members = regions.get(source.presentationRegionId) ?? [];
      members.push(source);
      regions.set(source.presentationRegionId, members);
    }
    const regionProjections = new Map<string, Projection>();
    const unchangedRegions = new Set<string>();
    for (const [regionId, members] of regions) {
      if (selectedIds && !members.some(member => selectedIds.has(member.eventId))) continue;
      const ownerId = members[0]!.presentationOwnerEventId!;
      const original = nextOriginals.get(ownerId)!;
      const previous = this.regions.get(regionId);
      if (original === this.originals.get(ownerId) && previous && previous.length === members.length
        && previous.every((member, index) => sameEvent(member, members[index]!))) unchangedRegions.add(regionId);
      if (unchangedRegions.has(regionId) && members.every(member => (selectedIds && !selectedIds.has(member.eventId)) || this.entries.has(member.eventId))) continue;
      regionProjections.set(regionId, projectSteeringRegion(original.source, members, original.projection, original.turn, adapter, original.active));
    }
    const next = new Map<string, Entry<T>>();
    const projected = events.map(source => {
      if (selectedIds && !selectedIds.has(source.eventId)) return source;
      const ownerId = source.presentationOwnerEventId ?? source.eventId;
      const original = nextOriginals.get(ownerId)!;
      const turn = turns.get(ownerId);
      const active = ownerId === runningEventId;
      const old = this.entries.get(source.eventId);
      if (old && (!source.presentationRegionId || unchangedRegions.has(source.presentationRegionId)) && sameEvent(old.source, source) && sameTurn(old.turn, turn)
        && old.adapter === adapter && old.active === active && original === this.originals.get(ownerId)) {
        next.set(source.eventId, old);
        return old.event;
      }
      const whole = source.presentationRegionId ? regionProjections.get(source.presentationRegionId)! : original.projection;
      const projection = projectSegment(source, whole, old?.projection);
      const groupsUnchanged = old?.projection.groups.length === projection.groups.length
        && projection.groups.every((group, index) => group === old.projection.groups[index]);
      const contentUnchanged = old && sameEvent(old.source, source);
      const converted = old && groupsUnchanged && contentUnchanged ? old.converted : this.convertEvent(source, projection.groups);
      const event = old && contentUnchanged && groupsUnchanged && sameTurn(old.turn, turn) && old.adapter === adapter && old.active === active
        ? old.event : old && contentUnchanged ? { ...source } : source;
      next.set(source.eventId, { source, event, turn, adapter, active, projection, converted });
      this.convertedByEvent.set(event, converted);
      return event;
    });
    const segments = new Map<string, string[]>();
    for (const source of events) {
      const owner = source.presentationOwnerEventId ?? source.eventId;
      const list = segments.get(owner) ?? [];
      list.push(source.eventId);
      segments.set(owner, list);
    }
    this.entries = next;
    this.originals = nextOriginals;
    this.segmentsByOwner = segments;
    this.regions = regions;
    return projected;
  }

  reconcileOwner(owner: string, source: SessionEvent, segments: readonly TimelineEvent[],
    turns: Map<string, AgentTurn>, adapter: string, runningEventId: string | null): TimelineEvent[] | null {
    this.regions.clear();
    const previous = this.originals.get(owner);
    if (previous && previous.adapter !== adapter) return null;
    const turn = turns.get(owner);
    const active = owner === runningEventId;
    const changedFrom = presentationChangedFrom(source);
    if (changedFrom !== undefined) clearPresentationChange(source);
    const hasRegion = segments.some(segment => segment.presentationRegionId);
    const projection = projectEvent(source, turn, adapter, active, previous?.projection, hasRegion ? undefined : changedFrom);
    const regionProjections = new Map<string, Projection>();
    if (hasRegion) {
      const byRegion = new Map<string, TimelineEvent[]>();
      for (const segment of segments) {
        if (!segment.presentationRegionId) continue;
        const members = byRegion.get(segment.presentationRegionId) ?? [];
        members.push(segment);
        byRegion.set(segment.presentationRegionId, members);
      }
      for (const [regionId, members] of byRegion) {
        regionProjections.set(regionId, projectSteeringRegion(source, members, projection, turn, adapter, active));
      }
    }
    const wholeFor = (segment: TimelineEvent): Projection => segment.presentationRegionId
      ? regionProjections.get(segment.presentationRegionId) ?? projection
      : projection;
    this.originals.set(owner, { source, turn, active, adapter, projection });
    const oldIds = this.segmentsByOwner.get(owner) ?? [];
    const nextIds = segments.map(segment => segment.eventId);
    for (const id of oldIds) if (!nextIds.includes(id)) this.entries.delete(id);
    const projected: TimelineEvent[] = [];
    for (const segment of segments) {
      const old = this.entries.get(segment.eventId);
      const segmentOwner = segment.presentationOwnerEventId ?? segment.eventId;
      const inlineOwner = segmentOwner !== owner;
      const inlineTurn = inlineOwner ? turns.get(segment.eventId) : turn;
      const inlineActive = inlineOwner ? segment.eventId === runningEventId : active;
      const inlinePrevious = inlineOwner ? this.originals.get(segment.eventId) : previous;
      const inlineChangedFrom = inlineOwner ? presentationChangedFrom(segment) : changedFrom;
      if (inlineOwner && inlineChangedFrom !== undefined) clearPresentationChange(segment);
      const segmentProjection = inlineOwner
        ? projectEvent(segment, inlineTurn, adapter, inlineActive, inlinePrevious?.projection, inlineChangedFrom)
        : projectSegment(segment, wholeFor(segment), old?.projection);
      if (inlineOwner) this.originals.set(segment.eventId, { source: segment, turn: inlineTurn, active: inlineActive, adapter, projection: segmentProjection });
      const groupsUnchanged = old?.projection.groups.length === segmentProjection.groups.length
        && segmentProjection.groups.every((group, index) => group === old.projection.groups[index]);
      const contentUnchanged = old !== undefined && sameEvent(old.source, segment);
      const converted = old && groupsUnchanged && contentUnchanged ? old.converted : this.convertEvent(segment, segmentProjection.groups);
      const sourceEvent = old && contentUnchanged && groupsUnchanged && sameTurn(old.turn, inlineTurn)
        && old.adapter === adapter && old.active === inlineActive ? old.event : old && contentUnchanged ? { ...segment } : segment;
      this.entries.set(segment.eventId, { source: segment, event: sourceEvent, turn: inlineTurn, adapter, active: inlineActive, projection: segmentProjection, converted });
      this.convertedByEvent.set(sourceEvent, converted);
      projected.push(sourceEvent);
    }
    this.segmentsByOwner.set(owner, nextIds);
    return projected;
  }

  projection(eventId: string): Projection | undefined { return this.entries.get(eventId)?.projection; }
  copyText(ownerEventId: string): string {
    const original = this.originals.get(ownerEventId);
    if (!original) return "";
    if (!original.source.parts.length) return original.source.content;
    return original.projection.groups.flatMap(group => group.kind === "part" && group.part.kind === "text" ? [group.part.text] : []).join("\n\n");
  }
  message(event: SessionEvent): T {
    const prior = this.convertedByEvent.get(event);
    if (prior !== undefined) return prior;
    const cached = this.entries.get(event.eventId);
    return cached?.event === event ? cached.converted : this.convertEvent(event, cached?.projection.groups ?? []);
  }
}
