import { primeChatEvents } from "./projectionIndex";
import type { ProjectStore } from "../../../state/project/projectStore";
import { createHistorySnapshot, historyIdentity, publishHistory, updateSessionData, type HistorySnapshot } from "../../../state/project/sessionState";
import { bindHistoryIdentity, claimRetainedHistory, currentHistoryIdentity, releaseHistoryIdentity, retainHistoryWindow } from "../../../state/project/historyRetention";
import { reportError } from "../../../lib/errorReporting";
import { toAppResponseError, AppResponseError, isNotAdmitted, retainHandlingError, type ApplicationCommandError } from "../../../lib/errors";
import type { AgentContextPreparation, AgentEventPage, AgentHistoryState, AgentInternalRetry, AgentMessageUpdate, AgentSession, DefinitionQualification, SessionEvent } from "../../../types/session";
import { createHistoryMessageBatch } from "./messageBatch";
import { mergeMessageSnapshot } from "./messageSnapshotMerge";
import { attachPageDisplay } from "./messageRanges";
import { delegatedCoordinationFact, isInteractionResponseEvent } from "../../chat/governancePresentation";
import { responseAnchor } from "../../chat/interactionTimeline";
import { projectChatMessageUpdate } from "../chatEventProjection";

export type HistoryArgs = {
  projectScope: ProjectStore;
  draftId?: string | undefined;
  session: AgentSession | null;
  enabled: boolean;
  refreshKey: string;
  visibleSessionId: () => string | null;
  onGovernanceRead: (session: AgentSession, readThroughSequence: number) => Promise<void>;
};

export type PreparationCursor = { historySnapshotGeneration: number; eventId: string; revision: number };
export type PreparationProjection = { value: AgentContextPreparation | null; cursor: PreparationCursor | null };
export type RetryCursor = PreparationCursor;
export type RetryProjection = { value: AgentInternalRetry | null; cursor: RetryCursor | null };

export function projectPagePreparation(page: AgentEventPage, currentEvents: SessionEvent[], current: PreparationProjection): PreparationProjection {
  return projectPageHint(page, page.contextPreparation ?? null, currentEvents, current);
}

export function projectPageRetry(page: AgentEventPage, currentEvents: SessionEvent[], current: RetryProjection): RetryProjection {
  return projectPageHint(page, page.internalRetry ?? null, currentEvents, current);
}

function projectPageHint<T extends { eventId: string }>(page: AgentEventPage, value: T | null,
  currentEvents: SessionEvent[], current: { value: T | null; cursor: PreparationCursor | null }): { value: T | null; cursor: PreparationCursor | null } {
  const newestPageEvent = [...page.messages].sort((left, right) => right.sequence - left.sequence)[0];
  const eventId = value?.eventId ?? newestPageEvent?.eventId;
  if (!eventId) {
    return current.cursor && page.historySnapshotGeneration <= current.cursor.historySnapshotGeneration
      ? current : { value: null, cursor: null };
  }
  const pageEvent = page.messages.find((event) => event.eventId === eventId);
  const revision = page.messageRevisions?.[eventId] ?? 0;
  const cursor = { historySnapshotGeneration: page.historySnapshotGeneration, eventId, revision };
  const previousCursor = current.cursor;
  if (previousCursor) {
    if (page.historySnapshotGeneration < previousCursor.historySnapshotGeneration) return current;
    if (page.historySnapshotGeneration === previousCursor.historySnapshotGeneration) {
      const currentEvent = currentEvents.find((event) => event.eventId === previousCursor.eventId);
      const previousSequence = currentEvent?.sequence;
      const pageSequence = pageEvent?.sequence;
      if (previousSequence !== undefined && pageSequence !== undefined && pageSequence < previousSequence) return current;
      if (eventId === previousCursor.eventId && revision < previousCursor.revision) return current;
      if (pageSequence === undefined && eventId !== previousCursor.eventId) return current;
    }
  }
  return { value, cursor };
}

export function mergeSnapshotMessages(page: SessionEvent[], observed: SessionEvent[], sameSnapshot: boolean,
  concurrentLiveIds: Set<string>, revisions: Record<string, number> = {}) {
  const byId = new Map<string, SessionEvent>();
  if (sameSnapshot) for (const event of observed) byId.set(event.eventId, event);
  for (const event of page) {
    const versioned = { ...event, liveRevision: revisions[event.eventId] ?? 0 };
    const current = byId.get(event.eventId);
    byId.set(event.eventId, sameSnapshot ? mergeMessageSnapshot(current, versioned) : versioned);
  }
  let nextSequence = Math.max(-1, ...page.map((event) => event.sequence)) + 1;
  for (const event of observed) {
    if (!concurrentLiveIds.has(event.eventId)) continue;
    const replayed = byId.get(event.eventId);
    byId.set(event.eventId, replayed ? { ...event, sequence: replayed.sequence }
      : { ...event, sequence: nextSequence++ });
  }
  const result = [...byId.values()].sort((left, right) => left.sequence - right.sequence);
  primeChatEvents(result);
  return result.length === observed.length && result.every((event, index) => event === observed[index]) ? observed : result;
}

export function pageMessages(page: AgentEventPage): SessionEvent[] {
  const boundaries = new Map((page.steeringBoundaries ?? []).map(boundary => [boundary.userEventId, boundary]));
  const unverified = new Set(page.unverifiedInputPositionIds);
  return attachPageDisplay(page.messages.map(event => {
    const { steeringBoundary: _untrusted, inputPositionUnverified: _untrustedStatus, ...source } = event;
    if (event.kind !== "userMessage") return source;
    const boundary = boundaries.get(event.eventId);
    if (boundary) return { ...source, steeringBoundary: boundary };
    return unverified.has(event.eventId) ? { ...source, inputPositionUnverified: true } : source;
  }), page);
}

export function mergeGovernanceEvents(page: SessionEvent[], observed: SessionEvent[]) {
  const byId = new Map(page.map((event) => [event.eventId, event]));
  for (const event of observed) if (!byId.has(event.eventId)) byId.set(event.eventId, event);
  return [...byId.values()];
}

export function ordinaryGovernance(event: SessionEvent) {
  return isInteractionResponseEvent(event) || event.kind === "systemNotice" && event.source === "delegated";
}

function responseMetadata(event: SessionEvent): Record<string, unknown> | null {
  const part = event.parts[0];
  if (!isInteractionResponseEvent(event) || event.parts.length !== 1 || part?.kind !== "text" || part.argumentsTruncated) return null;
  try {
    const value: unknown = part.arguments === null ? {} : JSON.parse(part.arguments);
    return value !== null && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : null;
  } catch { return null; }
}

function answerFacts(event: SessionEvent, metadata: Record<string, unknown>) {
  const { assistantEventId: _assistant, afterPartId: _part, ...answer } = metadata;
  return JSON.stringify({ ...event, parts: [{ ...event.parts[0], arguments: answer }] }, (_key, value: unknown) =>
    value !== null && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([left], [right]) => left.localeCompare(right))) : value);
}

function enrichResponseSource(prior: SessionEvent, incoming: SessionEvent): SessionEvent {
  const previous = responseMetadata(prior), next = responseMetadata(incoming);
  if (!previous || !next || "assistantEventId" in previous || "afterPartId" in previous
    || !responseAnchor(incoming) || answerFacts(prior, previous) !== answerFacts(incoming, next)) return prior;
  return { ...prior, parts: [{ ...prior.parts[0]!, arguments: incoming.parts[0]!.arguments }] };
}

export function mergeOrdinaryGovernance(current: SessionEvent[], incoming: SessionEvent[]) {
  const byId = new Map(current.map(event => [event.eventId, event]));
  for (const event of incoming) {
    const prior = byId.get(event.eventId);
    if (!prior) { byId.set(event.eventId, event); continue; }
    if (isInteractionResponseEvent(prior)) {
      byId.set(event.eventId, enrichResponseSource(prior, event));
      continue;
    }
    const oldFact = delegatedCoordinationFact(prior), newFact = delegatedCoordinationFact(event);
    if (!oldFact || !newFact || !("result" in oldFact.kind) || !("result" in newFact.kind)) continue;
    const oldResult = oldFact.kind.result, newResult = newFact.kind.result;
    if (oldFact.id === newFact.id && oldFact.sequence === newFact.sequence
      && oldFact.sourceSessionId === newFact.sourceSessionId && oldFact.sourceTurnId === newFact.sourceTurnId
      && oldFact.targetSessionId === newFact.targetSessionId && oldResult.parent_turn_id === newResult.parent_turn_id
      && oldResult.child_turn_id === newResult.child_turn_id && oldResult.status === newResult.status
      && oldResult.error === newResult.error && oldResult.delivery_digest === null && newResult.delivery_digest !== null) {
      byId.set(event.eventId, event);
    }
  }
  return [...byId.values()];
}

const cell = <T,>(current: T) => ({ current });
function createHistoryRuntime(args: HistoryArgs, key: string, route: string | null) {
  return {
    messageBatch: createHistoryMessageBatch(),
    publication: null as HistorySnapshot | null, initialSnapshot: createHistorySnapshot(),
    retentionToken: args.session ? bindHistoryIdentity(args.projectScope, args.session.id, key) : undefined,
    sessionId: args.session?.id ?? null,
    key, users: 0, pending: 0, retired: false, ready: false, stop: null as (() => void) | null, stops: [] as Array<() => void>, argsRef: cell(args), boundRoute: cell(route),
    subscriptionPending: null as Promise<void> | null, subscriptionError: null as ApplicationCommandError | null,
    ensureSubscriptions: cell<() => Promise<void>>(async () => {}), retryAfterSubscription: false, restoreRequested: true,
    generation: cell(0), contentRevision: cell(0), snapshotGeneration: cell<number | null>(null),
    commandPageRevisions: cell(new Map<string, number>()),
    acceptedCommandPage: cell(0), acceptedHistory: cell<AgentHistoryState | null>(null),
    settledHistoryRoute: cell<string | null>(null), currentGovernanceEventIds: cell(new Set<string>()),
    liveRevision: cell(0), liveUpdates: cell<Array<{ arrival: number; update: AgentMessageUpdate }>>([]),
    reading: cell(false), readOwner: cell(0), recoveryRequested: cell(false), recoverRef: cell<() => void>(() => {}),
    steeringReadRequested: false,
    earlierRequest: cell<symbol | null>(null),
    materialConsumers: 0, materialRequest: null as Promise<ApplicationCommandError | null> | null, materialDirty: false,
    ordinaryRequest: null as Promise<void> | null, ordinaryDirty: false,
    materialEntries: 0, materialReadOnce: false, materialQualify: false,
    qualifications: new Map<string, DefinitionQualification>(),
    qualificationRequest: null as Promise<void> | null,
    qualificationPending: new Map<string, { session: AgentSession; proposalEventId: string; fingerprint: string; cacheKey: string }>(),
    definitionStop: null as (() => void) | null,
    governanceRevision: 0, readMaterials: cell<() => Promise<ApplicationCommandError | null>>(async () => null),
    failedSessionId: cell<string | null>(null), preparationCursor: cell<PreparationCursor | null>(null),
    retryCursor: cell<RetryCursor | null>(null),
  };
}
export type HistoryRuntime = ReturnType<typeof createHistoryRuntime>;
export function historyOwnerCurrent(project: ProjectStore, owner: HistoryRuntime) {
  return !owner.retired && (owner.sessionId === null || owner.retentionToken !== undefined
    && currentHistoryIdentity(project, owner.sessionId, owner.retentionToken));
}

export function withSubscriptionFailure(owner: HistoryRuntime | undefined, snapshot: HistorySnapshot): HistorySnapshot {
  const error = owner?.subscriptionError;
  if (!error) return snapshot;
  if (error instanceof AppResponseError && snapshot.readError instanceof AppResponseError) retainHandlingError(error, snapshot.readError);
  return { ...snapshot, history: { kind: "unavailable", reason: error instanceof AppResponseError ? error.message : "", retryable: true }, readError: error };
}
export function recordSubscriptionFailure(project: ProjectStore, owner: HistoryRuntime, reason: unknown) {
  const error = toAppResponseError(reason, "Unable to subscribe to Agent history");
  if (owner.subscriptionError instanceof AppResponseError && error instanceof AppResponseError) retainHandlingError(owner.subscriptionError, error);
  else if (!owner.subscriptionError || isNotAdmitted(owner.subscriptionError)) owner.subscriptionError = error;
  if (historyOwnerCurrent(project, owner)) publishHistory(project, owner.key, current => withSubscriptionFailure(owner, { ...current, readError: owner.subscriptionError }), owner.initialSnapshot);
}
export function disposeHistorySubscriptions(project: ProjectStore, owner: HistoryRuntime) {
  owner.ready = false;
  for (const stop of owner.stops.splice(0)) {
    try { stop(); }
    catch (reason) {
      const error = toAppResponseError(reason, "Unable to release Agent history subscription");
      recordSubscriptionFailure(project, owner, error);
      reportError(error);
    }
  }
}

export function commandPageSupersedesRead(owner: HistoryRuntime, commandPageAtStart: number, outcome: "page" | "failure") {
  const history = owner.acceptedHistory.current;
  return owner.acceptedCommandPage.current > commandPageAtStart && history !== null
    && (outcome === "failure" ? history.kind === "loaded" : history.kind !== "notStarted");
}

export const historyReaders = new WeakMap<ProjectStore, Map<string, HistoryRuntime>>();
export function releaseHistoryReader(project: ProjectStore, owner: HistoryRuntime) {
  queueMicrotask(() => {
    if (owner.users || owner.pending || owner.retired) return;
    owner.messageBatch.clear();
    disposeHistorySubscriptions(project, owner);
    owner.retired = true;
    owner.generation.current += 1;
    if (historyReaders.get(project)?.get(owner.key) === owner) {
      if (owner.argsRef.current.session) retainHistoryWindow(project, owner.key, owner.retentionToken);
      else updateSessionData(project, current => {
        const histories = { ...current.histories }; delete histories[owner.key];
        return { ...current, histories };
      });
    }
    if (owner.sessionId && owner.retentionToken) releaseHistoryIdentity(project, owner.sessionId, owner.retentionToken);
    for (const [identity, reader] of historyReaders.get(project) ?? []) {
      if (reader === owner) historyReaders.get(project)?.delete(identity);
    }
  });
}
export function holdHistoryRead(project: ProjectStore, owner: HistoryRuntime) {
  const release = project.holdRequest();
  owner.pending += 1;
  return () => {
    owner.pending -= 1;
    release();
    if (owner.users && owner.ready && !owner.reading.current && (owner.recoveryRequested.current || owner.steeringReadRequested)) {
      queueMicrotask(() => owner.recoverRef.current());
    }
    releaseHistoryReader(project, owner);
  };
}
export function readerFor(args: HistoryArgs, key: string, route: string | null) {
  let readers = historyReaders.get(args.projectScope);
  if (!readers) { readers = new Map(); historyReaders.set(args.projectScope, readers); }
  let reader = readers.get(key);
  if (reader && !historyOwnerCurrent(args.projectScope, reader)) {
    reader.retired = true;
    reader.generation.current += 1;
    reader.messageBatch.clear();
    disposeHistorySubscriptions(args.projectScope, reader);
    reader.definitionStop?.(); reader.definitionStop = null;
    readers.delete(key);
    reader = undefined;
  }
  if (!reader || reader.retired) {
    reader = createHistoryRuntime(args, key, route);
    const snapshot = args.projectScope.store.getState().sessions.histories[key];
    if (snapshot) {
      reader.initialSnapshot = snapshot;
      claimRetainedHistory(args.projectScope, key);
      reader.snapshotGeneration.current = snapshot.snapshotGeneration;
      reader.acceptedHistory.current = snapshot.history;
      if (snapshot.history && snapshot.history.kind !== "establishing") reader.settledHistoryRoute.current = route;
    }
    readers.set(key, reader);
  }
  reader.argsRef.current = args;
  return reader;
}

export type GovernancePage = Pick<AgentEventPage,
  "definitionPlans" | "governanceEvents" | "governanceReadThroughSequence" | "definitionSaveCommands" | "definitionSaveResults" | "initiativeMaterials">;

export function withGovernancePage(current: HistorySnapshot, page: GovernancePage): HistorySnapshot {
  return { ...current, governanceEvents: mergeGovernanceEvents(page.governanceEvents.filter(event => !ordinaryGovernance(event)),
    mergeOrdinaryGovernance(current.governanceEvents.filter(ordinaryGovernance), page.governanceEvents.filter(ordinaryGovernance)))
    .sort((left, right) => left.sequence - right.sequence),
    definitionPlans: page.definitionPlans ?? [],

    definitionSaveCommands: page.definitionSaveCommands ?? [], definitionSaveResults: page.definitionSaveResults ?? [],
    initiativeMaterials: page.initiativeMaterials ?? { proposals: [], initiatives: [] },
    materialRead: { loaded: true, loading: false, error: null } };
}

export function historyReadOutcome(current: HistorySnapshot, page: AgentEventPage, recovery = false) {
  if (!recovery && current.history?.kind === "unavailable" && page.history.kind !== "unavailable"
    && current.snapshotGeneration !== null && page.historySnapshotGeneration <= current.snapshotGeneration) {
    return { history: current.history, readError: current.readError };
  }
  return { history: page.history, readError: page.historyError ? new AppResponseError(page.historyError) : null };
}

export async function withSessionTranscript<T extends { session: AgentSession; transcript?: AgentEventPage }>(
  project: ProjectStore, session: AgentSession | null, request: () => Promise<T>,
): Promise<T> {
  const owner = session ? historyReaders.get(project)?.get(historyIdentity(session)) : undefined;
  owner?.messageBatch.flush();
  const release = owner ? holdHistoryRead(project, owner) : project.holdRequest();
  try {
    const result = await request();
    if (result.transcript && (!owner || historyOwnerCurrent(project, owner))) adoptSessionTranscript(project, result.transcript, result.session);
    return result;
  } finally { release(); }
}

function adoptSessionTranscript(project: ProjectStore, page: AgentEventPage, session: AgentSession) {
  if (session.projectId !== project.projectId) return;
  const key = historyIdentity(session);
  const owner = historyReaders.get(project)?.get(key);
  if (owner && !historyOwnerCurrent(project, owner)) return;
  owner?.messageBatch.flush();
  publishHistory(project, key, current => {
    if (current.snapshotGeneration !== null && page.historySnapshotGeneration < current.snapshotGeneration) return current;
    const sameSnapshot = current.snapshotGeneration === page.historySnapshotGeneration;
    const keepsRetainedWindow = sameSnapshot && current.events.length > 0;
    let preparation = projectPagePreparation(page, current.events, { value: current.contextPreparation, cursor: owner?.preparationCursor.current ?? null });
    let retry = projectPageRetry(page, current.events, { value: current.internalRetry, cursor: owner?.retryCursor.current ?? null });
    const outcome = historyReadOutcome(current, page);
    let merged = mergeSnapshotMessages(pageMessages(page), current.events, sameSnapshot, new Set(), page.messageRevisions);
    if (owner && !owner.retired) {
      owner.liveUpdates.current = owner.liveUpdates.current.filter(({ update }) => {
        if (update.sessionId !== session.id || update.historySnapshotGeneration !== page.historySnapshotGeneration) {
          return owner.reading.current && update.sessionId === session.id && update.historySnapshotGeneration > page.historySnapshotGeneration;
        }
        const projected = projectChatMessageUpdate({ kind: "established", sessionId: session.id }, null,
          merged, update, preparation.value, retry.value);
        if (projected.status !== "applied") return false;
        merged = projected.events;
        const cursor = { historySnapshotGeneration: update.historySnapshotGeneration, eventId: update.eventId, revision: update.revision };
        preparation = { value: projected.contextPreparation, cursor };
        retry = { value: projected.internalRetry, cursor };
        return false;
      });
    }
    if (owner && !owner.retired) {
      if (owner.snapshotGeneration.current !== page.historySnapshotGeneration) owner.commandPageRevisions.current.clear();
      owner.snapshotGeneration.current = page.historySnapshotGeneration;
      owner.acceptedCommandPage.current += 1;
      const revision = ++owner.contentRevision.current;
      for (const event of page.messages) owner.commandPageRevisions.current.set(event.eventId, revision);
      owner.acceptedHistory.current = outcome.history;
      owner.preparationCursor.current = preparation.cursor;
      owner.retryCursor.current = retry.cursor;
      owner.failedSessionId.current = outcome.history.kind === "unavailable" ? session.id : null;
      if (outcome.history.kind !== "establishing") owner.settledHistoryRoute.current = owner.boundRoute.current;
    }
    return withSubscriptionFailure(owner, {
      ...current, snapshotGeneration: page.historySnapshotGeneration,
      loadedPages: sameSnapshot ? Math.max(current.loadedPages, 1) : 1,
      events: merged,
      contextPreparation: preparation.value,
      internalRetry: retry.value,
      ...outcome,
      beforeCursor: keepsRetainedWindow ? current.beforeCursor : page.beforeCursor,
      hasMore: keepsRetainedWindow ? current.hasMore : page.hasMore,
    });
  }, owner?.initialSnapshot);
}

export function historyRouteIdentity(session: AgentSession): string {
  return [session.id, session.adapter, session.providerSessionId ?? "", session.providerWorkspace ?? ""].join("\u0000");
}

export function adoptEstablishedSessionPage(project: ProjectStore, session: AgentSession, page: AgentEventPage, draft?: { id: string; streamId: string }) {
  if (session.projectId !== project.projectId) return;
  const readers = historyReaders.get(project);
  const key = historyIdentity(session);
  const draftKey = draft ? "draft:" + draft.id : null;
  const owner = draftKey ? readers?.get(draftKey) : undefined;
  if (draft && draftKey && owner?.users && !owner.retired && !readers?.has(key)
      && owner.argsRef.current.visibleSessionId() === draft.streamId) {
    owner.messageBatch.flush();
    readers!.delete(draftKey);
    owner.key = key;
    owner.sessionId = session.id;
    owner.retentionToken = bindHistoryIdentity(project, session.id, key);
    owner.boundRoute.current = historyRouteIdentity(session);
    owner.argsRef.current = { ...owner.argsRef.current, session };
    readers!.set(key, owner);
    owner.recoveryRequested.current = true;
    updateSessionData(project, data => {
      if (!(draftKey in data.histories)) return data;
      const draftSnapshot = data.histories[draftKey]!;
      const histories = { ...data.histories, [key]: {
        ...(data.histories[key] ?? owner.initialSnapshot),
        presentationScope: draftSnapshot.presentationScope,
      } };
      delete histories[draftKey];
      return { ...data, histories };
    });
  }
  adoptSessionTranscript(project, page, session);
  if (owner?.key === key) {
    owner.recoverRef.current();
    void owner.readMaterials.current();
  }
}
