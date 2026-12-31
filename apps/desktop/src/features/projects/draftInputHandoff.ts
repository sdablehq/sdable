import type { ProjectStore } from "../../state/project/projectStore";
import { historyIdentity, publishHistory, updateSessionData, type DraftSubmission } from "../../state/project/sessionState";
import { publishSubmissionFeedback, needsInputPreview, observeSessionQueueBodies, queueBodies, retainSubmissionFeedback } from "../../state/project/sessionQueueFeedback";
import type { AgentSession } from "../../types/session";

// The establishment event and the first-message receipt can arrive in either order.
export function waitForDraftSession(project: ProjectStore, request: DraftSubmission): Promise<string | null> {
  return new Promise(resolve => {
    const observe = () => {
      const { draftSubmissions, activeTurns } = project.store.getState().sessions;
      const latest = draftSubmissions[request.draft.instanceId];
      const streamSession = activeTurns[request.turnId]?.sessionId;
      const sessionId = latest?.turnId === request.turnId
        ? latest.session?.id ?? (streamSession !== request.turnId ? streamSession : null) : null;
      if (!sessionId && latest === request && latest.phase === "submitting" && streamSession) return;
      unsubscribe();
      resolve(sessionId ?? null);
    };
    const unsubscribe = project.store.subscribe(observe);
    observe();
  });
}

export function completeDraftInputRecovery(project: ProjectStore, draftId: string, turnId: string) {
  const request = project.store.getState().sessions.draftSubmissions[draftId];
  if (request?.turnId !== turnId || request.result?.kind !== "admission-failed") return;
  publishHistory(project, `draft:${draftId}`, current => ({ ...current,
    events: current.events.filter(event => event.eventId !== `user:${turnId}`), contextPreparation: null }));
}

export function handoffDraftInput(project: ProjectStore, request: DraftSubmission, session: AgentSession, phase: "accepted" | "unknown" = "accepted") {
  const draft = project.store.getState().sessions.histories[`draft:${request.draft.instanceId}`];
  const draftEvent = draft?.events.find(event => event.eventId === `user:${request.turnId}`);
  if (draftEvent || request.messageSource === "composer") {
    const key = historyIdentity(session);
    if (draft) publishHistory(project, key, current => ({ ...current, presentationScope: draft.presentationScope }));
    const current = project.store.getState().sessions.histories[key];
    const body = current && queueBodies(current.events).get(`user:${request.turnId}`);
    if (!body || needsInputPreview(body)) {
      const publish = request.messageSource === "composer" ? retainSubmissionFeedback : publishSubmissionFeedback;
      publish(project, session.id, { turnId: request.turnId, phase, error: phase === "unknown" ? request.error : null, timeline: true,
        ...(draftEvent ? { draftEvent } : {}),
        input: { ...request.selection, content: request.content, images: request.images, imageOffsets: request.imageOffsets ?? [], outputLocale: request.locale, permissionMode: request.permissionMode } });
      if (body && current) observeSessionQueueBodies(project, session.id, current.events);
    }
  }
  updateSessionData(project, state => {
    const histories = { ...state.histories }; delete histories[`draft:${request.draft.instanceId}`];
    return { ...state, histories };
  });
}
