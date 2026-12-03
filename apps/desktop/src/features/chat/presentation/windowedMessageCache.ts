import type { AgentTurn, SessionEvent } from "../../../types/session";
import type { TimelineEvent } from "../interactionTimeline";
import type { PresentedGroup } from "./contract";
import { MessagePresentationCache } from "./messageCache";
import { presentationWorkMetrics } from "./workMetrics";

type Converter<T> = (event: SessionEvent, groups: PresentedGroup[]) => T;
type Owner = { source: SessionEvent; segments: TimelineEvent[]; revision: number };
type Materialized<T> = { cache: MessagePresentationCache<T>; revision: number; segments: Set<string> };
const MAX_OWNERS = 32;

export class WindowedMessageCache<T> {
  private owners = new Map<string, Owner>();
  private ownersBySegment = new Map<string, string>();
  private materialized = new Map<string, Materialized<T>>();
  private turns = new Map<string, AgentTurn>();
  private adapter = "";
  private runningEventId: string | null = null;
  private serial = 0;

  constructor(private readonly convert: Converter<T>) {}

  reconcile(events: TimelineEvent[], turns: Map<string, AgentTurn>, adapter: string,
    runningEventId: string | null, originals: SessionEvent[] = events): TimelineEvent[] {
    const sources = new Map(originals.map(event => [event.eventId, event]));
    const groups = new Map<string, TimelineEvent[]>();
    for (const segment of events) {
      const owner = segment.presentationOwnerEventId ?? segment.eventId;
      const group = groups.get(owner) ?? [];
      group.push(segment);
      groups.set(owner, group);
    }
    const previousAdapter = this.adapter;
    const previousRunningEventId = this.runningEventId;
    const previousTurns = this.turns;
    this.turns = turns;
    this.adapter = adapter;
    this.runningEventId = runningEventId;
    const nextOwners = new Map<string, Owner>();
    const nextSegments = new Map<string, string>();
    for (const [id, segments] of groups) {
      const source = sources.get(id) ?? segments[0]!;
      const previous = this.owners.get(id);
      const sameSegments = previous && previous.segments.length === segments.length
        && previous.segments.every((segment, index) => segment === segments[index]);
      const unchanged = previous && previous.source === source && sameSegments
        && previousAdapter === adapter && (previousRunningEventId === id) === (runningEventId === id)
        && previousTurns.get(id) === turns.get(id);
      nextOwners.set(id, unchanged ? previous : { source, segments, revision: ++this.serial });
      for (const segment of segments) nextSegments.set(segment.eventId, id);
    }
    for (const id of this.materialized.keys()) if (!nextOwners.has(id)) this.materialized.delete(id);
    this.owners = nextOwners;
    this.ownersBySegment = nextSegments;
    return events;
  }

  reconcileOwner(owner: string, source: SessionEvent, segments: readonly TimelineEvent[],
    turns: Map<string, AgentTurn>, adapter: string, runningEventId: string | null): TimelineEvent[] {
    const oldSegments = this.owners.get(owner)?.segments ?? [];
    for (const segment of oldSegments) this.ownersBySegment.delete(segment.eventId);
    this.turns = turns;
    this.adapter = adapter;
    this.runningEventId = runningEventId;
    const grouped = new Map<string, TimelineEvent[]>();
    for (const segment of segments) {
      const id = segment.presentationOwnerEventId ?? segment.eventId;
      const group = grouped.get(id) ?? [];
      group.push(segment);
      grouped.set(id, group);
      this.ownersBySegment.set(segment.eventId, id);
    }
    for (const [id, group] of grouped) {
      this.owners.set(id, { source: id === owner ? source : group[0]!, segments: group, revision: ++this.serial });
    }
    if (!grouped.has(owner)) { this.owners.delete(owner); this.materialized.delete(owner); }
    return [...segments];
  }

  private read(ownerId: string, segmentId: string): Materialized<T> | undefined {
    const owner = this.owners.get(ownerId);
    if (!owner) return undefined;
    let entry = this.materialized.get(ownerId);
    if (!entry) entry = { cache: new MessagePresentationCache(this.convert), revision: -1, segments: new Set() };
    presentationWorkMetrics.presentationRevisionChecks += 1;
    const changed = entry.revision !== owner.revision;
    if (changed) {
      const current = new Set(owner.segments.map(segment => segment.eventId));
      for (const id of entry.segments) if (!current.has(id)) entry.segments.delete(id);
    }
    const needsSegment = !entry.segments.has(segmentId);
    if (needsSegment) {
      entry.segments.add(segmentId);
      if (entry.segments.size > MAX_OWNERS) entry.segments.delete(entry.segments.values().next().value!);
    }
    if (changed || needsSegment) {
      if (presentationWorkMetrics.projectedOwners.length < 2048) presentationWorkMetrics.projectedOwners.push(ownerId);
      entry.cache.reconcile(owner.segments, this.turns, this.adapter, this.runningEventId, [owner.source], entry.segments);
      entry.revision = owner.revision;
    }
    this.materialized.delete(ownerId);
    this.materialized.set(ownerId, entry);
    if (this.materialized.size > MAX_OWNERS) this.materialized.delete(this.materialized.keys().next().value!);
    return entry;
  }

  projection(eventId: string) {
    const owner = this.ownersBySegment.get(eventId);
    return owner ? this.read(owner, eventId)?.cache.projection(eventId) : undefined;
  }

  copyText(ownerId: string): string {
    const segment = this.owners.get(ownerId)?.segments[0];
    return segment ? this.read(ownerId, segment.eventId)?.cache.copyText(ownerId) ?? "" : "";
  }

  message(event: SessionEvent): T {
    const owner = this.ownersBySegment.get(event.eventId);
    const entry = owner ? this.read(owner, event.eventId) : undefined;
    if (!entry) return this.convert(event, []);
    const source = this.owners.get(owner!)?.segments.find(segment => segment.eventId === event.eventId);
    return entry.cache.message(source ?? event);
  }
}

const scopes = new WeakMap<object, WindowedMessageCache<unknown>>();

export function windowedCacheForScope<T>(scope: object, convert: Converter<T>): WindowedMessageCache<T> {
  let cache = scopes.get(scope);
  if (!cache) {
    cache = new WindowedMessageCache(convert) as WindowedMessageCache<unknown>;
    scopes.set(scope, cache);
  }
  return cache as WindowedMessageCache<T>;
}
