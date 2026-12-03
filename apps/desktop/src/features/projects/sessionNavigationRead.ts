import type { SessionProjection } from "../../types/projection";
import { getSessionNavigationProjection, invoke } from "../../lib/desktop";
import { updateSessionData } from "../../state/project/sessionState";
import { publishEstablishedSession, type ProjectStore } from "../../state/project/projectStore";

type Owner = { consumers: number; observation: number; request: Promise<unknown> | null };
const owners = new WeakMap<ProjectStore, Map<string, Owner>>();
function ownerFor(scope: ProjectStore, sessionId: string) {
  let entries = owners.get(scope);
  if (!entries) { entries = new Map(); owners.set(scope, entries); }
  let owner = entries.get(sessionId);
  if (!owner) { owner = { consumers: 0, observation: 0, request: null }; entries.set(sessionId, owner); }
  return owner;
}
function releaseUnused(scope: ProjectStore, sessionId: string, owner: Owner) {
  if (owner.consumers || owner.request) return;
  owners.get(scope)?.delete(sessionId);
  updateSessionData(scope, state => {
    const navigation = { ...state.navigation };
    delete navigation[sessionId];
    return { ...state, navigation };
  });
}
export function retainSessionNavigation(scope: ProjectStore, sessionId: string) {
  const owner = ownerFor(scope, sessionId);
  owner.consumers += 1;
  const release = scope.retain();
  return () => { owner.consumers -= 1; releaseUnused(scope, sessionId, owner); release(); };
}

export function readSessionNavigation(scope: ProjectStore, sessionId: string, invalidated = false): Promise<unknown> {
  const owner = ownerFor(scope, sessionId);
  if (invalidated) owner.observation += 1;
  if (owner.request) return owner.request;
  const release = scope.holdRequest();
  updateSessionData(scope, state => ({ ...state, navigation: { ...state.navigation,
    [sessionId]: { value: state.navigation[sessionId]?.value ?? null, loading: true, error: state.navigation[sessionId]?.error ?? null },
  } }));
  const request = Promise.resolve().then(async () => {
    try {
      for (;;) {
        const observed = owner.observation;
        try {
          const value = await getSessionNavigationProjection(scope.projectId, sessionId);
          if (value.session.id !== sessionId || value.session.projectId !== scope.projectId) throw new Error("Session navigation belongs to another identity");
          if (owner.consumers && observed !== owner.observation) continue;
          updateSessionData(scope, state => ({ ...state, navigation: { ...state.navigation, [sessionId]: { value, loading: false, error: null } } }));
          return null;
        } catch (error) {
          if (owner.consumers && observed !== owner.observation) continue;
          updateSessionData(scope, state => ({ ...state, navigation: { ...state.navigation,
            [sessionId]: { value: state.navigation[sessionId]?.value ?? null, loading: false, error },
          } }));
          return error;
        }
      }
    } finally {
      owner.request = null;
      releaseUnused(scope, sessionId, owner);
      release();
    }
  });
  owner.request = request;
  return request;
}


export async function refreshSessionFamily(scope: ProjectStore, parentSessionId: string) {
  const { sessions } = await invoke<{ sessions: SessionProjection[] }>("get_project_related_projection", {
    projectId: scope.projectId, domain: "session", sessionId: parentSessionId,
  });
  for (const row of sessions) publishEstablishedSession(scope, row.session, row.eventCount);
}
