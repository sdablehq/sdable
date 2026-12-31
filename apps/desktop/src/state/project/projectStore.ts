import { createStore } from "zustand/vanilla";
import type { ProjectProjection, ChangeProjection, ChangeSummaryProjection } from "../../types/projection";
import type { BoardChange, ChangeSummary } from "../../types/change";
import type { AgentSession } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import type { CandidateGate } from "../../types/candidate";
import type { AttemptServiceBinding, RegisteredPreviewCapture, ProjectExecutionReadinessMap } from "../../types/runtime";
import type { OpenSpecSpecDirectory, PrincipleRecord } from "../../types/semantics";
import type { ChangeQueryPage } from "../../types/changeQuery";
import type { EvidenceReviewBySessionId } from "../../features/projects/evidenceReviewPresentation";
import { mergeExecutionEventList, mergeExecutionSnapshot } from "../../features/actions/executionReadMerge";
import { createSessionData, reconcileSessionActivity, type SessionData } from "./sessionState";
import { createServiceConfigurationData, type ServiceConfigurationData } from "./serviceConfigurationData";
import { createProjectContent, type ProjectContent } from "./contentData";
import { createProjectOperations, type ProjectOperations } from "./operationData";
import type { HistoryReadingData } from "./historyData";
import type { AcceptObservation } from "../../types/acceptObservation";
import { mergeAcceptObservation } from "../../features/projects/acceptObservation";
import { createProjectRuntimeData, type ProjectRuntimeData } from "./runtimeData";
import { projectServiceSnapshot } from "./serviceProjection";

export type ProjectFacts = {
  projection: ProjectProjection | null;
  changes: (BoardChange & Partial<Pick<ChangeSummary, "attemptId">>)[];
  runtimeById: Record<string, Omit<ChangeSummaryProjection, "change">>;
  sessions: AgentSession[];
  evidenceReviews: EvidenceReviewBySessionId;
  eventCounts: Record<string, number>;
  unreadCounts: Record<string, number>;
  activeSessionIds: string[];
  executions: ActionExecution[];
  attemptServices: AttemptServiceBinding[];
  captures: RegisteredPreviewCapture[];
  candidateGate: CandidateGate | null;
};

export type ChangeDetailRead = {
  value: ChangeProjection | null;
  loading: boolean;
  error: unknown;
  unsupportedContentFormat: boolean;
  invalidated: boolean;
  requiredRevision: number | null;
  observation: number;
};

export type ProjectData = {
  projectionRead: { loading: boolean; error: unknown };
  facts: ProjectFacts;
  details: Record<string, ChangeDetailRead>;
  openSpec: OpenSpecSpecDirectory | null;
  principles: PrincipleRecord[] | null;
  readiness: ProjectExecutionReadinessMap;
  queryPages: Record<string, { page: ChangeQueryPage | null; loading: boolean; error: unknown }>;
  git: { value: string[] | null; loading: boolean; error: unknown };
  sessions: SessionData;
  configuration: ServiceConfigurationData;
  content: ProjectContent;
  operations: ProjectOperations;
  history: Record<string, HistoryReadingData>;
  acceptObservations: Record<string, AcceptObservation>;
  runtime: ProjectRuntimeData;
};

export function createProjectStore(projectId: string) {
  const store = createStore<ProjectData>(() => ({
    projectionRead: { loading: false, error: null },
    facts: {
      projection: null, changes: [], runtimeById: {}, sessions: [],
      evidenceReviews: {}, eventCounts: {}, unreadCounts: {}, activeSessionIds: [],
      executions: [], attemptServices: [], captures: [], candidateGate: null,
    },
    details: {},
    openSpec: null,
    principles: null,
    readiness: {},
    queryPages: {},
    git: { value: null, loading: false, error: null },
    sessions: createSessionData(),
    configuration: createServiceConfigurationData(),
    content: createProjectContent(),
    operations: createProjectOperations(),
    history: {},
    acceptObservations: {},
    runtime: createProjectRuntimeData(),
  }));
  let consumers = 0;
  let requests = 0;
  const executionConsumers = new Map<string, number>();
  const sessionExecutionConsumers = new Map<string, number>();
  const commandExecutionConsumers = new Map<string, number>();
  const isCommandExecutionObserved = (execution: ActionExecution) => !!execution.sourceCommandId && commandExecutionConsumers.has(execution.sourceCommandId);
  const changeDemands = new Map<string, number>();
  const prune = (state: ProjectData, executions: ActionExecution[]) => ({
    facts: { ...state.facts, executions },
    acceptObservations: Object.fromEntries(Object.entries(state.acceptObservations).filter(([, view]) =>
      !!state.details[view.progress.changeId] || changeDemands.has(view.progress.changeId) || !!view.actionExecution && (executionConsumers.has(view.actionExecution.id) || !!view.actionExecution.sessionId && sessionExecutionConsumers.has(view.actionExecution.sessionId)) || executions.some(execution =>
        (executionConsumers.has(execution.id) || !!execution.sessionId && sessionExecutionConsumers.has(execution.sessionId)) &&
        (execution.id === view.actionExecution?.id || execution.sourceCommandId === view.requestCommandId)))),
  });
  return {
    projectId,
    store,
    retain() { consumers += 1; return () => { consumers -= 1; }; },
    holdRequest() { requests += 1; return () => { requests -= 1; }; },
    hasChangeDemand(changeId: string) { return changeDemands.has(changeId); },
    retainChangeDemand(changeId: string) {
      changeDemands.set(changeId, (changeDemands.get(changeId) ?? 0) + 1);
      return () => {
        const remaining = (changeDemands.get(changeId) ?? 1) - 1;
        if (remaining) changeDemands.set(changeId, remaining);
        else changeDemands.delete(changeId);
      };
    },
    isExecutionRetained(executionId: string) { return executionConsumers.has(executionId); },
    isExecutionObserved(execution: ActionExecution) { return executionConsumers.has(execution.id) || !!execution.sessionId && sessionExecutionConsumers.has(execution.sessionId) || isCommandExecutionObserved(execution); },
    isCommandExecutionObserved: isCommandExecutionObserved,
    retainCommandExecutions(commandId: string) {
      commandExecutionConsumers.set(commandId, (commandExecutionConsumers.get(commandId) ?? 0) + 1);
      consumers += 1;
      return () => {
        const remaining = (commandExecutionConsumers.get(commandId) ?? 1) - 1;
        if (remaining) commandExecutionConsumers.set(commandId, remaining);
        else {
          commandExecutionConsumers.delete(commandId);
          store.setState(state => prune(state, state.facts.executions.filter(execution =>
            execution.sourceCommandId !== commandId || executionConsumers.has(execution.id) || !!execution.sessionId && sessionExecutionConsumers.has(execution.sessionId) || !!execution.changeId && !!state.details[execution.changeId])));
        }
        consumers -= 1;
      };
    },
    hasSessionExecutionDemand(sessionId: string) { return sessionExecutionConsumers.has(sessionId); },
    retainSessionExecutions(sessionId: string) {
      sessionExecutionConsumers.set(sessionId, (sessionExecutionConsumers.get(sessionId) ?? 0) + 1);
      consumers += 1;
      return () => {
        const remaining = (sessionExecutionConsumers.get(sessionId) ?? 1) - 1;
        if (remaining) sessionExecutionConsumers.set(sessionId, remaining);
        else {
          sessionExecutionConsumers.delete(sessionId);
          store.setState(state => prune(state, state.facts.executions.filter(execution =>
            execution.sessionId !== sessionId || executionConsumers.has(execution.id) || !!execution.changeId && !!state.details[execution.changeId])));
        }
        consumers -= 1;
      };
    },
    retainExecution(executionId: string) {
      executionConsumers.set(executionId, (executionConsumers.get(executionId) ?? 0) + 1);
      consumers += 1;
      return () => {
        const remaining = (executionConsumers.get(executionId) ?? 1) - 1;
        if (remaining) executionConsumers.set(executionId, remaining);
        else {
          executionConsumers.delete(executionId);
          store.setState(state => prune(state, state.facts.executions.filter(execution =>
            execution.id !== executionId || !!execution.sessionId && sessionExecutionConsumers.has(execution.sessionId) || !!execution.changeId && !!state.details[execution.changeId])));
        }
        consumers -= 1;
      };
    },
    canRelease() { return consumers === 0 && requests === 0; },
  };
}

export type ProjectStore = ReturnType<typeof createProjectStore>;

export function publishChangeDetail(scope: ProjectStore, changeId: string, value: ChangeProjection, patch: Partial<ChangeDetailRead>) {
  scope.store.setState(current => {
    const incoming = new Set(value.actionExecutions.map(action => action.id));
    const retained = current.facts.executions.filter(action => action.changeId !== changeId ||
      !incoming.has(action.id) && scope.isExecutionObserved(action));
    return {
      details: { ...current.details, [changeId]: { ...current.details[changeId]!, ...patch, value } },
      facts: { ...current.facts, executions: [...retained, ...value.actionExecutions] },
      acceptObservations: value.acceptObservation
        ? mergeAcceptObservation(current.acceptObservations, value.acceptObservation)
        : current.acceptObservations,
    };
  });
}

function reuseRecord<T>(previous: Record<string, T>, incoming: Record<string, T>) {
  const keys = Object.keys(incoming);
  return keys.length === Object.keys(previous).length && keys.every(key => previous[key] === incoming[key]) ? previous : incoming;
}
function reuseEntities<T extends { id: string; revision: number }>(previous: T[], incoming: T[]) {
  const byId = new Map(previous.map(item => [item.id, item]));
  const next = incoming.map(item => {
    const known = byId.get(item.id);
    return known?.revision === item.revision ? known : item;
  });
  return next.length === previous.length && next.every((item, index) => item === previous[index]) ? previous : next;
}

export function publishProjectProjection(scope: ProjectStore, projection: ProjectProjection) {
  if (projection.projectId !== scope.projectId) throw new Error("Projection belongs to another Project");
  const allowedViews = new Set(["definition-plan", "subsessions", "ideas"]);
  for (const item of projection.sessions) {
    if (!Array.isArray(item.sessionViews) || item.sessionViews.some(view => !allowedViews.has(view)) || new Set(item.sessionViews).size !== item.sessionViews.length) {
      throw new Error(`Invalid session view projection for ${item.session.id}`);
    }
  }
  scope.store.setState(current => {
    if (projection === current.facts.projection) return current;
    if (projection.revision < (current.facts.projection?.revision ?? -1)) return current;
    const runtimeById = projection.changes === current.facts.projection?.changes ? current.facts.runtimeById : Object.fromEntries(projection.changes.flatMap(item => {
      if (!("state" in item)) return [];
      const { change, ...runtime } = item;
      return [[change.id, runtime]];
    }));
    return {
      sessions: reconcileSessionActivity(current.sessions, projection.sessions),
      readiness: Object.fromEntries(Object.entries(current.readiness).filter(([id]) => {
        const before = current.facts.changes.find(item => item.id === id);
        const after = projection.changes.find(item => item.change.id === id)?.change;
        return !before || !after || before.revision === after.revision;
      })),
      facts: {
        projection,
        changes: reuseEntities(current.facts.changes, projection.changes.map(item => item.change)),
        runtimeById,
        sessions: reuseEntities(current.facts.sessions, projection.sessions.map(item => item.session)),
        evidenceReviews: Object.fromEntries(projection.sessions.flatMap(item =>
          item.evidenceReview ? [[item.session.id, item.evidenceReview]] : [])),
        eventCounts: reuseRecord(current.facts.eventCounts, Object.fromEntries(projection.sessions.map(item => [item.session.id, item.eventCount]))),
        unreadCounts: reuseRecord(current.facts.unreadCounts, Object.fromEntries(projection.sessions.map(item => [item.session.id, item.unreadCount]))),
        activeSessionIds: projection.sessions.filter(item => item.activeTurn).map(item => item.session.id),
        executions: current.facts.executions,
        attemptServices: projectServiceSnapshot(scope, current.facts.attemptServices, projection.attemptServices),
        captures: projection.previewCaptures,
        candidateGate: projection.candidateGate,
      },
    };
  });
}

export function publishExecutionProgress(scope: ProjectStore, execution: ActionExecution): ActionExecution | undefined {
  if (execution.projectId !== scope.projectId) return undefined;
  const previous = scope.store.getState().facts.executions.find(item => item.id === execution.id);
  const provisionalReplaced = !!previous && !previous.changeId && !!execution.changeId && previous.id === execution.id;
  if (!previous && !scope.isCommandExecutionObserved(execution)) return previous;
  if (previous && previous.revision >= execution.revision && !provisionalReplaced) return previous;
  if (!scope.isExecutionObserved(execution) && (!execution.changeId || !scope.hasChangeDemand(execution.changeId))) return previous;
  scope.store.setState(current => ({
    facts: {
      ...current.facts,
      executions: mergeExecutionEventList(current.facts.executions, execution, { projectId: scope.projectId }),
    },
  }));
  return previous;
}

export function publishScopedExecutions(scope: ProjectStore, target: { kind: "session"; sessionId: string } | { kind: "action"; actionId: string }, executions: ActionExecution[]) {
  if (target.kind === "session" ? !scope.hasSessionExecutionDemand(target.sessionId) : !scope.isExecutionRetained(target.actionId)) return;
  const belongs = (execution: ActionExecution) => execution.projectId === scope.projectId &&
    (target.kind === "session" ? execution.sessionId === target.sessionId : execution.id === target.actionId);
  if (executions.some(execution => !belongs(execution))) throw new Error("Action observations belong to another resource");
  scope.store.setState(state => {
    const accepted = executions;
    const ids = new Set(accepted.map(execution => execution.id));
    const remaining = state.facts.executions.filter(execution => !belongs(execution) || ids.has(execution.id) ||
      target.kind === "session" && scope.isExecutionRetained(execution.id) || target.kind === "action" && !!execution.sessionId && scope.hasSessionExecutionDemand(execution.sessionId) ||
      !!execution.changeId && !!state.details[execution.changeId]);
    const merged = mergeExecutionSnapshot(remaining, [...remaining.filter(execution => !ids.has(execution.id)), ...accepted], { projectId: scope.projectId });
    return { facts: { ...state.facts, executions: merged } };
  });
}

export function publishEstablishedSession(scope: ProjectStore, session: AgentSession, eventCount: number) {
  if (session.projectId !== scope.projectId) return;
  scope.store.setState(current => {
    const previous = current.facts.sessions.find(item => item.id === session.id);
    if (previous && previous.revision > session.revision) return current;
    return {
      facts: {
        ...current.facts,
        sessions: previous
          ? current.facts.sessions.map(item => item.id === session.id ? session : item)
          : [...current.facts.sessions, session],
        eventCounts: { ...current.facts.eventCounts, [session.id]: eventCount },
      },
    };
  });
}

export function publishReadiness(scope: ProjectStore, readiness: ProjectExecutionReadinessMap) {
  scope.store.setState({ readiness });
}

export function publishAcceptObservation(scope: ProjectStore, view: AcceptObservation): boolean {
  if (view.progress.projectId !== scope.projectId) return false;
  if (!scope.hasChangeDemand(view.progress.changeId)) return false;
  const previous = scope.store.getState().acceptObservations;
  const acceptObservations = mergeAcceptObservation(previous, view);
  if (previous === acceptObservations) return false;
  scope.store.setState({ acceptObservations });
  return true;
}

export function updateRegisteredCaptures(scope: ProjectStore, update: RegisteredPreviewCapture[] | ((current: RegisteredPreviewCapture[]) => RegisteredPreviewCapture[])) {
  scope.store.setState(current => {
    const captures = typeof update === "function" ? update(current.facts.captures) : update;
    return { facts: { ...current.facts, captures } };
  });
}
