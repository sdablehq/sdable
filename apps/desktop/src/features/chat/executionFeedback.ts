import type { AgentHistoryState, AgentTurn } from "../../types/session";
import { isTurnRunning } from "./turnTimePresentation";

export type ExecutionFeedback = {
  submissionTurnId?: string | null;
  hideEstablishing: boolean;
  hidePreparation: boolean;
  ownsWaiting: boolean;
};

export function projectExecutionFeedback(input: {
  sessionId: string | undefined;
  turn: AgentTurn | null | undefined;
  submissionPending: boolean;
  submissionTurnId?: string | null;
  isRunning: boolean;
  history: AgentHistoryState | null;
  preparingSessionId?: string | null;
  preparationTurnId?: string | null;
}): ExecutionFeedback {
  const turn = input.turn?.sessionId === input.sessionId ? input.turn : null;
  const establishing = input.history?.kind === "establishing";
  const executionId = (input.submissionPending ? input.submissionTurnId : null) ?? turn?.id;
  const preparationMatches = Boolean(executionId && input.sessionId && input.preparingSessionId === input.sessionId
    && input.preparationTurnId === executionId);
  const current = isTurnRunning(turn) || Boolean(turn && (input.isRunning || input.submissionPending || establishing || preparationMatches))
    || input.submissionPending;
  const ownsWaiting = current;
  const hideEstablishing = ownsWaiting && establishing;
  const hidePreparation = ownsWaiting && preparationMatches;
  return {
    submissionTurnId: input.submissionPending ? input.submissionTurnId ?? null : null,
    ownsWaiting,
    hideEstablishing,
    hidePreparation,
  };
}
