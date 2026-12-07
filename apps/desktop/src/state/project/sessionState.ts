import { chatUserBodies } from "../../features/projects/history/projectionIndex";
import { observeSessionQueueBodies, observeSessionQueueTurns } from "./sessionQueueFeedback";
import type { AgentContextPreparation, AgentHistoryState, AgentInternalRetry, AgentSession, AgentTurn, AgentTurnStarted, DefinitionPlanRecord, DefinitionSaveCommand, DefinitionSaveResult, ProjectPlanEntryFact, SessionEvent } from "../../types/session";
import type { ApplicationCommandError } from "../../lib/errors";
import type { AgentModelSelectionValue } from "../../components/agent/AgentModelSelection";
import type { ChatDraft } from "../../features/projects/useAgentSessionRuntime";
import type { AgentSubmissionResult } from "../../features/chat/composerSubmission";
import type { DefinitionSaveRequest } from "../../features/projects/definitionSaveSubmission";
import type { ProjectStore } from "./projectStore";
import type { SessionProjection } from "../../types/projection";

export type HistorySnapshot = {
  presentationScope: object;
  loadedPages: number;
  snapshotGeneration: number | null;
  events: SessionEvent[];
  governanceEvents: SessionEvent[];
  contextPreparation: AgentContextPreparation | null;
  internalRetry: AgentInternalRetry | null;
  history: AgentHistoryState | null;
  readError: ApplicationCommandError | null;
  beforeCursor: string | null;
  hasMore: boolean;
  loadingEarlier: boolean;
  earlierError: string | null;
  definitionPlans: DefinitionPlanRecord[];
  definitionSaveCommands: DefinitionSaveCommand[];
  definitionSaveResults: DefinitionSaveResult[];
  initiativeMaterials: import("../../types/session").InitiativePlanSessionMaterials;
  materialRead: { loaded: boolean; loading: boolean; error: ApplicationCommandError | null };
};
export type SessionTurnRead = { turns: AgentTurn[]; latest: AgentTurn | null; error: unknown; loading?: boolean };
export type PendingAdjustment = { turnId: string; content: string; selection: AgentModelSelectionValue;
  permissionMode: import("../../types/session").AgentPermissionMode; outputLocale: import("../../i18n/locales").Locale;
  definitionTarget: { planId: string; proposalEventId: string; fingerprint: string } };
export type DraftSubmission = {
  draft: ChatDraft; turnId: string; content: string; images: string[]; imageOffsets?: number[];
  selection: AgentModelSelectionValue; permissionMode: import("../../types/session").AgentPermissionMode;
  adapter: string; explicitSelection: boolean;
  locale: import("../../i18n/locales").Locale; messageSource: import("../../types/session").SessionMessageSource; messageTitle: string | undefined; humanInput?: import("../../lib/predefinedMessage").PredefinedHumanInput | undefined;
  phase: "submitting" | "unknown" | "settled";
  result: AgentSubmissionResult | null; error: unknown;
  session: AgentSession | null;
};
export type SessionData = {
  planEntries: Record<string, ProjectPlanEntryFact>;
  navigationPage: import("../../features/projects/sessionNavigationPage").SessionPageRead;
  activity: Record<string, boolean>;
  activityError: unknown;
  navigation: Record<string, { value: SessionProjection | null; loading: boolean; error: unknown }>;
  activeTurns: Record<string, AgentTurnStarted & { requestedTurnId?: string }>;
  turns: Record<string, SessionTurnRead>;
  histories: Record<string, HistorySnapshot>;
  retainedHistories: string[];
  draftSubmissions: Record<string, DraftSubmission>;
  refineDrafts: Record<string, string>;
  queueFeedback: Record<string, import("./sessionQueue").QueueFeedback>;
  steering: Record<string, import("../../types/sessionRealtime").SteeringAvailability>;
  adjustments: Record<string, PendingAdjustment>;
  definitionSaves: Record<string, DefinitionSaveRequest>;
  definitionOperations: Record<string, { busy: boolean; error: unknown }>;
  definitionRevisions: Record<string, { payload: string; id: string; busy: boolean; error: unknown }>;
  recoveries: Record<string, { sessionId: string; commandId: string; busy: boolean; error: ApplicationCommandError | null }>;
  feedback: Record<string, { preparing: boolean; preparationTurnId?: string | null; error: string | ApplicationCommandError | null }>;
  queues: Record<string, { value: import("../../lib/desktop").SessionMessageQueue; loading: boolean; error: unknown; busy: boolean }>;
  interactions: Record<string, import("../../types/agentInteraction").AgentInteractionRequest>;
  interactionQueries: Record<string, { ids: string[]; error: unknown }>;
  interactionResponses: Record<string, import("../../types/agentInteraction").AgentInteractionResponse>;
  interactionOperations: Record<string, { busy: boolean; error: unknown }>;
  reviewDrafts: Record<string, { value: import("../../lib/desktop").ReviewDraft | null; loading: boolean; error: unknown }>;
  reviewSaves: Record<string, { payload: string; id: string; busy: boolean; error: unknown }>;
  sessionOperations: Record<string, { archiving: boolean; deleting: boolean; error: unknown }>;
};

export function createSessionData(): SessionData {
  return {
    navigationPage: { value: null, pageCount: 0, requestedPages: 1, requestedCursor: null, loading: false, error: null },
    planEntries: {}, navigation: {},
    activity: {}, activityError: null,
    activeTurns: {}, turns: {}, histories: {}, retainedHistories: [], draftSubmissions: {}, refineDrafts: {},
    queueFeedback: {}, steering: {}, adjustments: {}, definitionSaves: {}, definitionOperations: {},
    definitionRevisions: {}, recoveries: {}, feedback: {}, queues: {}, interactions: {},
    interactionQueries: {}, interactionResponses: {}, interactionOperations: {},
    reviewDrafts: {}, reviewSaves: {}, sessionOperations: {},
  };
}

export function createHistorySnapshot(): HistorySnapshot {
  return { presentationScope: {}, loadedPages: 0, snapshotGeneration: null, events: [], governanceEvents: [], contextPreparation: null, internalRetry: null, history: null, readError: null,
    beforeCursor: null, hasMore: false, loadingEarlier: false, earlierError: null,
    definitionPlans: [], definitionSaveCommands: [], definitionSaveResults: [],
    initiativeMaterials: { proposals: [], initiatives: [] },
    materialRead: { loaded: false, loading: false, error: null } };
}

export function updateSessionData(scope: ProjectStore, update: (current: SessionData) => SessionData) {
  scope.store.setState(current => ({ sessions: update(current.sessions) }));
}

export function reconcileSessionActivity(state: SessionData, projection: readonly SessionProjection[]): SessionData {
  const stopped = new Set(projection.filter(row => row.activeTurn === false).map(row => row.session.id));
  const active = Object.entries(state.activeTurns).filter(([, turn]) =>
    turn.requestedTurnId !== undefined || !stopped.has(turn.sessionId));
  return active.length === Object.keys(state.activeTurns).length ? state : { ...state, activeTurns: Object.fromEntries(active) };
}

export function historyIdentity(session: Pick<AgentSession, "id">): string {
  return JSON.stringify([session.id]);
}

export function publishHistory(scope: ProjectStore, identity: string, update: (current: HistorySnapshot) => HistorySnapshot, initial?: HistorySnapshot) {
  const previous = scope.store.getState().sessions.histories[identity];
  updateSessionData(scope, current => ({ ...current, histories: { ...current.histories, [identity]: update(current.histories[identity] ?? initial ?? createHistorySnapshot()) } }));
  const events = scope.store.getState().sessions.histories[identity]!.events;
  if (identity.startsWith("draft:") || previous?.events === events) return;
  const bodies = chatUserBodies(events);
  if (!previous || bodies !== chatUserBodies(previous.events)) {
    observeSessionQueueBodies(scope, JSON.parse(identity)[0], events, bodies);
  }
}

const pendingRequests = new WeakMap<ProjectStore, Map<string, { release: () => void; promise?: Promise<unknown> }>>();

export function holdSessionRequest(scope: ProjectStore, identity: string) {
  let requests = pendingRequests.get(scope);
  if (!requests) { requests = new Map(); pendingRequests.set(scope, requests); }
  if (!requests.has(identity)) requests.set(identity, { release: scope.holdRequest() });
}

export function settleSessionRequest(scope: ProjectStore, identity: string) {
  const requests = pendingRequests.get(scope);
  requests?.get(identity)?.release();
  requests?.delete(identity);
}

export function runSessionRequest<T>(scope: ProjectStore, identity: string, run: () => Promise<T>): Promise<T> {
  holdSessionRequest(scope, identity);
  const request = pendingRequests.get(scope)!.get(identity)!;
  if (request.promise) return request.promise as Promise<T>;
  const promise = Promise.resolve().then(run);
  request.promise = promise;
  void promise.finally(() => { if (request.promise === promise) delete request.promise; }).catch(() => {});
  return promise;
}

export function publishDraftSubmission(scope: ProjectStore, submission: DraftSubmission) {
  updateSessionData(scope, state => ({ ...state, draftSubmissions: { ...state.draftSubmissions, [submission.draft.instanceId]: submission } }));
  if (submission.phase === "settled") settleSessionRequest(scope, submission.turnId);
}

type TurnRequest = { promise: Promise<AgentTurn[]>; dirty: boolean };
type TurnReadOwner = { consumers: number; pending: number; request: TurnRequest | null };
const turnReads = new WeakMap<ProjectStore, Map<string, TurnReadOwner>>();

function turnReadFor(scope: ProjectStore, sessionId: string) {
  let reads = turnReads.get(scope);
  if (!reads) { reads = new Map(); turnReads.set(scope, reads); }
  let owner = reads.get(sessionId);
  if (!owner) {
    owner = { consumers: 0, pending: 0, request: null };
    reads.set(sessionId, owner);
  }
  return owner;
}

function releaseUnusedTurnRead(scope: ProjectStore, sessionId: string, owner: TurnReadOwner) {
  if (owner.consumers || owner.pending) return;
  turnReads.get(scope)?.delete(sessionId);
  updateSessionData(scope, state => {
    if (!state.turns[sessionId]) return state;
    const turns = { ...state.turns }; delete turns[sessionId]; return { ...state, turns };
  });
}

export function retainSessionTurnRead(scope: ProjectStore, sessionId: string) {
  const owner = turnReadFor(scope, sessionId);
  owner.consumers += 1;
  const releaseScope = scope.retain();
  return () => {
    owner.consumers -= 1;
    releaseUnusedTurnRead(scope, sessionId, owner);
    releaseScope();
  };
}

export function setSessionPreparation(scope: ProjectStore, sessionId: string, preparing: boolean) {
  updateSessionData(scope, current => {
    const active = Object.values(current.activeTurns).find(turn => turn.sessionId === sessionId);
    const durable = current.turns[sessionId]?.latest;
    const preparationTurnId = !preparing ? null : active ? active.requestedTurnId ?? null
      : durable && durable.phase !== "terminal" && durable.outcome === null ? durable.id : null;
    return { ...current, feedback: { ...current.feedback, [sessionId]: {
      error: current.feedback[sessionId]?.error ?? null, preparing, preparationTurnId,
    } } };
  });
}

export function setSessionFeedbackError(scope: ProjectStore, sessionId: string, error: string | ApplicationCommandError | null) {
  updateSessionData(scope, current => ({ ...current, feedback: { ...current.feedback,
    [sessionId]: { ...current.feedback[sessionId], preparing: current.feedback[sessionId]?.preparing ?? false, error },
  } }));
}

export function publishSessionTurn(scope: ProjectStore, candidate: AgentTurn) {
  updateSessionData(scope, state => {
    const current = state.turns[candidate.sessionId] ?? { turns: [], latest: null, error: null };
    const old = current.turns.find(turn => turn.id === candidate.id);
    if (old && old.revision >= candidate.revision) candidate = old;
    const turns = old === candidate ? current.turns : old
      ? current.turns.map(turn => turn.id === candidate.id ? candidate : turn) : [...current.turns, candidate];
    const submitted = Object.values(state.activeTurns).find(turn => turn.sessionId === candidate.sessionId)?.requestedTurnId;
    const latest = submitted && candidate.id !== submitted ? current.latest
      : current.latest && current.latest.id !== candidate.id && candidate.startedAtMs <= current.latest.startedAtMs ? current.latest : candidate;
    const activeTurns = candidate.phase === "terminal" ? Object.fromEntries(Object.entries(state.activeTurns).filter(([, turn]) =>
      turn.sessionId !== candidate.sessionId || turn.requestedTurnId && turn.requestedTurnId !== candidate.id)) : state.activeTurns;
    if (turns === current.turns && latest === current.latest && Object.keys(activeTurns).length === Object.keys(state.activeTurns).length) return state;
    return { ...state, activeTurns, turns: { ...state.turns, [candidate.sessionId]: { ...current, turns, latest } } };
  });
  observeSessionQueueTurns(scope, candidate.sessionId, [candidate]);
}

export function readSessionTurns(scope: ProjectStore, sessionId: string, read: () => Promise<AgentTurn[]>): Promise<AgentTurn[]> {
  const owner = turnReadFor(scope, sessionId);
  const previous = owner.request;
  if (previous) { previous.dirty = true; return previous.promise; }
  const release = scope.holdRequest();
  owner.pending += 1;
  const entry: TurnRequest = { promise: Promise.resolve([]), dirty: false };
  owner.request = entry;
  const promise = (async () => {
    try {
      while (true) {
        entry.dirty = false;
        let turns: AgentTurn[];
        try { turns = await read(); }
        catch (error) {
          if (entry.dirty) continue;
          throw error;
        }
        if (!entry.dirty) return turns;
      }
    } finally {
      owner.pending -= 1;
      if (owner.request === entry) owner.request = null;
      releaseUnusedTurnRead(scope, sessionId, owner);
      release();
    }
  })();
  entry.promise = promise;
  return promise;
}

export function observedSessionTurnActive(
  latest: AgentTurn | null | undefined, localActive: boolean, navigationActive?: boolean,
): boolean | undefined {
  return latest ? latest.phase !== "terminal" : localActive ? true : navigationActive;
}
