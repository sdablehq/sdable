import { chatUserBodies } from "../../features/projects/history/projectionIndex";
import type { QueuedSessionMessage, SessionMessageInput, SessionMessageQueue } from "../../lib/desktop";
import type { AgentTurn, SessionEvent, SteeringBoundary } from "../../types/session";
import type { ProjectStore } from "./projectStore";
import { holdSessionRequest, settleSessionRequest, updateSessionData } from "./sessionState";

export type QueueSubmission = {
  turnId: string;
  input: SessionMessageInput;
  phase: "submitting" | "accepted" | "unknown" | "rejected";
  error: unknown;
  timeline: boolean;
  draftEvent?: SessionEvent;
  steering?: boolean;
  steeringPosition?: SteeringBoundary;
  message?: QueuedSessionMessage;
};
export type QueueFeedback = {
  submissions: Record<string, QueueSubmission>;
  handoff: ReadonlyMap<string, SessionMessageInput>;
  positions: ReadonlyMap<string, number>;
  lastPosition: number;
};
export const emptyQueueFeedback: QueueFeedback = { submissions: {}, handoff: new Map(), positions: new Map(), lastPosition: 0 };
const emptyQueue: SessionMessageQueue = { paused: false, error: null, messages: [] };
const feedbackKey = (sessionId: string, turnId: string) => `queue-feedback:${sessionId}:${turnId}`;
export const feedbackFor = (project: ProjectStore, sessionId: string) => project.store.getState().sessions.queueFeedback[sessionId] ?? emptyQueueFeedback;

function updateFeedback(project: ProjectStore, sessionId: string, update: (current: QueueFeedback) => QueueFeedback) {
  updateSessionData(project, state => {
    const current = state.queueFeedback[sessionId] ?? emptyQueueFeedback;
    const next = update(current);
    return next === current ? state : { ...state, queueFeedback: { ...state.queueFeedback, [sessionId]: next } };
  });
}
export function updateSubmission(project: ProjectStore, sessionId: string, turnId: string, update: (current: QueueSubmission) => QueueSubmission) {
  updateFeedback(project, sessionId, current => {
    const submission = current.submissions[turnId];
    if (!submission) return current;
    return { ...current, submissions: { ...current.submissions, [turnId]: update(submission) } };
  });
}

export function retainSubmissionFeedback(project: ProjectStore, sessionId: string, submission: QueueSubmission) {
  publishSubmissionFeedback(project, sessionId, submission, true);
}

function withInputPosition(feedback: QueueFeedback, turnId: string): QueueFeedback {
  if (feedback.positions.has(turnId)) return feedback;
  const position = feedback.lastPosition + 1;
  return { ...feedback, positions: new Map(feedback.positions).set(turnId, position), lastPosition: position };
}

export function publishSubmissionFeedback(project: ProjectStore, sessionId: string, submission: QueueSubmission, retainRequest = false) {
  if (inputHandedOff(feedbackFor(project, sessionId), submission.turnId)) return;
  if (retainRequest) holdSessionRequest(project, feedbackKey(sessionId, submission.turnId));
  updateFeedback(project, sessionId, current => ({ ...withInputPosition(current, submission.turnId),
    submissions: { ...current.submissions, [submission.turnId]: submission } }));
}

export function inputHandedOff(feedback: QueueFeedback, turnId: string) {
  return feedback.positions.has(turnId) && !feedback.submissions[turnId];
}

export function accepted(project: ProjectStore, sessionId: string, turnId: string) {
  const feedback = feedbackFor(project, sessionId);
  return inputHandedOff(feedback, turnId) || feedback.submissions[turnId]?.phase === "accepted";
}

export function acceptSubmission(project: ProjectStore, sessionId: string, turnId: string) {
  updateSubmission(project, sessionId, turnId, current => ({ ...current, phase: "accepted", error: null }));
}

export function releaseSubmission(project: ProjectStore, sessionId: string, turnId: string, handedOff: boolean, preview?: SessionMessageInput) {
  updateFeedback(project, sessionId, current => {
    if (!current.submissions[turnId] && (!handedOff || inputHandedOff(current, turnId))
      && current.handoff.get(turnId) === preview) return current;
    const submissions = { ...current.submissions };
    delete submissions[turnId];
    if (handedOff) {
      const handoff = new Map(current.handoff);
      if (preview) handoff.set(turnId, preview);
      else handoff.delete(turnId);
      return { ...withInputPosition(current, turnId), submissions, handoff };
    }
    const positions = new Map(current.positions);
    positions.delete(turnId);
    return { ...current, submissions, positions };
  });
  settleSessionRequest(project, feedbackKey(sessionId, turnId));
}

export function completeQueueDraftRecovery(project: ProjectStore, sessionId: string, turnId: string) {
  if (feedbackFor(project, sessionId).submissions[turnId]?.phase === "rejected") releaseSubmission(project, sessionId, turnId, false);
}

export function queueBodies(events: readonly SessionEvent[]): ReadonlyMap<string, SessionEvent> {
  return chatUserBodies(events);
}

export function observeSessionQueueTurns(project: ProjectStore, sessionId: string, turns: readonly AgentTurn[]) {
  for (const turn of turns) {
    const local = feedbackFor(project, sessionId).submissions[turn.id];
    if (turn.sessionId === sessionId && local && local.phase !== "accepted") acceptSubmission(project, sessionId, turn.id);
  }
}

export function needsInputPreview(event: SessionEvent) {
  return Boolean((event.parts.length ? event.parts.find(part => part.kind === "text")?.displayRanges?.text : event.contentRange)
    || event.imageRanges?.length);
}

export function observeReplayedInputPreviews(project: ProjectStore, sessionId: string, turnIds: readonly string[]) {
  if (!turnIds.length) return;
  const feedback = feedbackFor(project, sessionId);
  for (const turnId of turnIds) {
    const submission = feedback.submissions[turnId];
    if (!submission) continue;
    releaseSubmission(project, sessionId, turnId, true, submission.input);
  }
}

export function observeSessionQueueBodies(project: ProjectStore, sessionId: string, events: SessionEvent[], bodies = queueBodies(events)) {
  const feedback = feedbackFor(project, sessionId);
  const queue = project.store.getState().sessions.queues[sessionId]?.value ?? emptyQueue;
  const ids = new Set([...Object.keys(feedback.submissions), ...feedback.handoff.keys(),
    ...queue.messages.filter(message => !["dispatched", "removed"].includes(message.state)).map(message => message.turnId)]);
  for (const id of ids) {
    const body = bodies.get(`user:${id}`);
    if (body) {
      const preview = needsInputPreview(body) ? feedback.submissions[id]?.input ?? feedback.handoff.get(id) : undefined;
      releaseSubmission(project, sessionId, id, true, preview);
    } else if (feedback.handoff.has(id)) {
      releaseSubmission(project, sessionId, id, true);
    }
  }
}
