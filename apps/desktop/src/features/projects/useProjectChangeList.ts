import { useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";
import { toAppResponseError } from "../../lib/errors";
import { useProjectScope } from "../../state/project/useProjectStore";
import { changeQueries } from "../../state/project/changeQueries";
import { changeQueryKey, emptyChangeQuery } from "../../actions/changeQueryRequests";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";

export const changeListPageSizes = [10, 20, 50, 100];
const preferenceKey = "sdable.change-list.page-size";
function initialPageSize() {
  try {
    const stored = Number(localStorage.getItem(preferenceKey));
    return changeListPageSizes.includes(stored) ? stored : 20;
  } catch { return 20; }
}

export function useProjectChangeList(projectId: string) {
  const workspace = useWorkspaceOwner();
  const selection = useWorkspaceValue(projectId, state => state.changeList);
  const [preferredPageSize] = useState(initialPageSize);
  const pageSize = selection.pageSize ?? preferredPageSize;
  const { search, stage } = selection;
  const requestedPage = selection.page;
  const setPageSize = (value: number) => workspace.filterChangeList(projectId, { pageSize: value });
  const setSearch = (value: string) => workspace.filterChangeList(projectId, { search: value });
  const setRequestedPage = (value: number) => workspace.filterChangeList(projectId, { page: value });
  const [refresh, setRefresh] = useState(0);
  const scope = useProjectScope(projectId);
  const query = useMemo(() => ({
    page: requestedPage, limit: pageSize, ...(stage ? { stage } : {}), ...(search.trim() ? { search: search.trim() } : {}),
  }), [requestedPage, pageSize, search, stage]);
  const key = changeQueryKey(query);
  const state = useStore(scope.store, data => data.queryPages[key] ?? emptyChangeQuery);
  const requestedRefresh = useRef(refresh);
  useEffect(() => changeQueries.retain(scope, key, { identity: "project-change-list", query }), [scope, key, query]);
  useEffect(() => {
    const read = () => {
      if (ordinaryProjectionReadsPaused()) return;
      const cached = scope.store.getState().queryPages[key];
      const pageToRead = cached?.page?.page ?? requestedPage;
      if (cached?.page && pageToRead !== requestedPage) {
        const correctedKey = changeQueryKey({ ...query, page: pageToRead });
        scope.store.setState(current => ({ queryPages: { ...current.queryPages, [correctedKey]: cached } }));
        setRequestedPage(pageToRead);
        return;
      }
      const refreshing = requestedRefresh.current !== refresh;
      if (!refreshing && (cached?.page || cached?.error)) return;
      requestedRefresh.current = refresh;
      void changeQueries.read(projectId, query, refresh).catch(() => {  });
    };
    const timer = window.setTimeout(read, 180);
    const stop = subscribeReadAdmission(read);
    return () => { window.clearTimeout(timer); stop(); };
  }, [scope, key, query, refresh]);
  return {
    stage,
    setStage: (stage: typeof selection.stage) => workspace.filterChangeList(projectId, { stage, page: 1 }),
    key, search, pageSize, loading: state.loading || !state.page && !state.error,
    page: state.page,
    error: state.error ? toAppResponseError(state.error, "Change query failed") : null,
    setSearch: (value: string) => { setSearch(value); setRequestedPage(1); },
    paginate: (page: number, size: number) => {
      setRequestedPage(size === pageSize ? page : 1);
      if (size !== pageSize && changeListPageSizes.includes(size)) {
        setPageSize(size);
        try { localStorage.setItem(preferenceKey, String(size)); } catch {  }
      }
    },
    refresh: () => setRefresh(value => value + 1),
  };
}
