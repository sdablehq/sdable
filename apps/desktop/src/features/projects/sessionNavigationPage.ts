import { invoke } from "../../lib/desktop";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { updateSessionData } from "../../state/project/sessionState";
import type { ProjectStore } from "../../state/project/projectStore";
import type { AgentSession } from "../../types/session";

export type SessionPageCursor = { startedAtMs: number; sessionId: string };
export type ProjectSessionListEntry = Pick<AgentSession, "id" | "projectId" | "title" | "sessionSpace"> & Partial<Pick<AgentSession, "lastError">> & { dispatchOrigin?: string };
export type SessionNavigationPage = {
  sessions: { session: ProjectSessionListEntry; children?: AgentSession[] }[];
  nextCursor: SessionPageCursor | null;
  activeSessionIds?: string[];
};
export type SessionPageRead = {
  value: SessionNavigationPage | null;
  pageCount: number;
  requestedCursor: SessionPageCursor | null;
  requestedPages: number;
  loading: boolean;
  error: unknown;
};
const requests = new WeakMap<ProjectStore, Promise<void>>();

export function readSessionPage(scope: ProjectStore, cursor: SessionPageCursor | null, pages = 1): Promise<void> {
  const pending = requests.get(scope);
  if (pending) return pending;
  const release = scope.holdRequest();
  updateSessionData(scope, state => ({ ...state, navigationPage: { ...state.navigationPage, requestedCursor: cursor, requestedPages: pages, loading: true } }));
  const request = Promise.resolve().then(async () => {
    try {
      const current = scope.store.getState().sessions.navigationPage;
      const previous = cursor ? current.value : null;
      const sessions = [...(previous?.sessions ?? [])];
      const sessionIds = new Set(sessions.map(row => row.session.id));
      const activeIds = new Set(previous?.activeSessionIds);
      let pageCount = cursor ? current.pageCount : 0;
      let nextCursor = cursor;
      for (let index = 0; index < pages; index++) {
        const page = await invoke<SessionNavigationPage>("get_project_session_page", { projectId: scope.projectId, cursor: nextCursor });
        if (page.sessions.some(row => row.session.projectId !== scope.projectId)) throw new Error("Session page belongs to another Project");
        for (const row of page.sessions) {
          if (row.children?.some(child => child.projectId !== scope.projectId || child.parentSessionId !== row.session.id)) {
            throw new Error("Session page contains a child outside its family");
          }
          if (!sessionIds.has(row.session.id)) sessions.push(row);
          sessionIds.add(row.session.id);
        }
        for (const id of page.activeSessionIds ?? []) activeIds.add(id);
        pageCount++;
        nextCursor = page.nextCursor;
        if (!nextCursor) break;
      }
      const value = { sessions, activeSessionIds: [...activeIds], nextCursor };
      updateSessionData(scope, state => ({
        ...state,
        navigationPage: { value, pageCount, requestedCursor: cursor, requestedPages: pages, loading: false, error: null },
      }));
    } catch (error) {
      updateSessionData(scope, state => ({
        ...state,
        navigationPage: {
          ...state.navigationPage,
          loading: false,
          error: isNotAdmitted(error) ? state.navigationPage.error : error,
        },
      }));
    } finally { requests.delete(scope); release(); }
  });
  requests.set(scope, request);
  return request;
}
