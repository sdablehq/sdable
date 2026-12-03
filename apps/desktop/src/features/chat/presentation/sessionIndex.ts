import { MessageDirectoryOwner } from "./messageDirectory";
import { turnMetadataFrame, turnMetadataOwners } from "./sessionTurnMetadata";
import { primeDisplayArray, updateDisplayArray } from "../../projects/history/persistentDisplayArray";
import { historyWorkMetrics } from "../../projects/history/historyWorkMetrics";
import type { ActionExecution } from "../../../types/action";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import type { Projection } from "./projectEvent.ts";
import {
  buildInteractionMetadata, buildInteractionTimeline, interactionContinuationIds, interactionPlacements,
  isInteractionResponseEvent, projectGovernanceTimeline, resegmentOwner, responseAnchor, revisionTimelinePresentation,
  type InteractionTimelineIndex, type TimelineEvent,
} from "../interactionTimeline.ts";
import { MessagePresentationCache } from "./messageCache.ts";
import { WindowedMessageCache, windowedCacheForScope } from "./windowedMessageCache";
import { sameArray, sameAnchors, sameInsertions, stableInputs, anchorSignatures, insertionSignatures, cutSignature, groupAnchors, turnMap, type SessionInsertion, type SessionPresentationInputs } from "./sessionIndexInputs";
export type { SessionInsertion, SessionPresentationInputs } from "./sessionIndexInputs";
import type { PresentedGroup } from "./contract.ts";
import { clearPresentationEventsChanges, presentationEventsChanges, presentationChangedFrom, type ChatEventsChange } from "../../projects/chatEventProjection.ts";
import { presentationWorkMetrics, presentationLookup } from "./workMetrics.ts";
import { assembleOwnerBlocks, buildOwnerBlocks, replaceOwnerBlock, appendOwnerBlocks, appendTimelineEvents, buildTimelineInsertions, projectOwnerInsertions } from "./sessionTimeline";
import { collectSessionAnchors } from "./sessionAnchors";


type Governance = ReturnType<typeof projectGovernanceTimeline>;
type Placements = ReturnType<typeof interactionPlacements>;
type Converter<T> = (event: SessionEvent, groups: PresentedGroup[]) => T;

export class SessionPresentationIndex<T> {
  private scope = "";
  private inputs: SessionPresentationInputs | null = null;
  private turns = new Map<string, AgentTurn>();
  private cache: MessagePresentationCache<T> | WindowedMessageCache<T>;
  private governance: Governance = { events: [], unplaced: [], transcriptResponses: [] };
  private presentedIndex = new Map<string, number>();
  private placements: Placements = new Map();
  private continuations = new Set<string>();
  private interaction: InteractionTimelineIndex | null = null;
  private timeline: TimelineEvent[] = [];
  private presented: TimelineEvent[] = [];
  private ownerOrder: string[] = [];
  private blocks = new Map<string, TimelineEvent[]>();
  private blockSources = new Map<string, SessionEvent>();
  private eventById = new Map<string, TimelineEvent>();
  private sourceById = new Map<string, SessionEvent>();
  private presentedOwners = new Set<string>();
  private firstAssistantByOwner = new Map<string, string>();
  private ownerByMessageId = new Map<string, string>();
  private executionByPartId = new Map<string, ActionExecution | undefined>();
  private executionParts = new Map<string, { owner: string; partId: string }[]>();
  private insertionsByMessage = new Map<string, readonly SessionInsertion[]>();
  private externalAnchorOwners = new Set<string>();
  private responseAnchorOwners = new Set<string>();
  private steeringOwners = new Set<string>();
  private directoryOwner = new MessageDirectoryOwner();
  get messageDirectory() { return this.directoryOwner.current; }
  private version = 0;
  get messageRenderVersion(): number { return this.directoryOwner.messageRenderVersion; }
  private contentRevision = 0;
  private changedSlots: number[] = [];
  get contentVersion(): number { return this.contentRevision; }
  get changedTimelineSlots(): readonly number[] { return this.changedSlots; }
  private readonly convert: Converter<T>;

  constructor(convert: Converter<T>, private readonly windowed = false, private readonly retainedScope?: object) {
    this.convert = convert;
    this.cache = windowed ? new WindowedMessageCache(convert) : new MessagePresentationCache(convert);
  }

  get structureVersion(): number { return this.version; }
  projection(eventId: string): Projection | undefined { return this.cache.projection(eventId); }
  copyText(ownerEventId: string): string { return this.cache.copyText(ownerEventId); }
  message(event: SessionEvent): T { return this.cache.message(event); }
  get events(): TimelineEvent[] { return this.presented; }
  get governanceTimeline(): Governance { return this.governance; }
  get placementMap(): Placements { return this.placements; }
  get continuationIds(): ReadonlySet<string> { return this.continuations; }
  get messageById(): ReadonlyMap<string, TimelineEvent> { return this.eventById; }
  isInputPositionUnverified(event: TimelineEvent): boolean {
    return Boolean(event.inputPositionUnverified
      || (event.kind === "userMessage" && event.steeringBoundary && this.blocks.has(event.eventId)));
  }
  sourceEvent(eventId: string): SessionEvent | undefined { return presentationLookup(this.sourceById, eventId); }
  firstMessageId(ownerId: string): string | undefined { return presentationLookup(this.firstAssistantByOwner, ownerId); }
  segmentsForOwner(ownerId: string): readonly TimelineEvent[] { return presentationLookup(this.blocks, ownerId) ?? []; }
  hasOwner(ownerId: string): boolean { return this.presentedOwners.has(ownerId); }
  get ownerByMessage(): ReadonlyMap<string, string> { return this.ownerByMessageId; }
  isMessageRunning(id: string): boolean {
    return presentationLookup(this.ownerByMessageId, id) === this.inputs?.runningEventId;
  }
  get executions(): ReadonlyMap<string, ActionExecution | undefined> { return this.executionByPartId; }
  get insertionsForMessage(): ReadonlyMap<string, readonly SessionInsertion[]> { return this.insertionsByMessage; }
  get timelineEvents(): TimelineEvent[] { return this.timeline; }

  update(inputs: SessionPresentationInputs): this {
    this.changedSlots = [];
    this.directoryOwner.begin(this.version);
    const result = this.updateCurrent(inputs);
    this.directoryOwner.publish(this.presented, this.version);
    if (this.changedSlots.length) this.contentRevision += 1;
    clearPresentationEventsChanges(inputs.events as SessionEvent[]);
    return result;
  }

  private updateCurrent(inputs: SessionPresentationInputs): this {
    if (inputs.scope !== this.scope) return this.rebuild(inputs);
    const turnFrame = this.inputs && turnMetadataFrame(this.inputs, inputs);
    if (turnFrame && this.advanceTurns(turnFrame, presentationEventsChanges(inputs.events as SessionEvent[]))) this.inputs = turnFrame;
    if (this.inputs && stableInputs(this.inputs, inputs)) { this.inputs = inputs; return this; }
    if (this.inputs && this.advance(inputs)) { this.inputs = inputs; return this; }
    if (this.inputs && this.advanceExecutions(inputs)) { this.inputs = inputs; return this; }
    if (this.inputs && this.advanceStructural(inputs)) { this.inputs = inputs; return this; }
    if (this.inputs && this.syncStructure(inputs)) { this.inputs = inputs; return this; }
    return this.rebuild(inputs);
  }

  private rebuild(inputs: SessionPresentationInputs): this {
    this.directoryOwner.invalidate();
    const scopeChanged = inputs.scope !== this.scope;
    this.scope = inputs.scope;
    this.inputs = inputs;
    this.turns = turnMap(inputs);
    if (scopeChanged) this.cache = this.windowed ? this.retainedScope ? windowedCacheForScope(this.retainedScope, this.convert) : new WindowedMessageCache(this.convert) : new MessagePresentationCache(this.convert);
    presentationWorkMetrics.governanceBuilds += 1;
    presentationWorkMetrics.placementBuilds += 1;
    this.governance = projectGovernanceTimeline([...inputs.events], [...inputs.governanceEvents]);
    this.presentedIndex = new Map(this.governance.events.map((event, index) => [event.eventId, index]));
    const requests = [...inputs.requests];
    this.placements = interactionPlacements(inputs.sessionId, [...inputs.events], [...inputs.governanceEvents], requests, [...this.turns.values()]);
    this.continuations = interactionContinuationIds(inputs.sessionId, [...inputs.events], requests, [...this.turns.values()]);
    presentationWorkMetrics.timelineBuilds += 1;
    const interaction = buildInteractionTimeline(this.governance.events, inputs.boundaries, this.placements);
    const anchoredTimeline = revisionTimelinePresentation(interaction.timeline, inputs.revisionAnchors);
    this.presented = this.cache.reconcile(anchoredTimeline, this.turns, inputs.adapter, inputs.runningEventId, this.governance.events);
    primeDisplayArray(this.governance.events);
    this.timeline = this.presented;
    {
      const copied = historyWorkMetrics.slotsCopied;
      primeDisplayArray(this.timeline);
      presentationWorkMetrics.timelineEntriesCopied += historyWorkMetrics.slotsCopied - copied;
    }
    const presentedById = new Map(this.presented.map(event => [event.eventId, event]));
    this.interaction = {
      ...interaction,
      timeline: this.presented,
      segmentsByOwner: new Map([...interaction.segmentsByOwner].map(([owner, segments]) =>
        [owner, segments.map(segment => presentationLookup(presentedById, segment.eventId) ?? segment)])),
    };
    const { blocks, order, firstAssistant } = buildOwnerBlocks(this.timeline, interaction);
    this.blocks = blocks;
    this.ownerOrder = order;
    this.firstAssistantByOwner = firstAssistant;
    this.sourceById = new Map(inputs.events.map(event => [event.eventId, event]));
    this.blockSources = new Map(this.ownerOrder.map(owner => [owner,
      presentationLookup(this.sourceById, owner) ?? this.governance.events.find(event => event.eventId === owner)!]));
    this.rebuildMaps();
    this.rebuildAnchors(inputs);
    this.version += 1;
    return this;
  }

  private rebuildAnchors(inputs: SessionPresentationInputs): void {
    const anchors = collectSessionAnchors(this.interaction!, this.governance, inputs);
    this.responseAnchorOwners = anchors.response;
    this.steeringOwners = anchors.steering;
    this.externalAnchorOwners = anchors.external;
  }

  private advanceTurns(inputs: SessionPresentationInputs, bodyChanges: readonly ChatEventsChange[]): boolean {
    const owners = turnMetadataOwners(this.inputs!, inputs, this.turns);
    if (!owners) return false;
    let updated = 0;
    const dirty = new Set(bodyChanges.map(change => change.eventId));
    for (const owner of owners) {
      if (dirty.has(owner)) continue;
      const source = presentationLookup(this.sourceById, owner);
      if (!source || !this.blocks.has(owner)) continue;
      if (!this.replaceOwner(owner, source, inputs, source.parts.length)) { this.rebuild(inputs); return true; }
      presentationWorkMetrics.reconcileVisits += this.blocks.get(owner)!.length;
      updated++;
    }
    this.presented = this.timeline;
    presentationWorkMetrics.reconcileIncremental += updated;
    return true;
  }

  private advance(inputs: SessionPresentationInputs): boolean {
    const previous = this.inputs!;
    if (inputs.events === previous.events) return false;
    if (!sameArray(inputs.governanceEvents, previous.governanceEvents) || !sameArray(inputs.turns, previous.turns)
      || inputs.turn !== previous.turn || inputs.adapter !== previous.adapter
      || inputs.runningEventId !== previous.runningEventId || !sameArray(inputs.requests, previous.requests)
      || !sameAnchors(inputs.boundaries, previous.boundaries) || !sameAnchors(inputs.revisionAnchors, previous.revisionAnchors)
      || !sameInsertions(inputs.insertions, previous.insertions) || !sameArray(inputs.actionExecutions, previous.actionExecutions)
      || inputs.sessionId !== previous.sessionId) return false;
    const changes = presentationEventsChanges(inputs.events as SessionEvent[]);
    if (!changes.length || inputs.events.length !== previous.events.length || !this.interaction) return false;
    for (const change of changes) {
      if (change.appended) return false;
      const target = inputs.events[change.index];
      if (!target || target.eventId !== change.eventId || target.kind !== "assistantMessage") return false;
      if (this.interaction.ambiguous.has(change.eventId)) return false;
      if (this.steeringOwners.has(change.eventId)) return false;
      if (!change.textOnly && this.externalAnchorOwners.has(change.eventId)) return false;
      if (presentationLookup(this.presentedIndex, change.eventId) === undefined) return false;
    }
    presentationWorkMetrics.governanceReuses += 1;
    presentationWorkMetrics.placementReuses += 1;
    presentationWorkMetrics.reconcileIncremental += changes.length;
    let structural = false;
    let visits = 0;
    for (const change of changes) {
      const target = inputs.events[change.index]!;
      this.governance.events = updateDisplayArray(this.governance.events, presentationLookup(this.presentedIndex, change.eventId)!, target);
      const owner = change.eventId;
      const oldIds = (presentationLookup(this.blocks, owner) ?? []).map(segment => segment.eventId);
      const changedFrom = presentationChangedFrom(target);
      const resegment = resegmentOwner(target, this.interaction.cuts, inputs.revisionAnchors);
      if (!resegment) return false;
      const projected = this.cache.reconcileOwner(owner, target, resegment.anchored, this.turns,
        inputs.adapter, inputs.runningEventId);
      if (!projected) return false;
      visits += resegment.anchored.length;
      structural ||= projected.length !== oldIds.length
        || projected.some((segment, index) => segment.eventId !== oldIds[index]);
      this.replaceBlock(owner, projected);
      const previousSource = presentationLookup(this.sourceById, owner);
      this.interaction.assistant.set(owner, target);
      this.sourceById.set(owner, target);
      this.updateOwnerMaps(owner, oldIds, projected, previousSource, target, inputs.insertions, inputs.actionExecutions, changedFrom);
      this.blockSources.set(owner, target);
    }
    this.presented = this.timeline;
    presentationWorkMetrics.timelineReuses += changes.length;
    presentationWorkMetrics.reconcileVisits += visits;
    if (structural) {
      this.version += 1;
    }
    return true;
  }

  private replaceBlock(owner: string, segments: TimelineEvent[]): void {
    const patch = replaceOwnerBlock(this.timeline, this.blocks, this.interaction!, owner, segments);
    if (!patch) { this.blocks.set(owner, segments); this.timeline = this.reassemble(); return; }
    this.timeline = patch.timeline;
    this.directoryOwner.replaceFromPosition(patch.directoryFrom);
    this.changedSlots.push(...patch.changedSlots);
    if (patch.firstAssistant) this.firstAssistantByOwner.set(owner, patch.firstAssistant);
    else this.firstAssistantByOwner.delete(owner);
  }

  private advanceStructural(inputs: SessionPresentationInputs): boolean {
    const previous = this.inputs!;
    if (!this.interaction) return false;
    if (inputs.sessionId !== previous.sessionId || inputs.adapter !== previous.adapter
      || inputs.runningEventId !== previous.runningEventId) return false;
    if (!sameArray(inputs.governanceEvents, previous.governanceEvents) || !sameArray(inputs.turns, previous.turns)
      || inputs.turn !== previous.turn || !sameArray(inputs.actionExecutions, previous.actionExecutions)) return false;
    const changes = presentationEventsChanges(inputs.events as SessionEvent[]);
    const previousLength = previous.events.length;
    const nextLength = inputs.events.length;
    if (nextLength > previousLength) {
      if (changes.length && changes.every(change => change.appended && change.index >= previousLength)) {
        return this.applyAppend(inputs, inputs.events.slice(previousLength), changes);
      }
      const prefix = nextLength - previousLength;
      if (inputs.events.slice(prefix).every((event, index) => event === previous.events[index])) {
        return this.applyPrepend(inputs, inputs.events.slice(0, prefix), changes);
      }
      if (previousLength > 0 && inputs.events.slice(0, previousLength).every((event, index) => event === previous.events[index])) {
        return this.applyAppend(inputs, inputs.events.slice(previousLength), changes);
      }
      return false;
    }
    if (nextLength !== previousLength) return false;
    return this.applyInPlace(inputs, changes);
  }

  private canPrepend(inputs: SessionPresentationInputs, newEvents: readonly SessionEvent[], changes: readonly ChatEventsChange[]): boolean {
    const previous = this.inputs!;
    if (changes.some(change => change.index < newEvents.length)) return false;
    if (!sameArray(inputs.requests, previous.requests)
      || !sameAnchors(inputs.boundaries, previous.boundaries) || !sameAnchors(inputs.revisionAnchors, previous.revisionAnchors)
      || !sameInsertions(inputs.insertions, previous.insertions)) return false;
    const ids = new Set(newEvents.map(event => event.eventId));
    if (ids.size !== newEvents.length) return false;
    for (const event of newEvents) if (this.eventById.has(event.eventId) || this.externalAnchorOwners.has(event.eventId)) return false;
    for (const placement of this.placements.values()) if (placement.at === "unplaced") return false;
    for (const event of this.governance.unplaced) {
      const anchor = responseAnchor(event);
      if (anchor && ids.has(anchor.assistantEventId)) return false;
    }
    for (const request of inputs.requests) {
      if (ids.has(`user-input:${request.requestId}`)) return false;
      if (request.continuation?.turnId && ids.has(`user:${request.continuation.turnId}`)) return false;
    }
    for (const event of newEvents) {
      const anchor = responseAnchor(event);
      if (anchor && !ids.has(anchor.assistantEventId) && this.interaction!.assistant.has(anchor.assistantEventId)) return false;
      if (event.steeringBoundary && !ids.has(event.steeringBoundary.assistantEventId)
        && this.interaction!.assistant.has(event.steeringBoundary.assistantEventId)) return false;
    }
    return true;
  }

  private applyPrepend(inputs: SessionPresentationInputs, newEvents: readonly SessionEvent[], changes: readonly ChatEventsChange[]): boolean {
    if (!this.canPrepend(inputs, newEvents, changes)) return false;
    const interaction = this.interaction!;
    const newAssistantIds = new Set(newEvents.filter(event => event.kind === "assistantMessage").map(event => event.eventId));
    const responseCuts = new Map<string, SessionEvent[]>();
    const steeringCuts = new Map<string, SessionEvent[]>();
    for (const event of newEvents) {
      if (event.kind === "assistantMessage") interaction.assistant.set(event.eventId, event);
      const anchor = responseAnchor(event);
      if (anchor && newAssistantIds.has(anchor.assistantEventId)) {
        const list = presentationLookup(responseCuts, anchor.assistantEventId) ?? [];
        list.push(event);
        responseCuts.set(anchor.assistantEventId, list);
      }
      const boundary = event.steeringBoundary;
      if (event.kind === "userMessage" && boundary && boundary.userEventId === event.eventId
        && newAssistantIds.has(boundary.assistantEventId)) {
        const list = presentationLookup(steeringCuts, boundary.assistantEventId) ?? [];
        list.push(event);
        steeringCuts.set(boundary.assistantEventId, list);
      }
    }
    for (const [owner, events] of responseCuts) {
      interaction.cuts.responseEvents.set(owner, [...(presentationLookup(interaction.cuts.responseEvents, owner) ?? []), ...events]);
      this.responseAnchorOwners.add(owner);
      this.externalAnchorOwners.add(owner);
    }
    for (const [owner, events] of steeringCuts) {
      interaction.cuts.steering.set(owner, [...(presentationLookup(interaction.cuts.steering, owner) ?? []), ...events]);
      this.steeringOwners.add(owner);
      this.externalAnchorOwners.add(owner);
    }

    const projected = new Map<string, { owner: string; source: SessionEvent; segments: TimelineEvent[] }>();
    const inline = new Set<string>();
    for (const event of newEvents) {
      if (event.kind !== "assistantMessage") continue;
      const resegment = resegmentOwner(event, interaction.cuts, inputs.revisionAnchors);
      if (!resegment) return false;
      for (const segment of resegment.anchored) if (segment.kind !== "assistantMessage") inline.add(segment.eventId);
      const segments = this.cache.reconcileOwner(event.eventId, event, resegment.anchored, this.turns,
        inputs.adapter, inputs.runningEventId);
      if (!segments) return false;
      projected.set(event.eventId, { owner: event.eventId, source: event, segments });
    }
    for (const id of inline) interaction.inlineIds.add(id);
    for (const event of newEvents) {
      if (event.kind === "assistantMessage" || inline.has(event.eventId)) continue;
      const segments = this.cache.reconcileOwner(event.eventId, event, [event as TimelineEvent], this.turns,
        inputs.adapter, inputs.runningEventId);
      if (!segments) return false;
      projected.set(event.eventId, { owner: event.eventId, source: event, segments });
    }
    const owners = newEvents.flatMap(event => {
      const block = presentationLookup(projected, event.eventId);
      return block ? [block] : [];
    });
    for (const block of owners) {
      this.blocks.set(block.owner, block.segments);
      this.updateOwnerMaps(block.owner, [], block.segments, undefined, block.source, inputs.insertions, inputs.actionExecutions);
      this.blockSources.set(block.owner, block.source);
    }
    this.ownerOrder = [...owners.map(block => block.owner), ...this.ownerOrder];
    this.governance.events = [...newEvents, ...this.governance.events];
    const responses = newEvents.filter(isInteractionResponseEvent);
    if (responses.length) this.governance.transcriptResponses = [...responses, ...this.governance.transcriptResponses];
    this.presentedIndex = new Map(this.governance.events.map((event, index) => [event.eventId, index]));
    for (const event of newEvents) this.sourceById.set(event.eventId, event);
    this.timeline = this.reassemble();
    this.presented = this.timeline;
    presentationWorkMetrics.reconcileIncremental += Math.max(1, owners.length);
    presentationWorkMetrics.reconcileVisits += owners.reduce((sum, block) => sum + block.segments.length, 0);
    presentationWorkMetrics.timelineReuses += owners.length;
    this.version += 1;
    return true;
  }

  private applyAppend(inputs: SessionPresentationInputs, newEvents: readonly SessionEvent[], changes: readonly ChatEventsChange[]): boolean {
    const previous = this.inputs!;
    if (changes.some(change => change.index < previous.events.length)) return false;
    if (!sameArray(inputs.requests, previous.requests)
      || !sameAnchors(inputs.boundaries, previous.boundaries) || !sameAnchors(inputs.revisionAnchors, previous.revisionAnchors)
      || !sameInsertions(inputs.insertions, previous.insertions)) return false;
    const interaction = this.interaction!;
    if (new Set(newEvents.map(event => event.eventId)).size !== newEvents.length) return false;
    for (const event of newEvents) {
      if (this.externalAnchorOwners.has(event.eventId) || responseAnchor(event)
        || this.eventById.has(event.eventId) || this.sourceById.has(event.eventId)) return false;
      for (const request of inputs.requests) {
        if (event.eventId === `user-input:${request.requestId}`
          || (request.continuation?.turnId && event.eventId === `user:${request.continuation.turnId}`)) return false;
      }
    }
    const affected = new Set<string>();
    const steeringTargets = new Map<string, string>();
    for (const event of newEvents) {
      const boundary = event.steeringBoundary;
      if (event.kind === "userMessage" && boundary && boundary.userEventId === event.eventId
        && interaction.assistant.has(boundary.assistantEventId) && !interaction.ambiguous.has(boundary.assistantEventId)) {
        const list = presentationLookup(interaction.cuts.steering, boundary.assistantEventId) ?? [];
        interaction.cuts.steering.set(boundary.assistantEventId, [...list, event]);
        steeringTargets.set(event.eventId, boundary.assistantEventId);
        this.steeringOwners.add(boundary.assistantEventId);
        this.externalAnchorOwners.add(boundary.assistantEventId);
        affected.add(boundary.assistantEventId);
      }
    }
    for (const owner of affected) {
      presentationWorkMetrics.presentationOwnerVisits += 1;
      const target = presentationLookup(this.sourceById, owner);
      if (!target) return false;
      if (!this.replaceOwner(owner, target, inputs)) return false;
    }
    const inline = new Set<string>();
    for (const [eventId, owner] of steeringTargets) {
      if ((presentationLookup(this.blocks, owner) ?? []).some(segment => segment.eventId === eventId)) inline.add(eventId);
    }
    for (const id of inline) interaction.inlineIds.add(id);
    const appended: { owner: string; source: SessionEvent; segments: TimelineEvent[] }[] = [];
    for (const event of newEvents) {
      if (inline.has(event.eventId)) continue;
      const resegment = event.kind === "assistantMessage" ? resegmentOwner(event, interaction.cuts, inputs.revisionAnchors) : null;
      const projected = this.cache.reconcileOwner(event.eventId, event, resegment?.anchored ?? [event as TimelineEvent], this.turns,
        inputs.adapter, inputs.runningEventId);
      if (!projected) return false;
      appended.push({ owner: event.eventId, source: event, segments: projected });
    }
    const offset = this.governance.events.length;
    for (const block of appended) {
      if (block.source.kind === "assistantMessage") interaction.assistant.set(block.owner, block.source);
      this.blocks.set(block.owner, block.segments);
      this.ownerOrder.push(block.owner);
      this.sourceById.set(block.owner, block.source);
      this.updateOwnerMaps(block.owner, [], block.segments, undefined, block.source, inputs.insertions, inputs.actionExecutions);
      this.blockSources.set(block.owner, block.source);
    }
    this.governance.events = appendTimelineEvents(this.governance.events, newEvents);
    const responses = newEvents.filter(isInteractionResponseEvent);
    if (responses.length) this.governance.transcriptResponses = [...this.governance.transcriptResponses, ...responses];
    newEvents.forEach((event, index) => this.presentedIndex.set(event.eventId, offset + index));
    for (const event of newEvents) if (!this.sourceById.has(event.eventId)) this.sourceById.set(event.eventId, event);
    if (affected.size === 0) this.directoryOwner.appendFromPosition(this.timeline.length);
    this.timeline = appendOwnerBlocks(this.timeline, appended, interaction, this.firstAssistantByOwner, this.presentedOwners);
    this.presented = this.timeline;
    presentationWorkMetrics.reconcileIncremental += Math.max(1, affected.size + appended.length);
    presentationWorkMetrics.reconcileVisits += affected.size + appended.length;
    presentationWorkMetrics.timelineReuses += affected.size + appended.length;
    this.version += 1;
    return true;
  }

  private applyInPlace(inputs: SessionPresentationInputs, changes: readonly ChatEventsChange[]): boolean {
    const previous = this.inputs!;
    if (!sameArray(inputs.requests, previous.requests)) return false;
    const changed = new Map<number, { eventId: string }>();
    for (const change of changes) {
      if (change.appended || change.index < 0 || change.index >= inputs.events.length) return false;
      const target = inputs.events[change.index];
      if (!target || target.eventId !== change.eventId || target.kind !== "assistantMessage") return false;
      if (this.interaction!.ambiguous.has(change.eventId)) return false;
      if (this.externalAnchorOwners.has(change.eventId)) {
        const steering = this.interaction!.cuts.steering.get(change.eventId);
        const block = this.blocks.get(change.eventId);
        if (!change.textOnly || !steering?.length || !block
          || !steering.every(input => block.some(segment => segment.eventId === input.eventId))) return false;
      }
      changed.set(change.index, change);
    }
    if (!changes.length && inputs.events !== previous.events
      && !sameArray(inputs.events, previous.events)) return false;
    const boundaryChanged = !sameAnchors(inputs.boundaries, previous.boundaries);
    const revisionChanged = !sameAnchors(inputs.revisionAnchors, previous.revisionAnchors);
    const insertionChanged = !sameInsertions(inputs.insertions, previous.insertions);
    if (changed.size === 0 && !boundaryChanged && !revisionChanged && !insertionChanged) return false;
    if (boundaryChanged) this.interaction!.cuts.boundaries = groupAnchors(inputs.boundaries);
    const owners = new Set<string>([...changed.values()].map(change => change.eventId));
    if (boundaryChanged) {
      const before = anchorSignatures(previous.boundaries);
      const after = anchorSignatures(inputs.boundaries);
      for (const owner of new Set([...before.keys(), ...after.keys()])) if (presentationLookup(before, owner) !== presentationLookup(after, owner)) owners.add(owner);
    }
    if (revisionChanged) {
      const before = anchorSignatures(previous.revisionAnchors);
      const after = anchorSignatures(inputs.revisionAnchors);
      for (const owner of new Set([...before.keys(), ...after.keys()])) if (presentationLookup(before, owner) !== presentationLookup(after, owner)) owners.add(owner);
    }
    if (changed.size === 0 && owners.size === 0 && !insertionChanged) return false;
    let displayChanged = insertionChanged;
    for (const owner of owners) {
      presentationWorkMetrics.presentationOwnerVisits += 1;
      const change = [...changed.values()].find(item => item.eventId === owner);
      const target = change ? inputs.events[changes.find(item => item.eventId === owner)!.index] : presentationLookup(this.sourceById, owner);
      if (!target || target.kind !== "assistantMessage") return false;
      const oldIds = (presentationLookup(this.blocks, owner) ?? []).map(segment => segment.eventId);
      if (!this.replaceOwner(owner, target, inputs)) return false;
      const nextIds = (presentationLookup(this.blocks, owner) ?? []).map(segment => segment.eventId);
      displayChanged ||= nextIds.length !== oldIds.length || nextIds.some((id, index) => id !== oldIds[index]);
    }
    for (const change of changes) {
      const index = presentationLookup(this.presentedIndex, change.eventId);
      if (index === undefined) return false;
      this.governance.events = updateDisplayArray(this.governance.events, index, inputs.events[change.index]!);
    }
    if (insertionChanged) {
      this.directoryOwner.replaceFromPosition(null);
      const before = insertionSignatures(previous.insertions);
      const after = insertionSignatures(inputs.insertions);
      for (const owner of new Set([...before.keys(), ...after.keys()])) if (!owners.has(owner) && presentationLookup(before, owner) !== presentationLookup(after, owner)) {
        const segments = presentationLookup(this.blocks, owner)?.map(segment => ({ ...segment }));
        if (!segments) continue;
        this.replaceBlock(owner, segments);
        for (const segment of segments) this.eventById.set(segment.eventId, segment);
        this.insertionsFor(owner, segments.map(segment => segment.eventId), segments, inputs.insertions);
      }
    }
    for (const owner of owners) {
      presentationWorkMetrics.presentationOwnerVisits += 1;
      const segments = presentationLookup(this.blocks, owner);
      if (segments) {
        this.insertionsFor(owner, segments.map(segment => segment.eventId), segments, inputs.insertions);
      }
    }
    this.presented = this.timeline;
    presentationWorkMetrics.reconcileIncremental += Math.max(1, owners.size);
    presentationWorkMetrics.reconcileVisits += [...owners].reduce((sum, owner) => sum + (presentationLookup(this.blocks, owner)?.length ?? 0), 0);
    presentationWorkMetrics.timelineReuses += owners.size;
    if (displayChanged) this.version += 1;
    return true;
  }

  private refreshExecutions(previous: readonly ActionExecution[], next: readonly ActionExecution[]): void {
    const previousById = new Map(previous.map(execution => [execution.id, execution]));
    for (const execution of next) {
      const unchanged = presentationLookup(previousById, execution.id) === execution;
      previousById.delete(execution.id);
      if (unchanged) continue;
      for (const ref of presentationLookup(this.executionParts, execution.id) ?? []) {
        this.executionByPartId.set(ref.partId, execution);
        presentationWorkMetrics.executionPartVisits += 1;
      }
    }
    for (const removedId of previousById.keys()) {
      for (const ref of presentationLookup(this.executionParts, removedId) ?? []) {
        this.executionByPartId.set(ref.partId, undefined);
        presentationWorkMetrics.executionPartVisits += 1;
      }
    }
  }

  private advanceExecutions(inputs: SessionPresentationInputs): boolean {
    const previous = this.inputs!;
    if (sameArray(inputs.actionExecutions, previous.actionExecutions)
      || !stableInputs(previous, { ...inputs, actionExecutions: previous.actionExecutions })) return false;
    this.refreshExecutions(previous.actionExecutions, inputs.actionExecutions);
    this.version += 1;
    return true;
  }

  private syncStructure(inputs: SessionPresentationInputs): boolean {
    const previous = this.inputs!;
    if (!this.interaction || inputs.sessionId !== previous.sessionId || inputs.adapter !== previous.adapter) return false;
    if (inputs.events.length < previous.events.length) return false;
    const changed = new Set<string>();
    if (inputs.events.length === previous.events.length) {
      for (let index = 0; index < inputs.events.length; index++) {
        if (inputs.events[index] === previous.events[index]) continue;
        const event = inputs.events[index]!;
        if (event.kind !== "assistantMessage") return false;
        changed.add(event.eventId);
      }
      if (!changed.size && sameArray(inputs.governanceEvents, previous.governanceEvents)
        && sameArray(inputs.turns, previous.turns) && inputs.turn === previous.turn
        && inputs.runningEventId === previous.runningEventId
        && sameArray(inputs.requests, previous.requests)
        && sameAnchors(inputs.boundaries, previous.boundaries)
        && sameAnchors(inputs.revisionAnchors, previous.revisionAnchors)
        && sameInsertions(inputs.insertions, previous.insertions)
        && sameArray(inputs.actionExecutions, previous.actionExecutions)) return false;
    } else {
      const prefix = inputs.events.length - previous.events.length;
      if (inputs.events.slice(prefix).every((event, index) => event === previous.events[index])) {
        for (const event of inputs.events.slice(0, prefix)) changed.add(event.eventId);
      } else if (previous.events.every((event, index) => event === inputs.events[index])) {
        for (const event of inputs.events.slice(previous.events.length)) changed.add(event.eventId);
      } else return false;
    }
    const turns = turnMap(inputs);
    if (!sameArray(inputs.turns, previous.turns)) {
      const before = new Map(previous.turns.map(turn => [turn.eventId, turn]));
      for (const turn of inputs.turns) if (presentationLookup(before, turn.eventId) !== turn) changed.add(turn.eventId);
      for (const id of before.keys()) if (!turns.has(id)) changed.add(id);
    }
    for (const turn of [previous.turn, inputs.turn]) if (turn) changed.add(turn.eventId);
    if (previous.runningEventId !== inputs.runningEventId) {
      if (previous.runningEventId) changed.add(previous.runningEventId);
      if (inputs.runningEventId) changed.add(inputs.runningEventId);
    }
    const governance = projectGovernanceTimeline([...inputs.events], [...inputs.governanceEvents]);
    const requests = [...inputs.requests];
    const placements = interactionPlacements(inputs.sessionId, [...inputs.events],
      [...inputs.governanceEvents], requests, [...turns.values()]);
    const continuations = interactionContinuationIds(inputs.sessionId, [...inputs.events], requests, [...turns.values()]);
    const metadata = buildInteractionMetadata(governance.events, inputs.boundaries, placements);
    if (metadata.ambiguous.size > 0) return false;
    const oldSignatures = new Map(this.ownerOrder.map(owner =>
      [owner, cutSignature(this.interaction!.cuts, previous.revisionAnchors, owner)]));
    const newSignatures = new Map<string, string>();
    const signatureFor = (owner: string): string => {
      let value = presentationLookup(newSignatures, owner);
      if (value === undefined) {
        value = cutSignature(metadata.cuts, inputs.revisionAnchors, owner);
        newSignatures.set(owner, value);
      }
      return value;
    };
    const oldBlocks = this.blocks;
    const oldSources = this.blockSources;
    const oldIdsByOwner = new Map(this.ownerOrder.map(owner =>
      [owner, (presentationLookup(oldBlocks, owner) ?? []).map(segment => segment.eventId)]));
    const visibleById = new Map(metadata.events.map(event => [event.eventId, event]));
    const newBlocks = new Map<string, TimelineEvent[]>();
    const newOrder: string[] = [];
    const projectedOwners = new Set<string>();
    let visits = 0;
    let reused = 0;
    for (const event of metadata.events) {
      if (metadata.inlineIds.has(event.eventId)) continue;
      const owner = event.eventId;
      const isAssistant = event.kind === "assistantMessage" && metadata.assistant.has(owner);
      const oldBlock = presentationLookup(oldBlocks, owner);
      const reusable = oldBlock !== undefined && !changed.has(owner) && presentationLookup(oldSources, owner) === event
        && (!isAssistant || presentationLookup(oldSignatures, owner) === signatureFor(owner));
      if (reusable) {
        newBlocks.set(owner, oldBlock);
        newOrder.push(owner);
        reused += 1;
        continue;
      }
      let segments: TimelineEvent[];
      if (isAssistant) {
        const resegment = resegmentOwner(event, metadata.cuts, inputs.revisionAnchors);
        if (!resegment) return false;
        segments = resegment.anchored;
      } else {
        segments = [event as TimelineEvent];
      }
      const projected = this.cache.reconcileOwner(owner, event, segments, turns,
        inputs.adapter, inputs.runningEventId);
      if (!projected) return false;
      newBlocks.set(owner, projected);
      newOrder.push(owner);
      projectedOwners.add(owner);
      visits += segments.length;
    }
    for (const owner of this.ownerOrder) {
      presentationWorkMetrics.presentationOwnerVisits += 1;
      if (newBlocks.has(owner)) continue;
      const oldIds = presentationLookup(oldIdsByOwner, owner) ?? [];
      for (const id of oldIds) {
        this.eventById.delete(id);
        this.ownerByMessageId.delete(id);
        this.insertionsByMessage.delete(id);
      }
      const source = presentationLookup(oldSources, owner);
      for (const part of source?.parts ?? []) this.executionByPartId.delete(part.id);
      this.blockSources.delete(owner);
    }
    const insertionBefore = insertionSignatures(previous.insertions);
    const insertionAfter = insertionSignatures(inputs.insertions);
    for (const owner of newOrder) {
      presentationWorkMetrics.presentationOwnerVisits += 1;
      if (projectedOwners.has(owner)) {
        this.updateOwnerMaps(owner, presentationLookup(oldIdsByOwner, owner) ?? [], presentationLookup(newBlocks, owner) ?? [],
          presentationLookup(oldSources, owner), presentationLookup(visibleById, owner)!, inputs.insertions, inputs.actionExecutions);
      } else if (presentationLookup(insertionBefore, owner) !== presentationLookup(insertionAfter, owner)) {
        this.insertionsFor(owner, presentationLookup(oldIdsByOwner, owner) ?? [], presentationLookup(newBlocks, owner) ?? [], inputs.insertions);
      }
    }
    for (const event of inputs.events) {
      if (changed.has(event.eventId) || !this.sourceById.has(event.eventId)) this.sourceById.set(event.eventId, event);
    }
    if (!sameArray(inputs.actionExecutions, previous.actionExecutions)) {
      this.refreshExecutions(previous.actionExecutions, inputs.actionExecutions);
    }
    this.turns = turns;
    this.governance = governance;
    this.placements = placements;
    this.continuations = continuations;
    this.presentedIndex = new Map(governance.events.map((event, index) => [event.eventId, index]));
    this.blocks = newBlocks;
    this.ownerOrder = newOrder;
    this.interaction = { ...metadata, timeline: [], segmentsByOwner: new Map(), indexByOwner: new Map(), spanEndByOwner: new Map() };
    this.rebuildAnchors(inputs);
    this.timeline = this.reassemble();
    this.presented = this.timeline;
    presentationWorkMetrics.reconcileIncremental += Math.max(1, projectedOwners.size);
    presentationWorkMetrics.reconcileVisits += visits;
    presentationWorkMetrics.timelineReuses += reused;
    this.version += 1;
    return true;
  }

  private replaceOwner(owner: string, target: SessionEvent, inputs: SessionPresentationInputs, changedFrom = 0): boolean {
    const interaction = this.interaction!;
    const resegment = resegmentOwner(target, interaction.cuts, inputs.revisionAnchors);
    if (!resegment) return false;
    const oldIds = (presentationLookup(this.blocks, owner) ?? []).map(segment => segment.eventId);
    const previousSource = presentationLookup(this.sourceById, owner);
    const reconciled = this.cache.reconcileOwner(owner, target, resegment.anchored, this.turns,
      inputs.adapter, inputs.runningEventId);
    if (!reconciled) return false;
    const projected = reconciled.map(segment => segment === this.eventById.get(segment.eventId) ? { ...segment } : segment);
    this.replaceBlock(owner, projected);
    interaction.assistant.set(owner, target);
    this.sourceById.set(owner, target);
    this.updateOwnerMaps(owner, oldIds, projected, previousSource, target, inputs.insertions, inputs.actionExecutions, changedFrom);
    this.blockSources.set(owner, target);
    return true;
  }

  private updateOwnerMaps(owner: string, oldIds: readonly string[], segments: readonly TimelineEvent[],
    previousSource: SessionEvent | undefined, nextSource: SessionEvent, insertions: readonly SessionInsertion[],
    actionExecutions: readonly ActionExecution[], changedFrom = 0): void {
    for (const id of oldIds) {
      this.eventById.delete(id);
      this.ownerByMessageId.delete(id);
      this.insertionsByMessage.delete(id);
    }
    for (const segment of segments) {
      this.eventById.set(segment.eventId, segment);
      this.ownerByMessageId.set(segment.eventId, segment.presentationOwnerEventId ?? segment.eventId);
    }
    for (let position = changedFrom; position < (previousSource?.parts.length ?? 0); position++) {
      const part = previousSource!.parts[position]!;
      this.executionByPartId.delete(part.id);
      if (part.kind === "actionExecution" && part.actionExecutionId) {
        this.executionParts.set(part.actionExecutionId,
          (presentationLookup(this.executionParts, part.actionExecutionId) ?? []).filter(ref => ref.partId !== part.id));
      }
    }
    for (let position = changedFrom; position < nextSource.parts.length; position++) {
      const part = nextSource.parts[position]!;
      if (part.kind === "actionExecution" && part.actionExecutionId) {
        this.executionByPartId.set(part.id, actionExecutions.find(execution => execution.id === part.actionExecutionId));
        const refs = presentationLookup(this.executionParts, part.actionExecutionId) ?? [];
        if (!refs.some(ref => ref.partId === part.id)) refs.push({ owner, partId: part.id });
        this.executionParts.set(part.actionExecutionId, refs);
      }
    }
    this.insertionsFor(owner, oldIds, segments, insertions);
  }

  private insertionsFor(owner: string, oldIds: readonly string[], segments: readonly TimelineEvent[], insertions: readonly SessionInsertion[]): void {
    projectOwnerInsertions(owner, oldIds, segments, insertions, this.insertionsByMessage);
  }

  private reassemble(): TimelineEvent[] {
    this.directoryOwner.invalidate();
    const { timeline, firstAssistant } = assembleOwnerBlocks(this.ownerOrder, this.blocks, this.interaction!);
    this.firstAssistantByOwner = firstAssistant;
    this.presentedOwners = new Set(this.ownerOrder);
    const copied = historyWorkMetrics.slotsCopied;
    primeDisplayArray(timeline);
    presentationWorkMetrics.timelineEntriesCopied += historyWorkMetrics.slotsCopied - copied;
    return timeline;
  }

  private rebuildMaps(): void {
    this.eventById = new Map(this.presented.map(event => [event.eventId, event]));
    this.presentedOwners = new Set(this.ownerOrder);
    this.ownerByMessageId = new Map(this.timeline.map(event => [event.eventId, event.presentationOwnerEventId ?? event.eventId]));
    this.executionByPartId = new Map();
    this.executionParts = new Map();
    for (const event of this.inputs!.events) for (const part of event.parts) {
      if (part.kind === "actionExecution" && part.actionExecutionId) {
        this.executionByPartId.set(part.id, this.inputs!.actionExecutions.find(execution => execution.id === part.actionExecutionId));
        const refs = presentationLookup(this.executionParts, part.actionExecutionId) ?? [];
        refs.push({ owner: event.eventId, partId: part.id });
        this.executionParts.set(part.actionExecutionId, refs);
      }
    }
    this.rebuildInsertions();
  }

  private rebuildInsertions(): void {
    this.insertionsByMessage = buildTimelineInsertions(this.timeline, this.inputs!.insertions);
  }
}

export function advanceSessionPresentation<T>(previous: SessionPresentationIndex<T> | null, convert: Converter<T>, inputs: SessionPresentationInputs, windowed = false, retainedScope?: object): SessionPresentationIndex<T> {
  const index = previous ? previous : new SessionPresentationIndex<T>(convert, windowed, retainedScope);
  return index.update(inputs);
}
