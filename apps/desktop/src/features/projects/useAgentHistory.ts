import { hasBoundChange } from "../../lib/sessionScope";
import { primeChatEvents, chatEventPosition } from "./history/projectionIndex";
import { useStore } from "zustand";
import { historyIdentity, publishHistory, type HistorySnapshot } from "../../state/project/sessionState";
import { observeReplayedInputPreviews } from "../../state/project/sessionQueueFeedback";
import { useCallback, useEffect, type SetStateAction } from "react";
import { listAgentEvents, readDefinitionMaterials, readDefinitionQualification } from "../../lib/desktop";
import { listen } from "../../lib/events";
import { toAppResponseError, AppResponseError, formatActionError, isNotAdmitted, type ApplicationCommandError } from "../../lib/errors";
import type { AgentMessageUpdate, AgentSession, AgentTurn, DefinitionQualification, SessionEvent } from "../../types/session";
import { subscribeHistoryGovernance } from "./history/governanceSubscriptions";
import { applyDefinitionQualification, qualificationKey } from "./history/definitionMaterials";
import { projectChatMessageUpdate } from "./chatEventProjection";
import { mergeAgentMessageUpdates } from "./history/messageMerge";
import { mergeEarlierPage } from "./history/earlierPageMerge";
import { presentationWorkMetrics } from "../chat/presentation/workMetrics";
import { mergePartPage, readFullMessageText, readMessagePartPage } from "./history/messageRanges";
import {
  commandPageSupersedesRead, disposeHistorySubscriptions, historyOwnerCurrent, historyReadOutcome, historyRouteIdentity, holdHistoryRead,
  mergeGovernanceEvents, mergeOrdinaryGovernance, mergeSnapshotMessages, ordinaryGovernance, pageMessages,
  projectPagePreparation, projectPageRetry, readerFor, recordSubscriptionFailure, releaseHistoryReader,
  withGovernancePage, withSubscriptionFailure,
  type GovernancePage, type HistoryArgs, type PreparationProjection, type RetryProjection,
} from "./history/historyReader";

export function useAgentHistory(args: HistoryArgs) {
  const projectScope = args.projectScope;
  const routeIdentity = args.session ? historyRouteIdentity(args.session) : null;
  const key = args.session ? historyIdentity(args.session) : `draft:${args.draftId ?? "empty"}`;
  const owner = readerFor(args, key, routeIdentity);
  const { argsRef, boundRoute, generation, contentRevision, snapshotGeneration,
    commandPageRevisions, acceptedCommandPage, acceptedHistory, settledHistoryRoute, currentGovernanceEventIds,
    liveRevision, liveUpdates, reading, readOwner, recoveryRequested, recoverRef, failedSessionId, preparationCursor,
    retryCursor } = owner;
  const snapshot = useStore(projectScope.store, state => state.sessions.histories[key] ?? owner.initialSnapshot);
  const currentSnapshot = () => owner.publication ?? projectScope.store.getState().sessions.histories[owner.key] ?? owner.initialSnapshot;
  const publish = (run: () => void) => {
    if (!historyOwnerCurrent(projectScope, owner)) return;
    if (owner.publication) { run(); return; }
    const previous = currentSnapshot();
    owner.publication = previous;
    try { run(); }
    finally {
      const accepted = owner.publication;
      owner.publication = null;
      if (accepted && (accepted !== previous || previous.snapshotGeneration !== owner.snapshotGeneration.current)) {
        publishHistory(projectScope, owner.key, () => withSubscriptionFailure(owner, { ...accepted,
          snapshotGeneration: owner.snapshotGeneration.current }));
      }
    }
  };
  function field<K extends keyof HistorySnapshot>(name: K): [HistorySnapshot[K], (next: SetStateAction<HistorySnapshot[K]>) => void] {
    return [snapshot[name], next => {
      if (!historyOwnerCurrent(projectScope, owner)) return;
      const update = (current: HistorySnapshot) => {
        const value = typeof next === "function" ? (next as (value: HistorySnapshot[K]) => HistorySnapshot[K])(current[name]) : next;
        return Object.is(value, current[name]) ? current : { ...current, [name]: value };
      };
      if (owner.publication) owner.publication = update(owner.publication);
      else publishHistory(projectScope, owner.key, current => withSubscriptionFailure(owner, update(current)), owner.initialSnapshot);
    }];
  }
  const [events, setEventsRaw] = field("events");
  const eventsRef = { get current() { return currentSnapshot().events; }, set current(value: SessionEvent[]) { setEventsRaw(value); } };
  const [contextPreparation, setContextPreparationRaw] = field("contextPreparation");
  const contextPreparationRef = { get current() { return currentSnapshot().contextPreparation; } };
  const [internalRetry, setInternalRetryRaw] = field("internalRetry");
  const internalRetryRef = { get current() { return currentSnapshot().internalRetry; } };
  const [governanceEvents, setGovernanceEvents] = field("governanceEvents");
  const [history, setHistory] = field("history");
  const [readError, setReadError] = field("readError");
  const [beforeCursor, setBeforeCursor] = field("beforeCursor");
  const [hasMore, setHasMore] = field("hasMore");
  const [loadingEarlier, setLoadingEarlier] = field("loadingEarlier");
  const [earlierError, setEarlierError] = field("earlierError");
  const [, setLoadedPages] = field("loadedPages");
  const [definitionPlans, setDefinitionPlans] = field("definitionPlans");
  const [definitionSaveResults, setDefinitionSaveResults] = field("definitionSaveResults");
  const [definitionSaveCommands, setDefinitionSaveCommands] = field("definitionSaveCommands");
  const [initiativeMaterials] = field("initiativeMaterials");
  const [materialRead, setMaterialRead] = field("materialRead");
  const materialsInUse = (session: AgentSession | null | undefined) =>
    hasBoundChange(session) || owner.materialConsumers > 0;

  const writeGovernancePage = useCallback((page: GovernancePage) => {
    if (!historyOwnerCurrent(projectScope, owner)) return;
    owner.governanceRevision += 1;
    if (owner.publication) owner.publication = withGovernancePage(owner.publication, page);
    else publishHistory(projectScope, owner.key, current => withSubscriptionFailure(owner, withGovernancePage(current, page)), owner.initialSnapshot);
  }, [projectScope, key]);

  function requestQualification(session: AgentSession, proposalEventId: string, fingerprint: string, cacheKey: string) {
    if (!materialsInUse(session)) return;
    if (owner.qualificationRequest) {
      owner.qualificationPending.set(cacheKey, { session, proposalEventId, fingerprint, cacheKey });
      return;
    }
    const sameRoute = () => argsRef.current.session?.id === session.id;
    const publishQualification = (result: DefinitionQualification) => {
      owner.qualifications.set(cacheKey, result);
      publishHistory(projectScope, owner.key, current => ({
        ...current, definitionPlans: applyDefinitionQualification(current.definitionPlans, result, false, fingerprint),
      }), owner.initialSnapshot);
    };
    owner.qualificationRequest = readDefinitionQualification(session.projectId, proposalEventId)
      .then(result => {
        if (!sameRoute() || !historyOwnerCurrent(projectScope, owner) || result.proposalEventId !== proposalEventId) return;
        const missing = result.state === "notApplicable" && result.reason === "proposal-unavailable" && result.fingerprint === null;
        if (missing || result.fingerprint === fingerprint) publishQualification(result);
      })
      .catch(reason => {
        if (!sameRoute() || !historyOwnerCurrent(projectScope, owner)) return;
        const error = toAppResponseError(reason, "Unable to verify the current proposal target");
        publishQualification({ proposalEventId, fingerprint, state: "notApplicable", reason: "qualification-read-failed", basis: "", diagnostics: [error] });
      })
      .finally(() => {
        owner.qualificationRequest = null;
        const next = owner.qualificationPending.entries().next().value;
        if (next) {
          owner.qualificationPending.delete(next[0]);
          const pending = next[1];
          if (!owner.retired) requestQualification(pending.session, pending.proposalEventId, pending.fingerprint, pending.cacheKey);
        }
      });
  }

  owner.readMaterials.current = () => {
    const { session, enabled } = argsRef.current;
    if (!materialsInUse(session)) return Promise.resolve(null);
    if (owner.materialRequest) return owner.materialRequest;
    if (!enabled || !session || !historyOwnerCurrent(projectScope, owner) || !owner.users && !owner.materialConsumers) return Promise.resolve(null);
    const release = holdHistoryRead(projectScope, owner);
    const sameRoute = () => argsRef.current.session?.id === session.id
      && argsRef.current.session.providerSessionId === session.providerSessionId
      && argsRef.current.session.providerWorkspace === session.providerWorkspace;
    owner.materialRequest = Promise.resolve().then(async () => {
      let error: ApplicationCommandError | null = null;
      let qualify = false;
      try {
        do {
          if (owner.materialQualify) { owner.materialQualify = false; qualify = true; }
          error = null;
          owner.materialDirty = false;
          const revision = ++owner.governanceRevision;
          setMaterialRead(current => ({ ...current, loading: true }));
          try {
            const page = await readDefinitionMaterials(session.id);
            if (!sameRoute() || !historyOwnerCurrent(projectScope, owner)) return null;
            if (revision !== owner.governanceRevision || owner.materialDirty) { owner.materialDirty = true; continue; }
            let observedPlans = page.definitionPlans ?? [];
            const checks: { proposalEventId: string; fingerprint: string; cacheKey: string }[] = [];
            for (const plan of page.definitionPlans ?? []) {
              if (plan.abandoned || plan.terminal || !plan.currentProposalEventId || !plan.fingerprint) continue;
              const cacheKey = qualificationKey(plan.currentProposalEventId, plan.fingerprint, plan.qualificationBasis ?? null);
              if (!cacheKey) continue;
              const cached = owner.qualifications.get(cacheKey);
              observedPlans = applyDefinitionQualification(observedPlans, cached ?? {
                proposalEventId: plan.currentProposalEventId, fingerprint: plan.fingerprint,
                state: "checking", reason: null, basis: null, diagnostics: [],
              }, true, plan.fingerprint);
              if (qualify || !cached || cached.state === "initiative") {
                checks.push({ proposalEventId: plan.currentProposalEventId, fingerprint: plan.fingerprint, cacheKey });
              }
            }
            publish(() => writeGovernancePage({ ...page, definitionPlans: observedPlans }));
            for (const check of checks) requestQualification(session, check.proposalEventId, check.fingerprint, check.cacheKey);
            if (owner.users && page.governanceReadThroughSequence !== null) void argsRef.current.onGovernanceRead(session, page.governanceReadThroughSequence);
            qualify = false;
          } catch (reason) {
            const readError = toAppResponseError(reason, "Unable to read saved proposal materials");
            if (!sameRoute() || !historyOwnerCurrent(projectScope, owner)) return readError;
            if (revision === owner.governanceRevision && !owner.materialDirty) {
              error = readError;
              setMaterialRead(current => ({ ...current, loading: false, error }));
            } else owner.materialDirty = true;
          }
        } while (owner.materialDirty && (owner.materialConsumers || owner.users && hasBoundChange(session)));
        return error;
      } finally {
        owner.materialRequest = null;
        owner.materialReadOnce = true;
        if (!owner.retired && sameRoute()) setMaterialRead(current => ({ ...current, loading: false }));
        release();
      }
    });
    return owner.materialRequest;
  };

  const retainMaterials = useCallback(() => {
    if (!owner.materialConsumers && owner.materialRequest && !hasBoundChange(owner.argsRef.current.session)) {
      owner.materialDirty = true;
    }
    owner.materialConsumers += 1;
    void owner.readMaterials.current();
    return () => {
      owner.materialConsumers -= 1;
      if (!materialsInUse(owner.argsRef.current.session)) owner.qualificationPending.clear();
    };
  }, [projectScope, key]);
  const refreshMaterials = useCallback(() => {
    owner.materialQualify = true;
    if (owner.materialRequest) { owner.materialDirty = true; owner.governanceRevision += 1; }
    return owner.readMaterials.current();
  }, [projectScope, key]);
  const retryMaterials = useCallback(() => { void refreshMaterials(); }, [refreshMaterials]);

  const writeEvents = useCallback((next: SetStateAction<SessionEvent[]>) => {
    const resolved = typeof next === "function" ? next(eventsRef.current) : next;
    primeChatEvents(resolved);
    setEventsRaw(resolved);
  }, [projectScope, key]);
  const writePreparation = useCallback((next: PreparationProjection) => {
    preparationCursor.current = next.cursor;
    setContextPreparationRaw(next.value);
  }, [projectScope, key]);
  const writeRetry = useCallback((next: RetryProjection) => {
    retryCursor.current = next.cursor;
    setInternalRetryRaw(next.value);
  }, [projectScope, key]);

  const setEvents = useCallback((next: SetStateAction<SessionEvent[]>) => {
    owner.messageBatch.flush();
    contentRevision.current += 1;
    writeEvents(next);
  }, [projectScope, key, writeEvents]);

  const applyMessageUpdates = useCallback((updates: readonly AgentMessageUpdate[]) => {
    if (!historyOwnerCurrent(projectScope, owner)) return;
    const visible = argsRef.current.session?.id ?? argsRef.current.visibleSessionId();
    const accepted: AgentMessageUpdate[] = [];
    for (const update of updates) {
      if (visible !== update.sessionId && visible !== update.streamSessionId) continue;
      if (snapshotGeneration.current === null) {
        if (reading.current || owner.sessionId === null) {
          liveUpdates.current.push({ arrival: ++liveRevision.current, update });
          if (owner.sessionId === null && liveUpdates.current.length > 64) liveUpdates.current.shift();
          contentRevision.current += 1;
        }
        continue;
      }
      if (update.historySnapshotGeneration !== snapshotGeneration.current) continue;
      const arrival = ++liveRevision.current;
      if (reading.current) liveUpdates.current.push({ arrival, update });
      contentRevision.current += 1;
      accepted.push(update);
    }
    if (!accepted.length) return;
    presentationWorkMetrics.batchReceived += updates.length;
    const fresh = accepted.filter(update => {
      const position = chatEventPosition(eventsRef.current, update.eventId);
      return update.revision > (position === undefined ? 0 : eventsRef.current[position]!.liveRevision ?? 0);
    });
    if (!fresh.length) return;
    const merged = mergeAgentMessageUpdates(fresh);
    presentationWorkMetrics.batchFolded += accepted.length - merged.length;
    const surface = visible === accepted[0]!.sessionId
      ? { kind: "established" as const, sessionId: accepted[0]!.sessionId }
      : { kind: "draft" as const };
    let events = eventsRef.current;
    let preparation = contextPreparationRef.current;
    let retry = internalRetryRef.current;
    let latest: AgentMessageUpdate | null = null;
    let applied = false;
    for (const update of merged) {
      const result = projectChatMessageUpdate(surface, visible === update.streamSessionId ? update.streamSessionId : null,
        events, update, preparation, retry);
      if (result.status !== "applied") continue;
      events = result.events;
      preparation = result.contextPreparation;
      retry = result.internalRetry;
      latest = update;
      applied = true;
    }
    if (!applied || !latest) return;
    presentationWorkMetrics.batchPublished += 1;
    writeEvents(events);
    writePreparation({
      value: preparation,
      cursor: { historySnapshotGeneration: latest.historySnapshotGeneration, eventId: latest.eventId, revision: latest.revision },
    });
    writeRetry({
      value: retry,
      cursor: { historySnapshotGeneration: latest.historySnapshotGeneration, eventId: latest.eventId, revision: latest.revision },
    });
  }, [projectScope, key, writeEvents, writePreparation, writeRetry]);

  owner.messageBatch.consume = updates => publish(() => {
    applyMessageUpdates(updates);
  });

  const reset = useCallback(() => publish(() => {
    owner.messageBatch.clear();
    generation.current += 1;
    contentRevision.current += 1;
    snapshotGeneration.current = null;
    commandPageRevisions.current.clear();
    acceptedCommandPage.current = 0;
    acceptedHistory.current = null;
    settledHistoryRoute.current = null;
    currentGovernanceEventIds.current.clear();
    liveUpdates.current = [];
    recoveryRequested.current = false;
    owner.steeringReadRequested = false;
    readOwner.current += 1;
    reading.current = false;
    owner.earlierRequest.current = null;
    owner.governanceRevision += 1;
    owner.qualifications.clear();
    owner.qualificationPending.clear();
    owner.materialQualify = false;
    owner.materialDirty = false;
    failedSessionId.current = null;
    writeEvents([]);
    writePreparation({ value: null, cursor: null });
    writeRetry({ value: null, cursor: null });
    setGovernanceEvents([]);
    setHistory(null);
    setReadError(null);
    setBeforeCursor(null);
    setHasMore(false);
    setLoadedPages(0);
    setLoadingEarlier(false);
    setEarlierError(null);
    setDefinitionPlans([]);
    setDefinitionSaveCommands([]);
    setDefinitionSaveResults([]);
    setMaterialRead({ loaded: false, loading: false, error: null });
  }), [projectScope, key, writeEvents, writePreparation, writeRetry]);

  useEffect(() => {
    const previous = boundRoute.current;
    boundRoute.current = routeIdentity;
    if (previous !== routeIdentity && argsRef.current.session) {
      generation.current += 1;
      recoveryRequested.current = true;
      recoverRef.current();
    }
  }, [owner, routeIdentity]);

  const readLatest = useCallback(async (session: AgentSession, retryHistory: boolean, replaceOngoing = false, restoreHistory = retryHistory, forceNative = false): Promise<void> => {
    if (!historyOwnerCurrent(projectScope, owner)) return;
    owner.messageBatch.flush();
    if (!owner.ready) {
      if (!owner.users || owner.retired) return;
      recoveryRequested.current = true;
      owner.retryAfterSubscription ||= retryHistory;
      owner.restoreRequested ||= restoreHistory;
      return owner.ensureSubscriptions.current();
    }
    if (reading.current && !replaceOngoing) { recoveryRequested.current = true; return; }
    owner.steeringReadRequested = false;
    const release = holdHistoryRead(projectScope, owner);
    reading.current = true;
    const readId = ++readOwner.current;
    const request = ++generation.current;
    const revision = contentRevision.current;
    const liveAtStart = liveRevision.current;
    const commandPageAtStart = acceptedCommandPage.current;
    const hadRetainedWindow = currentSnapshot().events.length > 0;
    try {
      const page = await listAgentEvents(session.id, null, 50, retryHistory || (forceNative && !hadRetainedWindow), restoreHistory, false);
      owner.messageBatch.flush();
      const currentSession = argsRef.current.session;
      if (!historyOwnerCurrent(projectScope, owner) || request !== generation.current || (argsRef.current.session?.id ?? argsRef.current.visibleSessionId()) !== session.id
        || currentSession?.providerSessionId !== session.providerSessionId
        || currentSession?.providerWorkspace !== session.providerWorkspace || currentSession?.adapter !== session.adapter) return;
      if (snapshotGeneration.current !== null && page.historySnapshotGeneration < snapshotGeneration.current) return;
      publish(() => {
      const sameSnapshot = snapshotGeneration.current === page.historySnapshotGeneration;
      const preserveCommandMetadata = sameSnapshot && commandPageSupersedesRead(owner, commandPageAtStart, "page");
      const concurrentLiveIds = new Set<string>();
      if (sameSnapshot) {
        for (const [eventId, acceptedRevision] of commandPageRevisions.current) {
          if (acceptedRevision > revision) concurrentLiveIds.add(eventId);
        }
      } else {
        commandPageRevisions.current.clear();
      }
      contentRevision.current += 1;
      const concurrentUpdates = liveUpdates.current.filter(({ arrival }) => arrival > liveAtStart);
      let merged = mergeSnapshotMessages(pageMessages(page), sameSnapshot ? eventsRef.current : [],
        sameSnapshot, concurrentLiveIds, page.messageRevisions);
      let projectedPreparation = projectPagePreparation(page, eventsRef.current, {
        value: contextPreparationRef.current, cursor: preparationCursor.current,
      });
      let projectedRetry = projectPageRetry(page, eventsRef.current, {
        value: internalRetryRef.current, cursor: retryCursor.current,
      });
      for (const { update } of concurrentUpdates) {
        if (update.sessionId !== session.id
          || update.historySnapshotGeneration !== page.historySnapshotGeneration) continue;
        const projected = projectChatMessageUpdate({ kind: "established", sessionId: session.id }, null,
          merged, update, projectedPreparation.value, projectedRetry.value);
        if (projected.status !== "applied") continue;
        merged = projected.events;
        projectedPreparation = {
          value: projected.contextPreparation,
          cursor: { historySnapshotGeneration: update.historySnapshotGeneration, eventId: update.eventId, revision: update.revision },
        };
        projectedRetry = {
          value: projected.internalRetry,
          cursor: { historySnapshotGeneration: update.historySnapshotGeneration, eventId: update.eventId, revision: update.revision },
        };
      }
      writeEvents(merged);
      writePreparation(projectedPreparation);
      writeRetry(projectedRetry);
      observeReplayedInputPreviews(projectScope, session.id, page.matchedInputTurnIds ?? []);
      setEarlierError(null);
      setGovernanceEvents(current => mergeOrdinaryGovernance(current, page.governanceEvents.filter(ordinaryGovernance)).sort((a, b) => a.sequence - b.sequence));
      snapshotGeneration.current = page.historySnapshotGeneration;
      const mergedSnapshot = currentSnapshot();
      setLoadedPages(sameSnapshot ? Math.max(mergedSnapshot.loadedPages, 1) : 1);
      if (!preserveCommandMetadata) {
        const continuesGap = retryHistory && !mergedSnapshot.hasMore && page.hasMore && Boolean(page.beforeCursor)
          && (mergedSnapshot.history?.kind === "partial" || page.history.kind === "partial");
        const keepsRetainedWindow = sameSnapshot && hadRetainedWindow && !continuesGap;
        setBeforeCursor(keepsRetainedWindow ? mergedSnapshot.beforeCursor : page.beforeCursor);
        setHasMore(keepsRetainedWindow ? mergedSnapshot.hasMore : page.hasMore);
      }
      if (restoreHistory || !preserveCommandMetadata) {
        const outcome = historyReadOutcome(currentSnapshot(), page, restoreHistory);
        setHistory(outcome.history);
        acceptedHistory.current = outcome.history;
        if (outcome.history.kind !== "establishing") settledHistoryRoute.current = boundRoute.current;
        setReadError(outcome.readError);
        failedSessionId.current = outcome.history.kind === "unavailable" ? session.id : null;
        if (failedSessionId.current) recoveryRequested.current = false;
      }
      if (owner.users && !preserveCommandMetadata && page.governanceReadThroughSequence !== null) {
        void argsRef.current.onGovernanceRead(session, page.governanceReadThroughSequence);
      }
      });
    } catch (reason) {
      owner.messageBatch.flush();
      if (!historyOwnerCurrent(projectScope, owner) || request !== generation.current || (argsRef.current.session?.id ?? argsRef.current.visibleSessionId()) !== session.id
        || argsRef.current.session?.providerSessionId !== session.providerSessionId
        || argsRef.current.session?.providerWorkspace !== session.providerWorkspace
        || argsRef.current.session?.adapter !== session.adapter) return;
      if (!restoreHistory && commandPageSupersedesRead(owner, commandPageAtStart, "failure")) return;
      failedSessionId.current = session.id;
      if (isNotAdmitted(reason)) recoveryRequested.current = false;
      const error = toAppResponseError(reason, "Unable to read Agent history");
      settledHistoryRoute.current = boundRoute.current;
      setReadError(error);
      const unavailable = { kind: "unavailable" as const, reason: formatActionError(error, "Unable to read Agent history"), retryable: true };
      setHistory(unavailable);
      acceptedHistory.current = unavailable;
    } finally {
      if (readId === readOwner.current) {
        reading.current = false;
        liveUpdates.current = [];
      }
      release();
    }
  }, [projectScope, key, writeEvents, writePreparation, writeRetry]);

  owner.ensureSubscriptions.current = () => {
    if (owner.subscriptionPending) return owner.subscriptionPending;
    if (owner.ready || !owner.users || !historyOwnerCurrent(projectScope, owner)) return Promise.resolve();
    const release = holdHistoryRead(projectScope, owner);
    let failed = false;
    const fail = (reason: unknown) => {
      if (!failed) { failed = true; owner.subscriptionError = null; }
      recordSubscriptionFailure(projectScope, owner, reason);
      disposeHistorySubscriptions(projectScope, owner);
    };
    const acquire = async (install: () => Promise<() => void>) => {
      try {
        owner.stops.push(await install());
        if (failed || !historyOwnerCurrent(projectScope, owner)) disposeHistorySubscriptions(projectScope, owner);
      } catch (reason) { fail(reason); }
    };
    owner.subscriptionPending = Promise.all([
      acquire(() => listen<AgentMessageUpdate>("sdable-agent-message-updated", ({ payload }) => {
        const visible = argsRef.current.session?.id ?? argsRef.current.visibleSessionId();
        if (!owner.users || !historyOwnerCurrent(projectScope, owner) || !argsRef.current.enabled
          || (visible !== payload.sessionId && visible !== payload.streamSessionId)) return;
        const position = chatEventPosition(eventsRef.current, payload.eventId);
        const current = position === undefined ? undefined : eventsRef.current[position];
        const firstText = snapshotGeneration.current === payload.historySnapshotGeneration
          && payload.revision > (current?.liveRevision ?? 0)
          && payload.parts.some(({ index, part }) => {
            if (part.kind !== "text" || !part.text.trim()) return false;
            const previous = current?.parts[index - (current.partWindow?.start ?? 0)];
            if (previous?.id === part.id) return previous.kind !== "text" || !previous.text.trim();
            return !current?.parts.some(prior => prior.id === part.id && prior.kind === "text" && prior.text.trim());
          });
        owner.messageBatch.enqueue(payload, firstText);
      })),
      acquire(() => listen<AgentTurn>("sdable-agent-turn-updated", ({ payload }) => {
        const selected = argsRef.current.session;
        if (owner.users && owner.ready && historyOwnerCurrent(projectScope, owner) && selected?.id === payload.sessionId && payload.phase === "terminal") {
          owner.messageBatch.flush();
        }
      })),
      acquire(() => listen<string>("sdable-agent-steering-committed", ({ payload }) => {
        if (!owner.users || !historyOwnerCurrent(projectScope, owner) || argsRef.current.session?.id !== payload) return;
        owner.steeringReadRequested = true;
        recoverRef.current();
      })),
    ]).then(() => {
      owner.subscriptionPending = null;
      if (!failed && owner.users && historyOwnerCurrent(projectScope, owner)) {
        owner.ready = true;
        owner.subscriptionError = null;
      } else {
        disposeHistorySubscriptions(projectScope, owner);
        if (failed) {
          recoveryRequested.current = false;
          owner.retryAfterSubscription = false;
          owner.restoreRequested = false;
        }
      }
      release();
      const { session, enabled } = argsRef.current;
      if (owner.ready && owner.users && enabled && session && recoveryRequested.current && (!reading.current || owner.retryAfterSubscription)) {
        recoveryRequested.current = false;
        const retryHistory = owner.retryAfterSubscription;
        const restoreHistory = owner.restoreRequested;
        owner.retryAfterSubscription = false;
        owner.restoreRequested = false;
        return readLatest(session, retryHistory, retryHistory, restoreHistory, currentSnapshot().snapshotGeneration !== null);
      }
      if (owner.ready) recoverRef.current();
      return undefined;
    });
    return owner.subscriptionPending;
  };

  recoverRef.current = () => {
    if (!owner.users || !historyOwnerCurrent(projectScope, owner)
      || (!recoveryRequested.current && !owner.steeringReadRequested)) return;
    if (!owner.ready) { void owner.ensureSubscriptions.current(); return; }
    if (reading.current) return;
    const { session, enabled } = argsRef.current;
    if (owner.steeringReadRequested && !recoveryRequested.current) {
      if (enabled && session) void readLatest(session, false);
      return;
    }
    recoveryRequested.current = false;
    const retryHistory = owner.retryAfterSubscription;
    const restoreHistory = owner.restoreRequested;
    owner.retryAfterSubscription = false;
    owner.restoreRequested = false;
    if (enabled && session) void readLatest(session, retryHistory, retryHistory, restoreHistory, currentSnapshot().snapshotGeneration !== null);
  };

  useEffect(() => {
    if (!args.enabled) return;
    if (!historyOwnerCurrent(projectScope, owner)) return;
    owner.users += 1;
    if (owner.users > 1) return () => { owner.users -= 1; if (!owner.users) owner.stop?.(); };
    const releaseScope = projectScope.retain();
    const recoverVisible = () => {
      if (!owner.users || owner.retired) return;
      const visible = argsRef.current.session;
      if (visible) {
        if (owner.materialReadOnce && owner.materialRequest) { owner.materialDirty = true; owner.governanceRevision += 1; }
        void owner.readMaterials.current();
      }
    };
    const recoverWhenVisible = () => {
      owner.messageBatch.flush();
      if (document.visibilityState === "visible") recoverVisible();
    };
    owner.definitionStop ??= subscribeHistoryGovernance(projectScope, owner);
    if (argsRef.current.session) recoveryRequested.current = true;
    if (argsRef.current.session) {
      owner.materialEntries += 1;
      if (owner.materialReadOnce && owner.materialEntries > 1 && owner.materialRequest) { owner.materialDirty = true; owner.governanceRevision += 1; }
      void owner.readMaterials.current();
    }
    window.addEventListener("focus", recoverVisible);
    document.addEventListener("visibilitychange", recoverWhenVisible);
    if (owner.ready) recoverRef.current();
    else void owner.ensureSubscriptions.current();
    owner.stop = () => {
      owner.messageBatch.flush();
      if (!owner.subscriptionPending) disposeHistorySubscriptions(projectScope, owner);
      owner.definitionStop?.();
      owner.definitionStop = null;
      window.removeEventListener("focus", recoverVisible);
      document.removeEventListener("visibilitychange", recoverWhenVisible);
      releaseScope();
      releaseHistoryReader(projectScope, owner);
    };
    return () => { owner.users -= 1; if (!owner.users) owner.stop?.(); };
  }, [projectScope, owner, args.enabled]);

  const retry = useCallback(() => {
    const { session, enabled } = argsRef.current;
    if (enabled && session) void readLatest(session, true, true);
  }, [projectScope, key, readLatest]);

  const loadEarlier = useCallback(async (): Promise<boolean> => {
    owner.messageBatch.flush();
    const { session } = argsRef.current;
    const current = currentSnapshot();
    const { beforeCursor, hasMore } = current;
    if (!session || !hasMore || beforeCursor === null || owner.earlierRequest.current) return true;
    const release = holdHistoryRead(projectScope, owner);
    const earlierRequest = Symbol();
    owner.earlierRequest.current = earlierRequest;
    const request = generation.current;
    const requestedSnapshot = snapshotGeneration.current;
    const commandPageAtStart = acceptedCommandPage.current;
    const requestedRoute = boundRoute.current;
    const existing = current.events;
    const keepsRoute = () => historyOwnerCurrent(projectScope, owner) && (argsRef.current.session?.id ?? argsRef.current.visibleSessionId()) === session.id
      && argsRef.current.session?.providerSessionId === session.providerSessionId
      && argsRef.current.session?.providerWorkspace === session.providerWorkspace
      && argsRef.current.session?.adapter === session.adapter;
    const failure = (reason: unknown) => {
      if (typeof reason === "string") { setEarlierError(reason); return; }
      const error = toAppResponseError(reason, "Unable to read earlier Agent history");
      setEarlierError(error instanceof AppResponseError ? error.message : "Unable to read earlier Agent history");
    };
    setLoadingEarlier(true);
    setEarlierError(null);
    try {
      const page = await listAgentEvents(session.id, beforeCursor, 50, current.earlierError !== null, true, false);
      owner.messageBatch.flush();
      if (!keepsRoute() || requestedRoute !== boundRoute.current) return true;
      if (request !== generation.current) {
        failure("Agent history changed while loading earlier messages; retry loading history");
        return false;
      }
      if (snapshotGeneration.current !== requestedSnapshot || page.historySnapshotGeneration !== requestedSnapshot) {
        failure("Agent history snapshot changed; retry loading history");
        return false;
      }
      const incoming = pageMessages(page);
      if (page.history.kind === "unavailable" && incoming.length === 0) {
        failure(page.historyError ? new AppResponseError(page.historyError) : page.history.reason);
        return false;
      }
      if (page.hasMore && (!page.beforeCursor || page.beforeCursor === beforeCursor)) {
        failure("原生历史页未提供前进的游标，已保留当前窗口");
        return false;
      }
      if (incoming.length === 0 && page.hasMore) {
        failure("Agent history returned no earlier messages; retry loading history");
        return false;
      }
      const merged = mergeEarlierPage(existing, eventsRef.current, incoming, page.messageRevisions);
      publish(() => {
      writeEvents(merged);
      writePreparation(projectPagePreparation(page, eventsRef.current, {
        value: contextPreparationRef.current, cursor: preparationCursor.current,
      }));
      writeRetry(projectPageRetry(page, eventsRef.current, {
        value: internalRetryRef.current, cursor: retryCursor.current,
      }));
      setGovernanceEvents(current => mergeOrdinaryGovernance(current, page.governanceEvents.filter(ordinaryGovernance)).sort((a, b) => a.sequence - b.sequence));
      setBeforeCursor(page.beforeCursor);
      setHasMore(page.hasMore);
      setLoadedPages(count => count + 1);
      setEarlierError(null);
      if (!commandPageSupersedesRead(owner, commandPageAtStart, "page")) {
        const outcome = historyReadOutcome(currentSnapshot(), page);
        if (outcome.history.kind !== "establishing") settledHistoryRoute.current = boundRoute.current;
        setHistory(outcome.history);
        acceptedHistory.current = outcome.history;
        setReadError(outcome.readError);
        failedSessionId.current = outcome.history.kind === "unavailable" ? session.id : null;
      }
      });
      return true;
    } catch (reason) {
      if (!keepsRoute() || requestedRoute !== boundRoute.current) return true;
      if (commandPageSupersedesRead(owner, commandPageAtStart, "failure")) return true;
      if (isNotAdmitted(reason)) return false;
      failure(reason);
      return false;
    } finally {
      if (owner.earlierRequest.current === earlierRequest) {
        owner.earlierRequest.current = null;
        setLoadingEarlier(false);
      }
      release();
    }
  }, [projectScope, key, beforeCursor, hasMore, loadingEarlier, writeEvents, writePreparation, writeRetry]);

  const loadMessageParts = useCallback(async (eventId: string) => {
    owner.messageBatch.flush();
    const { session } = argsRef.current;
    const current = eventsRef.current.find(event => event.eventId === eventId);
    const window = current?.partWindow;
    if (!session || !current || !window || window.start <= 0) return false;
    const release = holdHistoryRead(projectScope, owner);
    const generation = snapshotGeneration.current;
    const boundary = window.start;
    try {
      const page = await readMessagePartPage(session.id, eventId, boundary);
      owner.messageBatch.flush();
      if (page.sessionId !== session.id || page.eventId !== eventId) {
        throw new Error("Agent message identity changed while loading earlier parts");
      }
      if (generation !== null && (snapshotGeneration.current !== generation
        || page.historySnapshotGeneration !== generation)) {
        throw new Error("Agent history snapshot changed; reload the message parts");
      }
      const latest = eventsRef.current.find(event => event.eventId === eventId);
      if (!latest) throw new Error("Agent message is no longer part of this conversation");
      if ((latest.partWindow?.start ?? 0) !== boundary) return false;
      if (page.parts.length === 0) {
        if (page.hasMoreBefore) throw new Error("Agent message Part page returned no earlier parts; retry");
        return false;
      }
      if (page.start + page.parts.length !== boundary) {
        throw new Error("Agent message Part page is no longer contiguous");
      }
      let merged = false;
      setEvents(events => {
        const message = events.find(event => event.eventId === eventId);
        if (!message || (message.partWindow?.start ?? 0) !== boundary) return events;
        const next = mergePartPage(message, page);
        if (!next) return events;
        merged = true;
        return events.map(event => event.eventId === eventId ? next : event);
      });
      return merged;
    } finally {
      release();
    }
  }, [projectScope, key, setEvents]);

  const copyMessageText = useCallback(async (eventId: string) => {
    owner.messageBatch.flush();
    const { session } = argsRef.current;
    const event = eventsRef.current.find(item => item.eventId === eventId);
    if (!session || !event) throw new Error("Agent message is no longer available");
    return readFullMessageText(session.id, event);
  }, [projectScope, key]);

  const recordGovernanceEvent = useCallback((sessionId: string, event: SessionEvent) => {
    if ((argsRef.current.session?.id ?? argsRef.current.visibleSessionId()) !== sessionId) return;
    contentRevision.current += 1;
    owner.governanceRevision += 1;
    currentGovernanceEventIds.current.add(event.eventId);
    setGovernanceEvents((current) => ordinaryGovernance(event) ? mergeOrdinaryGovernance(current, [event]) : mergeGovernanceEvents([event], current));
  }, [projectScope, key]);

  const visibleRoute = boundRoute.current === routeIdentity;
  const showHistoricalMaterials = visibleRoute && (routeIdentity === null || settledHistoryRoute.current === routeIdentity);
  const visibleGovernanceEvents = visibleRoute ? governanceEvents.filter(event =>
    showHistoricalMaterials || currentGovernanceEventIds.current.has(event.eventId)) : [];
  return { presentationScope: snapshot.presentationScope, events, setEvents,
    governanceEvents, visibleGovernanceEvents, showHistoricalMaterials,
    contextPreparation, internalRetry, history, readError, hasMore, loadingEarlier, earlierError,

    definitionPlans: visibleRoute ? definitionPlans : [],
    definitionSaveCommands: visibleRoute ? definitionSaveCommands : [],
    definitionSaveResults: visibleRoute ? definitionSaveResults : [],
    initiativeMaterials: visibleRoute ? initiativeMaterials : undefined,
    materialRead, retainMaterials, retryMaterials, refreshMaterials,
    reset: () => { if (!argsRef.current.session) reset(); }, retry, loadEarlier, loadMessageParts, copyMessageText, recordGovernanceEvent };
}
