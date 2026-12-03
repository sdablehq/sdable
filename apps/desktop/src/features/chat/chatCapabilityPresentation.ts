import type { Change } from "../../types/change";
import type { ChatReadyBasis } from "../../lib/changeOperationReads";
import type { RegisteredPreviewCapture } from "../../types/runtime";
import type { AgentTurn } from "../../types/session";

export type ChatChange = Pick<Change, "id" | "projectId" | "title" | "stage">;

export function capturesForTurn(turn: AgentTurn, change: ChatChange, captures: RegisteredPreviewCapture[]) {
  return captures.filter(item => item.projectId === change.projectId && item.changeId === change.id
    && item.capture.sourceTurnId === turn.id);
}

export function chatOutcome(turn: AgentTurn, change: ChatChange, ready: ChatReadyBasis | null | undefined) {
  if (turn.phase !== "terminal" || change.stage !== "Ready"
    || ready?.projectId !== change.projectId || ready.changeId !== change.id
    || ready.sourceTurnId !== turn.id) return null;
  return { kind: "ready" as const };
}
