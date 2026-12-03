import { errorPresentation, toAppResponseError } from "../../lib/errors";
import { useEffect, useMemo, useState } from "react";
import { useStore } from "zustand";
import { changeQueryKey, emptyChangeQuery } from "../../actions/changeQueryRequests";
import { changeQueries } from "../../state/project/changeQueries";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import type { ChangeListQuery } from "../../types/changeQuery";
import { boardTimeRange, isRelativeBoardTime, type BoardTimeSelection } from "./boardTimeRange";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { QueryPosition } from "../../state/workspace/workspaceStore";

let entrySequence = 0;

export function isChangeCursorExpired(reason: unknown) {
  const presentation = errorPresentation(reason, "Change query failed");
  return [presentation.summary, presentation.technicalDetail, JSON.stringify(presentation.causes)].join("\n").includes("CHANGE_CURSOR_EXPIRED");
}

export function useChangeQueryPage(projectId: string, scope: Omit<ChangeListQuery, "cursor">, timeSelection?: BoardTimeSelection, refreshRevision = 0) {
  const scopeKey = JSON.stringify([projectId, scope, timeSelection ?? null]);
  const relative = timeSelection && (isRelativeBoardTime(timeSelection.start) || isRelativeBoardTime(timeSelection.end));
  const [observation, setObservation] = useState(0);
  const [entry] = useState(() => ++entrySequence);
  const [retry, setRetry] = useState(0);
  const retryIntent = useMemo(() => ({ pending: retry > 0 }), [retry]);
  const windowKey = JSON.stringify([scopeKey, refreshRevision, relative ? observation : null, relative ? retry : null, relative ? entry : null]);
  const resolvePosition = () => ({
    key: windowKey, scopeKey, cursor: null as string | null,
    range: timeSelection ? boardTimeRange(timeSelection) : {},
  });
  const workspace = useWorkspaceOwner();
  const positionId = JSON.stringify(scope);
  const storedPosition = useWorkspaceValue(projectId, state => state.queryPositions[positionId]);
  const initialPosition = useMemo(resolvePosition, [windowKey]);
  const position = storedPosition?.key === windowKey ? storedPosition : initialPosition;
  const setPosition = (value: QueryPosition) => workspace.moveQueryPage(projectId, positionId, value);
  const project = useProjectScope(projectId);
  const [lastRead, setLastRead] = useState<{ scopeKey: string; queryKey: string; requestKey: string; observation: number } | null>(() => {
    const retained = changeQueries.retained(project, scopeKey);
    return retained ? { scopeKey, queryKey: retained, requestKey: "", observation: -1 } : null;
  });
  const [updated, setUpdated] = useState(false);
  useEffect(() => {
    if (storedPosition?.key === windowKey) return;
    setPosition(initialPosition);
    if (storedPosition?.scopeKey !== scopeKey) setUpdated(false);
    else if (storedPosition?.cursor !== null) setUpdated(true);
  }, [workspace, projectId, positionId, windowKey, initialPosition]);
  const cursor = position.cursor;
  const resultKey = JSON.stringify([scopeKey, cursor]);
  const requestKey = JSON.stringify([resultKey, position.range]);
  const query = { ...scope, ...position.range, cursor };
  const queryKey = changeQueryKey(query);
  const state = useStore(project.store, data => data.queryPages[queryKey] ?? emptyChangeQuery);
  const previous = useStore(project.store, data => lastRead?.scopeKey === scopeKey
    ? data.queryPages[lastRead.queryKey] ?? emptyChangeQuery : emptyChangeQuery);
  const resourceError = useStore(project.store, () => timeSelection ? changeQueries.resourceError(project, queryKey) : null);
  const stale = useStore(project.store, () => changeQueries.isStale(project, queryKey));
  const retainedKey = lastRead?.scopeKey === scopeKey ? lastRead.queryKey : queryKey;
  const reason = state.error ?? resourceError ?? (retainedKey !== queryKey ? previous.error : null);
  const loading = state.loading || !state.page && !reason;
  useEffect(() => lastRead?.scopeKey === scopeKey ? changeQueries.retain(project, lastRead.queryKey) : undefined, [project, scopeKey, lastRead?.queryKey]);
  useEffect(() => changeQueries.retain(project, queryKey,
    timeSelection ? { identity: scopeKey, query, timeSelection } : undefined, sequence => {
      setObservation(sequence);
      if (!relative && cursor) setPosition({ ...position, cursor: null });
      setUpdated(true);
    }), [project, queryKey, scopeKey]);
  useEffect(() => {
    let active = true;
    const read = () => {
      if (ordinaryProjectionReadsPaused()) return;
      const retryPending = retryIntent.pending;
      retryIntent.pending = false;
      void changeQueries.reconcileResources(projectId, retainedKey, retryPending).then(() => {
        if (!active || ordinaryProjectionReadsPaused()) return;
        if (changeQueries.isStale(project, queryKey) && changeQueries.observed(project, queryKey) > observation) return;
        return changeQueries.read(projectId, query, observation).then(() => {
          if (active) { setLastRead({ scopeKey, queryKey, requestKey, observation }); setUpdated(false); }
        });
      }).catch((reason: unknown) => {
        if (!active) return;
        if (cursor && isChangeCursorExpired(reason)) {
          setPosition({ ...position, cursor: null });
          setRetry((n) => n + 1);
          setUpdated(true);
        }
      });
    };
    read();
    const stop = subscribeReadAdmission(read);
    return () => { active = false; stop(); };
  }, [requestKey, observation, retry, refreshRevision]);
  const retainedPage = cursor === null && lastRead?.scopeKey === scopeKey && lastRead.requestKey !== requestKey
    ? previous.page : null;
  const page = retainedPage ?? state.page ?? (cursor === null ? previous.page : null);
  const error = reason ? toAppResponseError(reason, "Change query failed") : null;
  const canPaginate = !stale && lastRead?.requestKey === requestKey && lastRead.observation === observation && !loading && !error;
  return {
    page, loading, error, updated: updated || stale || !!retainedPage || !!page && (loading || !!error || !state.page), canPaginate,
    hasPrevious: cursor !== null,
    next: () => { if (canPaginate && page?.nextCursor) { setUpdated(false); setPosition({ ...position, cursor: page.nextCursor }); } },
    first: () => { setUpdated(false); setPosition({ ...position, cursor: null }); setRetry((n) => n + 1); },
    retry: () => setRetry((n) => n + 1),
  };
}
