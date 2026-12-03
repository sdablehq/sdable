import type { ProjectStore } from "./projectStore";
import { updateSessionData } from "./sessionState";

export const RETAINED_HISTORY_LIMIT = 3;
export const RETAINED_HISTORY_PAGES = 4;
export const RETAINED_HISTORY_BYTES = 8 * 1024 * 1024;
type Identity = { key: string; token: object };
const identities = new WeakMap<ProjectStore, Map<string, Identity>>();
const presentationRetention = new WeakMap<object, () => number | null>();

export function registerHistoryPresentationRetention(scope: object, retainedBytes: () => number | null): void {
  presentationRetention.set(scope, retainedBytes);
}

export function currentHistoryIdentity(scope: ProjectStore, sessionId: string, token: object): boolean {
  return identities.get(scope)?.get(sessionId)?.token === token;
}

export function releaseHistoryIdentity(scope: ProjectStore, sessionId: string, token: object) {
  const entries = identities.get(scope);
  if (entries?.get(sessionId)?.token === token) entries.delete(sessionId);
  if (entries?.size === 0) identities.delete(scope);
}

export function bindHistoryIdentity(scope: ProjectStore, sessionId: string, key: string): object {
  let entries = identities.get(scope);
  if (!entries) { entries = new Map(); identities.set(scope, entries); }
  const previous = entries.get(sessionId);
  if (previous?.key === key) return previous.token;
  const token = {};
  entries.set(sessionId, { key, token });
  const state = scope.store.getState().sessions;
  const stale = (previous ? Object.keys(state.histories) : state.retainedHistories).filter(item => {
    try { return item !== key && JSON.parse(item)[0] === sessionId; } catch { return false; }
  });
  if (stale.length) updateSessionData(scope, current => {
    const histories = { ...current.histories };
    for (const item of stale) delete histories[item];
    return { ...current, histories, retainedHistories: current.retainedHistories.filter(item => !stale.includes(item)) };
  });
  return token;
}

export function retainHistoryWindow(scope: ProjectStore, key: string, token?: object) {
  const sessionId = (() => { try { return JSON.parse(key)[0] as string; } catch { return null; } })();
  if (token !== undefined && (!sessionId || !currentHistoryIdentity(scope, sessionId, token))) return;
  if (token !== undefined && sessionId) releaseHistoryIdentity(scope, sessionId, token);
  updateSessionData(scope, state => {
    const histories = { ...state.histories };
    const snapshot = histories[key];
    let retained = state.retainedHistories.filter(item => item !== key);
    const presentationBytes = snapshot ? presentationRetention.get(snapshot.presentationScope)?.() : undefined;
    const eligible = snapshot && snapshot.snapshotGeneration !== null && snapshot.loadedPages > 0
      && snapshot.loadedPages <= RETAINED_HISTORY_PAGES
      && presentationBytes !== null
      && new TextEncoder().encode(JSON.stringify(snapshot)).byteLength + (presentationBytes ?? 0) <= RETAINED_HISTORY_BYTES;
    if (eligible) {
      histories[key] = { ...snapshot, loadingEarlier: false, materialRead: { ...snapshot.materialRead, loading: false } };
      retained.push(key);
    } else delete histories[key];
    while (retained.length > RETAINED_HISTORY_LIMIT) delete histories[retained.shift()!];
    return { ...state, histories, retainedHistories: retained };
  });
}

export function claimRetainedHistory(scope: ProjectStore, key: string) {
  const state = scope.store.getState().sessions;
  if (!state.retainedHistories.includes(key)) return false;
  updateSessionData(scope, current => ({ ...current, retainedHistories: current.retainedHistories.filter(item => item !== key) }));
  return true;
}

export function clearRetainedHistories(scope: ProjectStore) {
  identities.delete(scope);
  updateSessionData(scope, state => {
    return { ...state, histories: {}, retainedHistories: [] };
  });
}

export function clearSessionHistories(scope: ProjectStore, sessionId: string) {
  identities.get(scope)?.delete(sessionId);
  updateSessionData(scope, state => {
    const matches = (key: string) => {
      try { return JSON.parse(key)[0] === sessionId; } catch { return false; }
    };
    const histories = { ...state.histories };
    for (const key of Object.keys(histories)) if (matches(key)) delete histories[key];
    return { ...state, histories, retainedHistories: state.retainedHistories.filter(key => !matches(key)) };
  });
}
