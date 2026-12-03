import { listen } from "../../lib/events";
import { isDesktopShellAvailable, readSessionRealtimeSnapshot } from "../../lib/desktop";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { applicationStore } from "../application/applicationStore";
import { applyPermissionAttention } from "../../features/chat/permissionAttention";
import type { ProjectStore } from "./projectStore";
import type { AgentInteractionRequest, PermissionAttention } from "../../types/agentInteraction";
import type { AgentConnectionState } from "../../types/session";
import type { SessionMessageQueue } from "../../lib/desktop";
import type {
  DefinitionMaterialPublication,
  SessionActivityRow,
  SessionRealtimeEvent,
  SessionRealtimeSnapshot,
  SteeringAvailability,
} from "../../types/sessionRealtime";

export type SessionRealtimeScope = { sessionId?: string | undefined; changeId?: string | undefined };

export type SessionRealtimeHandlers = {
  snapshot: (snapshot: SessionRealtimeSnapshot) => void;
  queue?: (queue: SessionMessageQueue) => void;
  steering?: (steering: SteeringAvailability) => void;
  interaction?: (request: AgentInteractionRequest) => void;
  definition?: (publication: DefinitionMaterialPublication) => void;
  committedDefinition?: (publication: DefinitionMaterialPublication, epoch: string) => void;
  resume?: () => void;
  activity?: (rows: SessionActivityRow[], complete: boolean) => void;
  error?: (error: unknown) => void;
};

type Consumer = { users: number; value: SessionRealtimeHandlers };

type Scope = {
  key: string;
  sessionId: string | null;
  changeId: string | null;
  projectActivity: boolean;
  activitySessionIds: string[];
  activitySequence: number;
  handlers: Map<string, Consumer>;
  reading: Promise<void> | null;
  snapshotSequence: number;
  failed: boolean;
  dirty: boolean;
  stopped: boolean;
};

type Connection = {
  scopes: Map<string, Scope>;
  unlisten: (() => void) | null;
  installing: Promise<boolean> | null;
  installFailed: boolean;
  epoch: string | null;
  retiredEpochs: Set<string>;
  lastDispatched: number;
  permissionSequence: number;
  connectionSequence: number;
  initialized: boolean;
  pendingSnapshots: number;
  buffered: SessionRealtimeEvent[];
  releaseProject: () => void;
  visibility: (() => void) | null;
  admission: (() => void) | null;
  active: boolean;
};

const connections = new WeakMap<ProjectStore, Connection>();

const scopeKey = (sessionId?: string, changeId?: string) =>
  JSON.stringify([sessionId ?? null, changeId ?? null]);

function createConnection(project: ProjectStore): Connection {
  const connection: Connection = {
    scopes: new Map(),
    unlisten: null,
    installing: null,
    installFailed: false,
    epoch: null,
    retiredEpochs: new Set(),
    lastDispatched: 0,
    permissionSequence: 0,
    connectionSequence: 0,
    initialized: false,
    pendingSnapshots: 0,
    buffered: [],
    releaseProject: project.retain(),
    visibility: null,
    admission: null,
    active: true,
  };
  connection.visibility = () => {
    if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
    void (async () => {
      if (connection.installing) await connection.installing.catch(() => false);
      if (!connection.active) return;
      connection.installFailed = false;
      const installed = connection.unlisten || await install(project, connection);
      if (installed) {
        for (const scope of connection.scopes.values()) {
          for (const consumer of scope.handlers.values()) consumer.value.resume?.();
        }
        resyncAll(project, connection);
      }
    })();
  };
  if (typeof document !== "undefined" && typeof document.addEventListener === "function") document.addEventListener("visibilitychange", connection.visibility);
  if (typeof window !== "undefined" && typeof window.addEventListener === "function") window.addEventListener("focus", connection.visibility);
  connection.admission = subscribeReadAdmission(() => {
    if (!ordinaryProjectionReadsPaused()) resyncAll(project, connection);
  });
  void install(project, connection);
  return connection;
}

function disposeConnection(project: ProjectStore, connection: Connection) {
  connection.active = false;
  connection.unlisten?.();
  connection.unlisten = null;
  if (connection.visibility) {
    if (typeof document !== "undefined" && typeof document.removeEventListener === "function") document.removeEventListener("visibilitychange", connection.visibility);
    if (typeof window !== "undefined" && typeof window.removeEventListener === "function") window.removeEventListener("focus", connection.visibility);
  }
  connection.admission?.();
  connection.admission = null;
  connection.buffered.length = 0;
  connection.releaseProject();
  connections.delete(project);
}

async function install(project: ProjectStore, connection: Connection) {
  if (!connection.active) return false;
  if (connection.unlisten) return true;
  if (connection.installing) return connection.installing;
  if (!isDesktopShellAvailable()) { connection.installFailed = true; return false; }
  connection.installing = listen<SessionRealtimeEvent>("sdable-session-realtime", ({ payload }) =>
    observe(project, connection, payload))
    .then((unlisten) => {
      if (!connection.active) { unlisten(); return false; }
      connection.unlisten = unlisten;
      connection.installFailed = false;
      return true;
    })
    .catch((error) => {
      connection.installFailed = true;
      reportInstallError(connection, error);
      return false;
    })
    .finally(() => { connection.installing = null; });
  return connection.installing;
}

function reportInstallError(connection: Connection, error: unknown) {
  for (const scope of connection.scopes.values()) {
    for (const consumer of scope.handlers.values()) consumer.value.error?.(error);
  }
}

function setEpoch(connection: Connection, epoch: string) {
  const previous = connection.epoch;
  const reset = previous !== null && previous !== epoch;
  if (reset) {
    connection.retiredEpochs.add(previous);
    connection.lastDispatched = 0;
    connection.permissionSequence = 0;
    connection.connectionSequence = 0;
    connection.initialized = false;
    connection.buffered.length = 0;
    for (const scope of connection.scopes.values()) scope.activitySequence = 0;
  }
  connection.epoch = epoch;
  return reset;
}

function carriesDefinition(event: SessionRealtimeEvent): event is SessionRealtimeEvent & { payload: DefinitionMaterialPublication } {
  const publication = event.payload;
  return event.kind === "definition" && publication !== null && typeof publication === "object" &&
    "sessionRevision" in publication && typeof publication.sessionRevision === "number" &&
    "changeRevision" in publication && typeof publication.changeRevision === "number";
}

function observe(project: ProjectStore, connection: Connection, event: SessionRealtimeEvent) {
  if (!connection.active || event.projectId !== project.projectId || connection.retiredEpochs.has(event.epoch)) return;
  const reset = setEpoch(connection, event.epoch);
  if (event.sequence <= connection.lastDispatched) return;
  if (carriesDefinition(event) && event.sessionId) {
    const scope = connection.scopes.get(scopeKey(event.sessionId));
    for (const consumer of scope?.handlers.values() ?? []) {
      consumer.value.committedDefinition?.(event.payload, event.epoch);
    }
  }
  if (reset) {
    resyncAll(project, connection);
    return;
  }
  if (connection.pendingSnapshots > 0 || !connection.initialized) {
    connection.buffered.push(event);
    return;
  }
  if (event.sequence !== connection.lastDispatched + 1) {
    connection.buffered.length = 0;
    resyncAll(project, connection);
    return;
  }
  connection.lastDispatched = event.sequence;
  dispatch(project, connection, event);
}

function flush(project: ProjectStore, connection: Connection) {
  if (connection.pendingSnapshots > 0 || !connection.active) return;
  const buffered = connection.buffered.sort((left, right) => left.sequence - right.sequence);
  connection.buffered = [];
  for (const event of buffered) {
    if (!connection.active) return;
    if (event.sequence <= connection.lastDispatched) continue;
    if (event.sequence !== connection.lastDispatched + 1) {
      connection.buffered.length = 0;
      resyncAll(project, connection);
      return;
    }
    connection.lastDispatched = event.sequence;
    dispatch(project, connection, event);
  }
  for (const scope of connection.scopes.values()) {
    if (!scope.stopped && !scope.failed && !scope.reading && scope.snapshotSequence < connection.lastDispatched) {
      scope.dirty = false;
      void readScope(project, connection, scope);
    }
  }
}

function dispatch(project: ProjectStore, connection: Connection, event: SessionRealtimeEvent) {
  switch (event.kind) {
    case "permission": {
      const items = Array.isArray(event.payload) ? event.payload as PermissionAttention[] : [];
      applyPermissionAttention(items.filter(item => item.projectId === project.projectId), project.projectId);
      connection.permissionSequence = Math.max(connection.permissionSequence, event.sequence);
      return;
    }
    case "connection": {
      const payload = event.payload as { adapter?: unknown; state?: unknown } | null;
      if (typeof payload?.adapter === "string" && typeof payload.state === "string") {
        applyConnectionState(payload.adapter, payload.state as AgentConnectionState);
      }
      connection.connectionSequence = Math.max(connection.connectionSequence, event.sequence);
      return;
    }
    case "queue": {
      const queue = event.payload as SessionMessageQueue;
      for (const scope of connection.scopes.values()) {
        if (scope.sessionId && scope.sessionId === event.sessionId) {
          for (const consumer of scope.handlers.values()) consumer.value.queue?.(queue);
        }
      }
      return;
    }
    case "steering": {
      const steering = event.payload as SteeringAvailability;
      for (const scope of connection.scopes.values()) {
        if (scope.sessionId && scope.sessionId === event.sessionId) {
          for (const consumer of scope.handlers.values()) consumer.value.steering?.(steering);
        }
      }
      return;
    }
    case "interaction": {
      const request = event.payload as AgentInteractionRequest | null;
      if (!request || typeof request.requestId !== "string") return;
      const target = sessionScopeMatches(connection, event, request);
      for (const scope of target) {
        for (const consumer of scope.handlers.values()) consumer.value.interaction?.(request);
      }
      return;
    }
    case "definition": {
      if (!carriesDefinition(event)) return;
      const publication = event.payload;
      for (const scope of connection.scopes.values()) {
        const matches = scope.sessionId
          ? scope.sessionId === event.sessionId
          : scope.changeId !== null && scope.changeId === event.changeId;
        if (!matches) continue;
        for (const consumer of scope.handlers.values()) consumer.value.definition?.(publication);
      }
      return;
    }
    case "activity": {
      const rows = sessionActivityRows(event.payload);
      if (!rows.length) return;
      for (const scope of connection.scopes.values()) {
        if (scope.projectActivity) scope.activitySequence = Math.max(scope.activitySequence, event.sequence);
        for (const consumer of scope.handlers.values()) consumer.value.activity?.(rows, false);
      }
    }
  }
}

function sessionActivityRows(payload: unknown): SessionActivityRow[] {
  if (!Array.isArray(payload)) return [];
  return payload.filter((row): row is SessionActivityRow =>
    typeof row === "object" && row !== null
    && typeof (row as { sessionId?: unknown }).sessionId === "string"
    && typeof (row as { active?: unknown }).active === "boolean");
}

function sessionScopeMatches(connection: Connection, event: SessionRealtimeEvent, request: AgentInteractionRequest): Scope[] {
  const matched: Scope[] = [];
  for (const scope of connection.scopes.values()) {
    if (scope.sessionId) {
      if (scope.sessionId === event.sessionId || scope.sessionId === request.sessionId || scope.sessionId === request.parentSessionId) {
        matched.push(scope);
        continue;
      }
    }
    if (scope.changeId && scope.changeId === event.changeId) matched.push(scope);
  }
  return matched;
}

function applyConnectionState(adapter: string, state: AgentConnectionState) {
  applicationStore.setState(current => ({
    agentCatalog: {
      ...current.agentCatalog,
      connectionStates: { ...current.agentCatalog.connectionStates, [adapter]: state },
    },
  }));
}

function applySnapshot(project: ProjectStore, connection: Connection, scope: Scope, snapshot: SessionRealtimeSnapshot) {
  const reset = setEpoch(connection, snapshot.epoch);
  connection.initialized = true;
  connection.lastDispatched = Math.max(connection.lastDispatched, snapshot.sequence);
  scope.snapshotSequence = Math.max(scope.snapshotSequence, snapshot.sequence);
  for (const consumer of scope.handlers.values()) consumer.value.snapshot(snapshot);
  if (scope.projectActivity && (reset || snapshot.sequence >= scope.activitySequence)) {
    const rows = snapshot.activity ?? [];
    scope.activitySequence = Math.max(scope.activitySequence, snapshot.sequence);
    for (const consumer of scope.handlers.values()) consumer.value.activity?.(rows, true);
  }
  const connections = snapshot.connectionStates;
  if (snapshot.sequence >= connection.connectionSequence) {
    connection.connectionSequence = Math.max(connection.connectionSequence, snapshot.sequence);
    if (Object.keys(connections).length) {
      applicationStore.setState(current => ({
        agentCatalog: {
          ...current.agentCatalog,
          connectionStates: { ...current.agentCatalog.connectionStates, ...connections },
        },
      }));
    }
  }
  if (snapshot.sequence >= connection.permissionSequence) {
    connection.permissionSequence = Math.max(connection.permissionSequence, snapshot.sequence);
    applyPermissionAttention(snapshot.permissionAttention.filter(item => item.projectId === project.projectId), project.projectId);
  }
  if (reset) resyncOthers(project, connection, scope);
}

function resyncOthers(project: ProjectStore, connection: Connection, current: Scope) {
  for (const scope of connection.scopes.values()) if (scope !== current) void readScope(project, connection, scope);
}

function readScope(project: ProjectStore, connection: Connection, scope: Scope): Promise<void> {
  if (!connection.active || scope.stopped) return Promise.resolve();
  if (ordinaryProjectionReadsPaused()) { scope.dirty = true; return Promise.resolve(); }
  if (scope.reading) { scope.dirty = true; return scope.reading; }
  const reading = (async () => {
    const installed = connection.unlisten
      ? true
      : connection.installing ?? (connection.installFailed ? Promise.resolve(false) : install(project, connection));
    const ok = await installed;
    if (!ok || !connection.active || scope.stopped) { scope.reading = null; return; }
    if (!installed || !connection.unlisten) return;
    connection.pendingSnapshots += 1;
    try {
      const startedEpoch = connection.epoch;
      const snapshot = scope.projectActivity
        ? await readSessionRealtimeSnapshot(project.projectId, undefined, undefined, scope.activitySessionIds)
        : await readSessionRealtimeSnapshot(project.projectId, scope.sessionId ?? undefined, scope.changeId ?? undefined);
      if (!connection.active || scope.stopped) return;
      if (connection.retiredEpochs.has(snapshot.epoch)) return;
      if (connection.epoch !== startedEpoch && snapshot.epoch !== connection.epoch) {
        scope.dirty = true;
        return;
      }
      scope.failed = false;
      applySnapshot(project, connection, scope, snapshot);
    } catch (error) {
      scope.failed = true;
      for (const consumer of scope.handlers.values()) consumer.value.error?.(error);
    } finally {
      scope.reading = null;
      connection.pendingSnapshots -= 1;
      if (!scope.failed && scope.dirty && !scope.stopped && connection.active) {
        scope.dirty = false;
        void readScope(project, connection, scope);
      } else if (connection.pendingSnapshots === 0) flush(project, connection);
    }
  })();
  scope.reading = reading;
  return reading;
}

function resyncAll(project: ProjectStore, connection: Connection) {
  for (const scope of connection.scopes.values()) void readScope(project, connection, scope);
}

const PROJECT_ACTIVITY_KEY = JSON.stringify(["project-activity"]);

export function retainProjectActivity(
  project: ProjectStore,
  consumer: string,
  handlers: SessionRealtimeHandlers,
) {
  let connection = connections.get(project);
  if (!connection) { connection = createConnection(project); connections.set(project, connection); }
  let scope = connection.scopes.get(PROJECT_ACTIVITY_KEY);
  if (!scope) {
    scope = {
      key: PROJECT_ACTIVITY_KEY,
      sessionId: null,
      changeId: null,
      projectActivity: true,
      activitySessionIds: [],
      activitySequence: 0,
      handlers: new Map(),
      reading: null,
      snapshotSequence: 0,
      failed: false,
      dirty: false,
      stopped: false,
    };
    connection.scopes.set(PROJECT_ACTIVITY_KEY, scope);
    void readScope(project, connection, scope);
  }
  const existing = scope.handlers.get(consumer);
  if (existing) existing.users += 1;
  else {
    scope.handlers.set(consumer, { users: 1, value: handlers });
    if (!scope.reading && !scope.failed && connection.unlisten) void readScope(project, connection, scope);
  }
  let released = false;
  return () => {
    if (released) return;
    released = true;
    if (!connection) return;
    const current = scope.handlers.get(consumer);
    if (!current) return;
    if (--current.users > 0) return;
    scope.handlers.delete(consumer);
    if (scope.handlers.size) return;
    scope.stopped = true;
    connection.scopes.delete(PROJECT_ACTIVITY_KEY);
    if (!connection.scopes.size) disposeConnection(project, connection);
  };
}

export function updateProjectActivitySessions(project: ProjectStore, sessionIds: readonly string[]) {
  const connection = connections.get(project);
  const scope = connection?.scopes.get(PROJECT_ACTIVITY_KEY);
  if (!connection || !scope) return;
  const next = [...new Set(sessionIds)].sort();
  if (next.length === scope.activitySessionIds.length && next.every((id, index) => id === scope.activitySessionIds[index])) return;
  scope.activitySessionIds = next;
  scope.dirty = false;
  void readScope(project, connection, scope);
}

export function refreshProjectActivity(project: ProjectStore) {
  const connection = connections.get(project);
  const scope = connection?.scopes.get(PROJECT_ACTIVITY_KEY);
  if (!connection || !scope) return;
  scope.dirty = false;
  void readScope(project, connection, scope);
}

export function retainSessionRealtime(
  project: ProjectStore,
  scopeIdentity: SessionRealtimeScope,
  consumer: string,
  handlers: SessionRealtimeHandlers,
) {
  let connection = connections.get(project);
  if (!connection) { connection = createConnection(project); connections.set(project, connection); }
  const key = scopeKey(scopeIdentity.sessionId, scopeIdentity.changeId);
  let scope = connection.scopes.get(key);
  if (!scope) {
    scope = {
      key,
      sessionId: scopeIdentity.sessionId ?? null,
      changeId: scopeIdentity.changeId ?? null,
      projectActivity: false,
      activitySessionIds: [],
      activitySequence: 0,
      handlers: new Map(),
      reading: null,
      snapshotSequence: 0,
      failed: false,
      dirty: false,
      stopped: false,
    };
    connection.scopes.set(key, scope);
    void readScope(project, connection, scope);
  }
  const existing = scope.handlers.get(consumer);
  if (existing) existing.users += 1;
  else {
    scope.handlers.set(consumer, { users: 1, value: handlers });
    if (!scope.reading && !scope.failed && connection.unlisten) void readScope(project, connection, scope);
  }
  let released = false;
  return () => {
    if (released) return;
    released = true;
    if (!connection) return;
    const current = scope.handlers.get(consumer);
    if (!current) return;
    if (--current.users > 0) return;
    scope.handlers.delete(consumer);
    if (scope.handlers.size) return;
    scope.stopped = true;
    connection.scopes.delete(key);
    if (!connection.scopes.size) disposeConnection(project, connection);
  };
}

export function sessionRealtimeScopeIsRetained(project: ProjectStore, identity: SessionRealtimeScope) {
  return connections.get(project)?.scopes.has(scopeKey(identity.sessionId, identity.changeId)) ?? false;
}

export function refreshSessionRealtime(
  project: ProjectStore,
  identity: SessionRealtimeScope,
): Promise<void> {
  const connection = connections.get(project);
  const scope = connection?.scopes.get(scopeKey(identity.sessionId, identity.changeId));
  if (!connection || !scope) return Promise.resolve();
  scope.dirty = false;
  return readScope(project, connection, scope);
}

export function retainSessionDefinition(
  project: ProjectStore,
  sessionId: string,
  consumer: string,
  changed: (epoch: string, revision: number, missed: boolean, publication?: DefinitionMaterialPublication) => void,
  error: (reason: unknown) => void,
  resume?: () => void,
) {
  let epoch: string | undefined;
  let revision = -1;
  function observe(nextEpoch: string, nextRevision: number, publication?: DefinitionMaterialPublication) {
    if (nextEpoch === epoch && nextRevision <= revision) return;
    const missed = epoch !== undefined && epoch !== nextEpoch || nextRevision > Math.max(0, revision) + 1;
    epoch = nextEpoch;
    revision = nextRevision;
    changed(epoch, revision, missed, publication);
  }
  return retainSessionRealtime(project, { sessionId }, consumer, {
    snapshot: snapshot => {
      if (snapshot.definition) observe(snapshot.epoch, snapshot.definition.sessionRevision);
    },
    ...(resume && { resume }),
    committedDefinition: (publication, nextEpoch) => observe(nextEpoch, publication.sessionRevision, publication),
    error,
  });
}
