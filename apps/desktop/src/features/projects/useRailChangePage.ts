import { useCallback, useEffect, useRef, useState } from "react";
import { readBoardSummaryRevisions, subscribeBoardSummaries, type BoardSummarySignal } from "../../actions/boardSummarySubscriptions";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { observeSummaryRevision, primeSummaryRevision } from "../../actions/summaryRevisionSync";
import { subscribeProjectionSignals, type WorkRoundSummaryUpdate } from "../../actions/subscriptions";
import { invoke } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { ChangeSummary } from "../../types/change";
import type { WorkRoundListSummary } from "../../types/projection";
import type { AgentSession } from "../../types/session";
import { isChangeCursorExpired } from "./useChangeQueryPage";

export type RailChangeIdentity = Pick<
  ChangeSummary, "id" | "title" | "stage" | "revision" | "createdAtMs" | "stageEnteredAtMs"
>;
export type RailChangePage = {
  items: { change: RailChangeIdentity; workRound: WorkRoundListSummary | null }[];
  nextCursor: string | null;
  sessions: { session: AgentSession; activeTurn: boolean; evidenceReview: boolean }[];
};

function applyRoundActivity(summary: WorkRoundListSummary | null, update: Extract<WorkRoundSummaryUpdate, { status: unknown }>) {
  if (!summary?.round || summary.round.role === "closed" || summary.round.roundId !== update.scope.roundId
    || summary.latestSessionId !== update.scope.sessionId) return summary;
  // The activity payload is a complete card status. Core omits a cleared executor wait.
  return { ...summary, ...update.status, executorWait: update.status.executorWait ?? null,
    ...(update.status.working ? { lastActiveSessionId: update.scope.sessionId } : {}) };
}

function applyRoundSummaries(page: RailChangePage, summaries: ReadonlyMap<string, WorkRoundSummaryUpdate[]>): RailChangePage {
  if (!page.items.some(item => summaries.has(item.change.id))) return page;
  return { ...page, items: page.items.map(item => {
    const updates = summaries.get(item.change.id);
    if (!updates) return item;
    let workRound = item.workRound;
    for (const update of updates) {
      workRound = "summary" in update ? update.summary : applyRoundActivity(workRound, update);
    }
    return workRound === item.workRound ? item : { ...item, workRound };
  }) };
}

function applyChangeIdentities(page: RailChangePage, identities: ReadonlyMap<string, RailChangeIdentity>): RailChangePage {
  if (!identities.size || !page.items.some(item => identities.has(item.change.id))) return page;
  let changed = false;
  const items = page.items.map(item => {
    const identity = identities.get(item.change.id);
    if (!identity) return item;
    const current = item.change;
    if (identity.revision < current.revision) return item;
    if (identity.title === current.title && identity.revision === current.revision
      && identity.stage === current.stage && identity.createdAtMs === current.createdAtMs
      && identity.stageEnteredAtMs === current.stageEnteredAtMs) return item;
    changed = true;
    return { ...item, change: { ...current, title: identity.title, revision: identity.revision,
      stage: identity.stage, createdAtMs: identity.createdAtMs, stageEnteredAtMs: identity.stageEnteredAtMs } };
  });
  return changed ? { ...page, items } : page;
}

function railIdentity(signal: BoardSummarySignal): RailChangeIdentity | null {
  const change = signal.summary?.change;
  return change ? { id: change.id, title: change.title, stage: change.stage, revision: change.revision,
    createdAtMs: change.createdAtMs, stageEnteredAtMs: change.stageEnteredAtMs } : null;
}

function sameMembership(current: RailChangeIdentity, next: RailChangeIdentity): boolean {
  return current.stage === next.stage && current.createdAtMs === next.createdAtMs
    && current.stageEnteredAtMs === next.stageEnteredAtMs;
}

function railOrderKey(item: RailChangeIdentity): number {
  return item.stageEnteredAtMs === null ? 1 : -item.stageEnteredAtMs;
}

function sortsBefore(item: RailChangeIdentity, other: RailChangeIdentity): boolean {
  const key = railOrderKey(item), otherKey = railOrderKey(other);
  return key < otherKey || key === otherKey && item.id < other.id;
}

function canEnterRailWindow(page: RailChangePage, identity: RailChangeIdentity): boolean {
  if (identity.stage === "Done" || identity.stage === "Cancelled") return false;
  if (page.nextCursor === null) return true;
  const last = page.items.at(-1)?.change;
  return !last || sortsBefore(identity, last);
}

const positionId = "session-rail-changes";

export function useRailChangePage(projectId: string, enabled: boolean) {
  const workspace = useWorkspaceOwner();
  const cursor = useWorkspaceValue(projectId, state => state.queryPositions[positionId]?.cursor ?? null);
  const move = (next: string | null) => workspace.moveQueryPage(projectId, positionId, {
    key: positionId, scopeKey: projectId, cursor: next, range: {},
  });
  const [sequence, reload] = useState(0);
  const retry = useCallback(() => reload(value => value + 1), []);
  const [result, setResult] = useState<{
    projectId: string; cursor: string | null; sequence: number; page: RailChangePage | null; error: unknown;
  } | null>(null);
  const current = result?.projectId === projectId && result.cursor === cursor ? result : null;
  const page = current?.page ?? null;
  const loading = enabled && current?.sequence !== sequence;
  const visibleSessions = useRef(new Set<string>());
  const pendingSummaries = useRef<Map<string, WorkRoundSummaryUpdate[]> | null>(null);
  const pendingIdentities = useRef<Map<string, RailChangeIdentity> | null>(null);
  const appliedSummaryRevision = useRef<number | null>(null);
  const summaryReady = useRef<Promise<void>>(Promise.resolve());
  const pageRef = useRef<RailChangePage | null>(null);
  const bound = new Set(page?.items.flatMap(item => item.workRound?.boundSessionIds ?? []));
  visibleSessions.current = new Set(page?.sessions.filter(({ session, evidenceReview }) =>
    !evidenceReview && !bound.has(session.parentSessionId ?? session.id)).map(row => row.session.id));
  pageRef.current = page;
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    const project = projectId;
    const stop = subscribeProjectionSignals(signal => {
      if (!active || signal.projectId && signal.projectId !== project) return;
      if (signal.reason === "initial") return;
      if (signal.workRoundSummary && signal.resourceId) {
        const id = signal.resourceId;
        const update = signal.workRoundSummary;
        if ("summary" in update) {
          for (const session of update.summary?.boundSessionIds ?? []) visibleSessions.current.delete(session);
        }
        const pending = pendingSummaries.current?.get(id);
        if (pending && "status" in update) pending.push(update);
        else pendingSummaries.current?.set(id, [update]);
        setResult(previous => {
          if (previous?.projectId !== project || !previous.page) return previous;
          const page = applyRoundSummaries(previous.page, new Map([[id, [update]]]));
          return page === previous.page ? previous : { ...previous, page };
        });
        return;
      }
      if (signal.reason === "visibility") {
        void readBoardSummaryRevisions([project]).then(observed => {
          if (!active) return;
          const revision = observed.find(row => row.projectId === project)?.revision;
          if (revision === undefined) return;
          const next = observeSummaryRevision(appliedSummaryRevision.current, revision);
          if (!next) return;
          appliedSummaryRevision.current = next.revision;
          reload(value => value + 1);
        }).catch(() => undefined);
        return;
      }
      if (signal.domain === "session" && signal.resourceId && visibleSessions.current.has(signal.resourceId)) {
        reload(value => value + 1);
      }
    });
    return () => {
      active = false;
      stop();
    };
  }, [enabled, projectId]);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let stop: (() => void) | undefined;
    const project = projectId;
    appliedSummaryRevision.current = null;
    const apply = (signal: BoardSummarySignal) => {
      if (!active || signal.projectId !== project) return;
      const observed = observeSummaryRevision(appliedSummaryRevision.current, signal.revision);
      if (!observed) return;
      appliedSummaryRevision.current = observed.revision;
      const identity = railIdentity(signal);
      if (observed.gap || signal.unresolved || !signal.changeId || signal.removed) {
        reload(value => value + 1);
        return;
      }
      if (signal.membership) {
        const currentPage = pageRef.current;
        const item = currentPage?.items.find(candidate => candidate.change.id === identity?.id);
        if (!identity || !currentPage) {
          reload(value => value + 1);
          return;
        }
        if (!item) {
          if (canEnterRailWindow(currentPage, identity)) reload(value => value + 1);
          return;
        }
        if (!sameMembership(item.change, identity)) {
          reload(value => value + 1);
          return;
        }
      }
      if (!identity) {
        if (signal.metadata) reload(value => value + 1);
        return;
      }
      pendingIdentities.current?.set(identity.id, identity);
      setResult(previous => {
        if (previous?.projectId !== project || !previous.page) return previous;
        const page = applyChangeIdentities(previous.page, new Map([[identity.id, identity]]));
        return page === previous.page ? previous : { ...previous, page };
      });
    };
    summaryReady.current = subscribeBoardSummaries(apply).then(dispose => {
      if (!active) { dispose(); return; }
      stop = dispose;
    }).then(() => active ? readBoardSummaryRevisions([project]) : undefined).then(observed => {
      if (!active || !observed) return;
      const revision = observed.find(row => row.projectId === project)?.revision;
      appliedSummaryRevision.current = primeSummaryRevision(appliedSummaryRevision.current, revision);
    }).catch(() => undefined);
    return () => {
      active = false;
      stop?.();
    };
  }, [enabled, projectId]);
  useEffect(() => {
    if (!enabled) return;
    let active = true, started = false;
    const summaries = new Map<string, WorkRoundSummaryUpdate[]>();
    const identities = new Map<string, RailChangeIdentity>();
    const read = () => {
      if (started || ordinaryProjectionReadsPaused()) return;
      started = true;
      pendingSummaries.current = summaries;
      pendingIdentities.current = identities;
      const clear = () => {
        if (pendingSummaries.current === summaries) pendingSummaries.current = null;
        if (pendingIdentities.current === identities) pendingIdentities.current = null;
      };
      void summaryReady.current.then(() => {
        if (!active) { clear(); return; }
        return invoke<RailChangePage>("get_session_rail_changes", { projectId, cursor }).then(page => {
          if (active) setResult({ projectId, cursor, sequence, error: null,
            page: applyChangeIdentities(applyRoundSummaries(page, summaries), identities) });
        }).catch((error: unknown) => {
          if (!active) return;
          if (cursor && isChangeCursorExpired(error)) { move(null); return; }
          setResult(previous => ({ projectId, cursor, sequence, error,
            page: previous?.projectId === projectId && previous.cursor === cursor ? previous.page : null }));
        }).finally(clear);
      });
    };
    read();
    const stop = subscribeReadAdmission(read);
    return () => {
      active = false;
      if (pendingSummaries.current === summaries) pendingSummaries.current = null;
      if (pendingIdentities.current === identities) pendingIdentities.current = null;
      stop();
    };
  }, [enabled, projectId, cursor, sequence]);

  const error = current?.error ? toAppResponseError(current.error, "Session Rail read failed") : null;
  const canPaginate = !loading && !error;
  return {
    page, loading, error, canPaginate, updated: !!page && loading, hasPrevious: cursor !== null,
    next: () => { if (canPaginate && page?.nextCursor) move(page.nextCursor); },
    first: () => move(null),
    retry,
  };
}
