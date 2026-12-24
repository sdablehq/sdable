import { enqueueSessionMessage, listAgentTurns, listSessionMessages, type MessageAdmissionResult, type QueuedSessionMessage, type SessionMessageInput, type SessionMessageQueue } from "../../lib/desktop";
import { commandOutcomeIsUnknown, formatActionError } from "../../lib/errors";
import { classifyLifecycleSubmission, type AgentSubmissionResult } from "../../features/chat/composerSubmission";
import type { AgentTurn, SessionEvent } from "../../types/session";
import type { SteeringAvailability } from "../../types/sessionRealtime";
import type { Locale } from "../../i18n/locales";
import type { ProjectStore } from "./projectStore";
import { observedSessionTurnActive, runSessionRequest, settleSessionRequest, updateSessionData } from "./sessionState";
import { refreshSessionRealtime, retainSessionRealtime, sessionRealtimeScopeIsRetained } from "./sessionRealtime";

export { completeQueueDraftRecovery, emptyQueueFeedback, observeReplayedInputPreviews, observeSessionQueueBodies, observeSessionQueueTurns, queueBodies, retainSubmissionFeedback } from "./sessionQueueFeedback";
export type { QueueSubmission, QueueFeedback } from "./sessionQueueFeedback";
import { observeSessionQueueBodies, queueBodies, retainSubmissionFeedback, feedbackFor, inputHandedOff, updateSubmission, accepted, acceptSubmission, releaseSubmission } from "./sessionQueueFeedback";
import type { QueueSubmission, QueueFeedback } from "./sessionQueueFeedback";
const emptyQueue: SessionMessageQueue = { paused: false, error: null, messages: [] };
export const emptyQueueRead = { value: emptyQueue, loading: true, error: null as unknown, busy: false };
export const isUnfinishedQueueMessage = (message: QueuedSessionMessage) => ["pending", "suspended", "dispatching", "steering", "uncertain"].includes(message.state);
const queueConsumers = new WeakMap<ProjectStore, Map<string, number>>();

function advancesSteering(current: SteeringAvailability | undefined, next: SteeringAvailability) {
  if (current?.observation != null && next.observation != null) return next.observation > current.observation;
  return current?.supported !== next.supported || current.available !== next.available;
}

export function publishSessionSteering(project: ProjectStore, sessionId: string, steering: SteeringAvailability | undefined) {
  if (!steering) return;
  updateSessionData(project, state => {
    const current = state.steering[sessionId];
    return advancesSteering(current, steering) ? { ...state, steering: { ...state.steering, [sessionId]: steering } } : state;
  });
}

export function publishSessionQueue(project: ProjectStore, sessionId: string, queue: SessionMessageQueue) {
  const previousQueue = project.store.getState().sessions.queues[sessionId]?.value;
  const previousMessages = new Map(previousQueue?.messages.map(message => [message.turnId, message]));
  if (queue.messages.some(message => {
    const previous = previousMessages.get(message.turnId)
      ?? feedbackFor(project, sessionId).submissions[message.turnId]?.message;
    return previous && previous.revision > message.revision;
  })) return;
  updateSessionData(project, state => {
    const previous = state.queues[sessionId] ?? emptyQueueRead;
    const { steering, ...value } = queue;
    const old = state.steering[sessionId];
    const availability = steering && advancesSteering(old, steering)
      ? { ...state.steering, [sessionId]: steering } : state.steering;
    return { ...state, steering: availability, queues: { ...state.queues, [sessionId]: { ...previous, value, loading: false, error: null } } };
  });
  for (const message of queue.messages) {
    const feedback = feedbackFor(project, sessionId), local = feedback.submissions[message.turnId];
    if (!local) {
      if (isUnfinishedQueueMessage(message)) {
        retainSubmissionFeedback(project, sessionId, { turnId: message.turnId, input: message.input, phase: "accepted", error: null, timeline: message.state === "steering", steering: message.state === "steering", message });
      }
      continue;
    }
    if (local.message && local.message.revision > message.revision) continue;
    if (message.state === "removed") releaseSubmission(project, sessionId, message.turnId, true);
    else updateSubmission(project, sessionId, message.turnId, current => ({ ...current,
      input: message.state === "dispatched" ? current.input : message.input,
      ...(message.state === "steering" ? { steering: true, timeline: true }
        : current.steering && (message.state === "pending" || message.state === "dispatching")
          ? { steering: false, timeline: false } : {}),
      phase: "accepted", error: null, message }));
  }
  const history = Object.entries(project.store.getState().sessions.histories).find(([identity]) => !identity.startsWith("draft:") && JSON.parse(identity)[0] === sessionId)?.[1];
  if (history) observeSessionQueueBodies(project, sessionId, history.events);
}

async function reconcileUnknownTurns(project: ProjectStore, sessionId: string) {
  const unknown = Object.values(feedbackFor(project, sessionId).submissions).filter(item => item.phase === "unknown");
  if (!unknown.length) return;
  const turns = await listAgentTurns(sessionId);
  for (const request of unknown) if (turns.some(turn => turn.id === request.turnId)) acceptSubmission(project, sessionId, request.turnId);
}

function publishQueueError(project: ProjectStore, sessionId: string, error: unknown) {
  updateSessionData(project, state => ({ ...state,
    queues: { ...state.queues, [sessionId]: { ...(state.queues[sessionId] ?? emptyQueueRead), loading: false, error } },
  }));
}

export function retainSessionQueue(project: ProjectStore, sessionId: string) {
  let consumers = queueConsumers.get(project);
  if (!consumers) { consumers = new Map(); queueConsumers.set(project, consumers); }
  consumers.set(sessionId, (consumers.get(sessionId) ?? 0) + 1);
  const releaseScope = retainSessionRealtime(project, { sessionId }, `queue:${sessionId}`, {
    snapshot: snapshot => {
      const item = snapshot.queues.find(entry => entry.sessionId === sessionId);
      if (item) publishSessionQueue(project, sessionId, { ...item.queue, steering: item.steering, retryTurnId: item.retryTurnId });
    },
    queue: queue => publishSessionQueue(project, sessionId, queue),
    steering: steering => publishSessionSteering(project, sessionId, steering),
    error: error => publishQueueError(project, sessionId, error),
  });
  return () => {
    releaseScope();
    const remaining = (consumers.get(sessionId) ?? 1) - 1;
    if (remaining > 0) { consumers.set(sessionId, remaining); return; }
    consumers.delete(sessionId);
    if (!consumers.size) queueConsumers.delete(project);
    updateSessionData(project, state => {
      if (state.queues[sessionId]?.busy) return state;
      const queues = { ...state.queues }; delete queues[sessionId]; return { ...state, queues };
    });
  };
}

export function refreshSessionQueue(project: ProjectStore, sessionId: string): Promise<void> {
  return refreshSessionRealtime(project, { sessionId });
}

export function sessionQueueIsObserved(project: ProjectStore, sessionId: string) {
  return sessionRealtimeScopeIsRetained(project, { sessionId });
}

async function reconcileAdmission(project: ProjectStore, sessionId: string, turnId: string) {
  const releaseRequest = project.holdRequest();
  try {
    publishSessionQueue(project, sessionId, await listSessionMessages(sessionId));
    await reconcileUnknownTurns(project, sessionId);
    if (accepted(project, sessionId, turnId)) return true;
    if (feedbackFor(project, sessionId).submissions[turnId]?.phase !== "unknown") {
      const turns = await listAgentTurns(sessionId);
      if (turns.some(turn => turn.id === turnId)) { acceptSubmission(project, sessionId, turnId); return true; }
    }
    return false;
  } finally { releaseRequest(); }
}

export function submitSessionQueue(project: ProjectStore, sessionId: string, input: SessionMessageInput, locale: Locale, admissionFailure: AgentSubmissionResult | null, observedEvents: readonly SessionEvent[] = [], origin: "composer" | "inline" = "composer"): Promise<AgentSubmissionResult> {
  if (!input.content.trim() && !input.images.length) return Promise.resolve({ kind: "admission-failed" });
  const submissions = Object.values(feedbackFor(project, sessionId).submissions);
  const unresolved = submissions.find(item => item.phase === "submitting" || item.phase === "unknown");
  if (unresolved && JSON.stringify(unresolved.input) !== JSON.stringify(input)) return Promise.resolve({ kind: "admission-failed", reason: locale === "zh-CN" ? "原提交结果尚未确认；当前编辑未发送，请先核对原请求。" : "The original submission is unresolved; reconcile it before sending this edit." });
  if (!unresolved && admissionFailure) return Promise.resolve(admissionFailure);
  const session = project.store.getState();
  const queue = session.sessions.queues[sessionId]?.value;
  const latestTurn = session.sessions.turns[sessionId]?.latest;
  const localActive = Object.values(session.sessions.activeTurns)
    .some(turn => turn.sessionId === sessionId || turn.streamSessionId === sessionId);
  const queueActive = Boolean(queue?.messages.some(message => message.state === "dispatching" || message.state === "steering"));
  const active = observedSessionTurnActive(latestTurn, localActive || queueActive,
    session.sessions.navigation[sessionId]?.value?.activeTurn)
    ?? session.facts.activeSessionIds.includes(sessionId);
  const steeringSend = active && Boolean(session.sessions.steering[sessionId]?.available);
  const requestId = unresolved?.turnId ?? `turn:${crypto.randomUUID()}`;
  const targetId = steeringSend && latestTurn?.phase !== "terminal" ? latestTurn?.eventId : undefined;
  const observed = targetId ? observedEvents.find(event => event.eventId === targetId) : undefined;
  const request: QueueSubmission = unresolved ?? { turnId: requestId, input, phase: "submitting", error: null,
    timeline: !active || steeringSend, steering: steeringSend,
    ...(targetId && (!observed?.content || observed.parts.length) ? {
      steeringPosition: { userEventId: `user:${requestId}`, assistantEventId: targetId,
        parts: observed?.parts.map(part => ({ partId: part.id, textOffsetUtf16: part.text?.length ?? 0 })) ?? [] },
    } : {}) };
  if (!unresolved) retainSubmissionFeedback(project, sessionId, request);
  const unknown = (error?: unknown): AgentSubmissionResult => {
    if (accepted(project, sessionId, request.turnId)) return { kind: "accepted" };
    updateSubmission(project, sessionId, request.turnId, current => ({ ...current, phase: "unknown", error }));
    return { kind: "execution-failed", sessionId, error };
  };
  const rejected = (result: AgentSubmissionResult): AgentSubmissionResult => {
    if (accepted(project, sessionId, request.turnId)) return { kind: "accepted" };
    updateSubmission(project, sessionId, request.turnId, current => ({ ...current, phase: "rejected", error: result.kind === "admission-failed" ? result.error ?? result.reason : null }));
    return { ...result, queueSubmission: { sessionId, turnId: request.turnId } };
  };
  return runSessionRequest<AgentSubmissionResult>(project, request.turnId, async () => {
    try {
      if (unresolved) {
        try { return await reconcileAdmission(project, sessionId, request.turnId) ? { kind: "accepted" } : unknown(); }
        catch (error) { return unknown(error); }
      }
      try {
        const admission = await enqueueSessionMessage(sessionId, request.turnId, request.input);
        acceptSubmission(project, sessionId, request.turnId);
        if (admission) applySteeringAdmission(project, sessionId, request.turnId, admission);
        return { kind: "accepted" };
      } catch (reason) {
        if (accepted(project, sessionId, request.turnId)) return { kind: "accepted" };
        const refused = classifyLifecycleSubmission(reason, locale);
        if (refused) return rejected(refused);
        try {
          if (await reconcileAdmission(project, sessionId, request.turnId)) return { kind: "accepted" };
          if (commandOutcomeIsUnknown(reason)) return unknown(reason);
          return rejected({ kind: "admission-failed", error: reason, reason: formatActionError(reason, locale === "zh-CN" ? "未知错误" : "Unknown error") });
        } catch { return unknown(reason); }
      }
    } finally {
      // Inline editors own their draft and may never mount the conversation.
      // Once admission is known, don't hold the project open for a chat render.
      if (origin === "inline") {
        const phase = feedbackFor(project, sessionId).submissions[request.turnId]?.phase;
        if (phase === "accepted" || phase === "rejected") releaseSubmission(project, sessionId, request.turnId, phase === "accepted");
      }
      settleSessionRequest(project, request.turnId);
    }
  }).then(result => origin === "inline" && result.kind === "accepted"
    ? { ...result, queueSubmission: { sessionId, turnId: request.turnId } }
    : result);
}

function applySteeringAdmission(project: ProjectStore, sessionId: string, turnId: string, admission: MessageAdmissionResult) {
  if (admission.outcome === "queued") {
    updateSubmission(project, sessionId, turnId, current => current.steering
      ? { ...current, timeline: false, steering: false } : current);
    return;
  }
  if (admission.outcome === "steered") {
    updateSubmission(project, sessionId, turnId, current => ({ ...current, timeline: true, steering: true }));
    return;
  }
  if (admission.outcome === "promptRequired" || admission.outcome === "uncertain") {
    updateSubmission(project, sessionId, turnId, current => ({ ...current, error: admission.diagnostic ?? current.error }));
  }
}

export type QueueDisplayState = QueueSubmission["phase"] | QueuedSessionMessage["state"] | "preparing" | "failed" | "running" | "completed" | "interrupted" | "executionUnknown";
export type QueueRow = { turnId: string; inTimeline: boolean; input: SessionMessageInput | null; state: QueueDisplayState; message: QueuedSessionMessage | undefined; error: unknown };

export function ordinaryInputPrecedence(queue: SessionMessageQueue, feedback: QueueFeedback) {
  const queued = new Map(queue.messages.map((message, index) => [message.turnId, { index, message }]));
  function position(turnId: string) {
    const entry = queued.get(turnId);
    if (entry) return entry.index;
    const local = feedback.positions.get(turnId);
    return local === undefined ? undefined : queue.messages.length + local;
  }
  const publication = (id: string) =>
    (queued.get(id)?.message ?? feedback.submissions[id]?.message)?.transcriptSequence;
  return (firstId: string, secondId: string) => {
    const firstSequence = publication(firstId), secondSequence = publication(secondId);
    if (firstSequence != null && secondSequence != null) return firstSequence < secondSequence;
    const first = position(firstId), second = position(secondId);
    return first !== undefined && second !== undefined && first < second;
  };
}

export function projectSessionQueue(queue: SessionMessageQueue, feedback: QueueFeedback, events: readonly SessionEvent[] = [], turns: readonly AgentTurn[] = [], bodies: ReadonlyMap<string, SessionEvent> = queueBodies(events)): QueueRow[] {
  const hasBody = (turnId: string) => bodies.has(`user:${turnId}`);
  const messagesById = new Map(queue.messages.map(message => [message.turnId, message]));
  const turnsById = new Map(turns.map(turn => [turn.id, turn]));
  const ids = new Set([...queue.messages.filter(message => isUnfinishedQueueMessage(message)
    || message.state === "dispatched" && hasBody(message.turnId)).map(message => message.turnId),
    ...Object.keys(feedback.submissions), ...turns.filter(turn => turn.error != null && hasBody(turn.id)).map(turn => turn.id)]);
  return [...ids].flatMap(turnId => {
    const local = feedback.submissions[turnId];
    const observed = messagesById.get(turnId);
    const message = local?.message && (!observed || local.message.revision > observed.revision) ? local.message : observed;
    if (message?.state === "removed") return [];
    const handedOff = inputHandedOff(feedback, turnId) || bodies.has(`user:${turnId}`);
    const turn = turnsById.get(turnId);
    if (handedOff && message?.state !== "pending" && message?.state !== "steering" && message?.state !== "dispatching" && message?.state !== "suspended" && message?.state !== "uncertain"
      && queue.retryTurnId !== turnId && !turn && !(message?.state === "dispatched" && hasBody(turnId))) return [];
    const state: QueueDisplayState = turn?.outcome === "unknown" ? "executionUnknown"
      : turn?.status === "failed" ? "failed" : turn?.status === "interrupted" ? "interrupted"
      : turn?.status === "completed" ? "completed"
      : message?.state === "suspended" || message?.state === "uncertain" ? message.state
      : turn?.status === "starting" ? "preparing" : turn?.status === "running" || turn?.status === "cancelling" ? "running"
      : message?.state ?? local!.phase;
    const inTimeline = message?.transcriptSequence != null || Boolean(local?.timeline && (!message || local.steering));
    return [{ turnId, inTimeline, input: handedOff || !local && message?.state === "dispatched" ? null : local?.input ?? message?.input ?? null, state, message, error: turn?.error ?? local?.error }];
  });
}
