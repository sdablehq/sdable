import { toAppResponseError } from "../../lib/errors";
import { useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";
import { useShallow } from "zustand/react/shallow";
import { changeQueryKey, emptyChangeQuery } from "../../actions/changeQueryRequests";
import { changeQueries } from "../../state/project/changeQueries";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import type { ChangeListQuery } from "../../types/changeQuery";
import { boardTimeRange, isRelativeBoardTime, type BoardTimeSelection } from "./boardTimeRange";
import { isChangeCursorExpired } from "./useChangeQueryPage";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { QueryPosition } from "../../state/workspace/workspaceStore";

let streamEntrySequence = 0;

type LoadedWindow = { key: string; cursors: (string | null)[]; range: QueryPosition["range"] };

export function useChangeQueryStream(projectId: string, scope: Omit<ChangeListQuery, "cursor">, timeSelection?: BoardTimeSelection, refreshRevision = 0, enabled = true) {
  const scopeKey = JSON.stringify([projectId, scope, timeSelection ?? null]);
  const relative = Boolean(timeSelection && (isRelativeBoardTime(timeSelection.start) || isRelativeBoardTime(timeSelection.end)));
  const [observation, setObservation] = useState(0);
  const [entry] = useState(() => ++streamEntrySequence);
  const [retry, setRetry] = useState(0);
  const [loadMoreRetry, setLoadMoreRetry] = useState(0);
  const loadMoreRetryIntent = useRef(false);
  const retryIntent = useMemo(() => ({ pending: retry > 0 }), [retry]);
  const windowKey = JSON.stringify([scopeKey, relative ? refreshRevision : null, relative ? observation : null, relative ? retry : null, relative ? entry : null]);
  const resolvePosition = (): QueryPosition => ({
    key: windowKey, scopeKey, cursor: null, cursors: [null],
    range: timeSelection ? boardTimeRange(timeSelection) : {},
  });
  const workspace = useWorkspaceOwner();
  const positionId = JSON.stringify(scope);
  const storedPosition = useWorkspaceValue(projectId, state => state.queryPositions[positionId]);
  const initialPosition = useMemo(resolvePosition, [windowKey]);
  const position = storedPosition?.key === windowKey ? storedPosition : initialPosition;
  const cursors = position.cursors?.length ? position.cursors : position.cursor ? [null, position.cursor] : [null];
  const cursorsKey = JSON.stringify(cursors);
  const rangeKey = JSON.stringify(position.range);
  const setPosition = (value: QueryPosition) => workspace.moveQueryPage(projectId, positionId, value);
  const project = useProjectScope(projectId);
  const [updated, setUpdated] = useState(false);
  const retainedRef = useRef<LoadedWindow | null>(null);
  if (!storedPosition || storedPosition.scopeKey !== scopeKey) retainedRef.current = null;
  else if (storedPosition.key !== windowKey) {
    retainedRef.current = {
      key: storedPosition.key,
      cursors: storedPosition.cursors?.length ? storedPosition.cursors : storedPosition.cursor ? [null, storedPosition.cursor] : [null],
      range: storedPosition.range,
    };
  }
  const retained = retainedRef.current;
  const queryAt = (range: QueryPosition["range"], cursor: string | null): ChangeListQuery => ({ ...scope, ...range, cursor });
  const currentKeys = cursors.map(cursor => changeQueryKey(queryAt(position.range, cursor)));
  const retainedKeys = retained ? retained.cursors.map(cursor => changeQueryKey(queryAt(retained.range, cursor))) : [];
  const states = useStore(project.store, useShallow(data => currentKeys.map(key => data.queryPages[key] ?? emptyChangeQuery)));
  const retainedStates = useStore(project.store, useShallow(data => retainedKeys.map(key => data.queryPages[key] ?? emptyChangeQuery)));
  const firstKey = currentKeys[0] ?? changeQueryKey(queryAt(position.range, null));
  const resourceError = useStore(project.store, () => timeSelection ? changeQueries.resourceError(project, firstKey) : null);
  const stale = useStore(project.store, () => changeQueries.isStale(project, firstKey));
  const showRetained = retained != null && !states[0]?.page;
  const displayStates = showRetained ? retainedStates : states;
  const page = useMemo(() => {
    const first = displayStates[0]?.page ?? null;
    if (!first) return null;
    const last = [...displayStates].reverse().find(state => state.page)?.page ?? null;
    return { ...first, items: displayStates.flatMap(state => state.page?.items ?? []), nextCursor: last?.nextCursor ?? null };
  }, [displayStates]);
  const interiorError = (states.length > 1 ? states.slice(0, -1) : states).find(state => state.error)?.error ?? null;
  const reason = states[0]?.error ?? interiorError ?? resourceError ?? null;
  const error = useMemo(() => reason ? toAppResponseError(reason, "Change query failed") : null, [reason]);
  const loading = states.some(state => state.loading) || (!states[0]?.page && !states[0]?.error);
  const settledPage = [...states].reverse().find(state => state.page)?.page ?? null;
  const hasMore = !showRetained && Boolean(settledPage?.nextCursor);
  const loadingMore = states.some((state, index) => index > 0 && state.loading);
  const loadMoreError = !showRetained && !reason && states.length > 1 ? states[states.length - 1]?.error ?? null : null;
  const canLoadMore = hasMore && !loading && !error && !stale;
  const resetExpiredCursor = (reason: unknown) => {
    if (!isChangeCursorExpired(reason)) return;
    setPosition({ key: windowKey, scopeKey, cursor: null, cursors: [null], range: position.range });
    setRetry(n => n + 1);
    setUpdated(true);
  };

  useEffect(() => {
    if (!enabled || storedPosition?.key === windowKey) return;
    setPosition(initialPosition);
    if (storedPosition?.scopeKey !== scopeKey) setUpdated(false);
    else if ((storedPosition?.cursors?.length ?? 0) > 1 || storedPosition?.cursor) setUpdated(true);
  }, [workspace, projectId, positionId, windowKey, initialPosition, enabled]);

  useEffect(() => {
    if (!enabled || !retained || !showRetained) return;
    const stops = retained.cursors.map(cursor => {
      const query = queryAt(retained.range, cursor);
      return changeQueries.retain(project, changeQueryKey(query), { identity: scopeKey, query, stream: true, ...(timeSelection ? { timeSelection } : {}) });
    });
    return () => stops.forEach(stop => stop());
  }, [project, scopeKey, showRetained, retained?.key, timeSelection, enabled]);

  useEffect(() => {
    if (!enabled) return;
    const stops = cursors.map(cursor => {
      const query = queryAt(position.range, cursor);
      return changeQueries.retain(project, changeQueryKey(query), { identity: scopeKey, query, stream: true, ...(timeSelection ? { timeSelection } : {}) }, sequence => {
        setObservation(sequence);
        if (!relative) setPosition({ key: windowKey, scopeKey, cursor: null, cursors: [null], range: position.range });
        setUpdated(true);
      });
    });
    return () => stops.forEach(stop => stop());
  }, [project, scopeKey, cursorsKey, windowKey, rangeKey, relative, enabled]);

  const requested = useRef<{ key: string; keys: Set<string> }>({ key: "", keys: new Set() });
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    const tracker = requested.current;
    const trackerKey = JSON.stringify([windowKey, refreshRevision, retry, observation]);
    if (tracker.key !== trackerKey) { tracker.key = trackerKey; tracker.keys.clear(); }
    const handleFailure = (reason: unknown) => {
      if (!active) return;
      resetExpiredCursor(reason);
    };
    const readPendingPages = async () => {
      if (ordinaryProjectionReadsPaused()) return;
      const retryPending = retryIntent.pending;
      retryIntent.pending = false;
      for (const [index, cursor] of cursors.entries()) {
        if (!active || ordinaryProjectionReadsPaused()) return;
        const query = queryAt(position.range, cursor);
        const key = changeQueryKey(query);
        if (tracker.keys.has(key)) continue;
        tracker.keys.add(key);
        try {
          if (index === 0) {
            await changeQueries.reconcileResources(projectId, key, retryPending);
            if (!active || ordinaryProjectionReadsPaused()) { tracker.keys.delete(key); return; }
            if (changeQueries.isStale(project, key) && changeQueries.observed(project, key) > observation) return;
          }
          const result = await changeQueries.read(projectId, query, observation);
          if (active && index === 0) {
            setUpdated(false);
            if (result.countsDeferred || scope.stage === "Running") changeQueries.requestCounts(projectId, key);
          }
        } catch (reason) {
          handleFailure(reason);
          return;
        }
      }
    };
    const run = () => { void readPendingPages(); };
    run();
    const stop = subscribeReadAdmission(run);
    return () => { active = false; stop(); };
  }, [cursorsKey, observation, retry, refreshRevision, windowKey, rangeKey, enabled]);

  useEffect(() => {
    if (!loadMoreRetryIntent.current) return;
    loadMoreRetryIntent.current = false;
    const cursor = cursors[cursors.length - 1] ?? null;
    if (cursor === null) return;
    let active = true;
    void changeQueries.read(projectId, queryAt(position.range, cursor), observation)
      .then(() => { if (active) setUpdated(false); })
      .catch((reason: unknown) => { if (active) resetExpiredCursor(reason); });
    return () => { active = false; };
  }, [loadMoreRetry]);

  const loadMore = () => {
    const next = settledPage?.nextCursor;
    if (!next || !canLoadMore || cursors.includes(next)) return;
    setUpdated(false);
    setPosition({ ...position, cursors: [...cursors, next] });
  };
  const retryLoadMore = () => { loadMoreRetryIntent.current = true; setLoadMoreRetry(n => n + 1); };
  return {
    page, itemPages: displayStates.flatMap(state => state.page ? [state.page.items] : []), loading, loadingMore, error, updated: updated || stale || showRetained || !!page && (loading || !!error || !states[0]?.page),
    hasMore, canLoadMore, loadMoreError, loadMore, retryLoadMore, retry: () => setRetry(n => n + 1),
  };
}
