import type { Change } from "../../types/change";
import type { AgentSession } from "../../types/session";
import type { WorkspaceStore } from "../../state/workspace/workspaceStore";
import { isEvidenceReviewSession, type EvidenceReviewBySessionId } from "./evidenceReviewPresentation.ts";

export type ChatRailLayout = {
  changes: string[];
  sessions: Record<string, string[]>;
};

export function promoteRailSessionOrder(order: Record<string, string[]>, scope: string, sessionId: string) {
  return { ...order, [scope]: [sessionId, ...(order[scope] ?? []).filter((id) => id !== sessionId)] };
}

export function saveChatRailLayout(projectId: string, layout: ChatRailLayout) {
  try {
    localStorage.setItem(`sdable:chat-rail:${projectId}`, JSON.stringify(layout));
  } catch {
  }
}

const restoredLayouts = new WeakMap<WorkspaceStore, Set<string>>();

export function restoreChatRailLayout(workspace: WorkspaceStore, projectId: string) {
  let restored = restoredLayouts.get(workspace);
  if (!restored) { restored = new Set(); restoredLayouts.set(workspace, restored); }
  if (restored.has(projectId)) return;
  restored.add(projectId);
  let layout: Partial<ChatRailLayout> | null = null;
  try {
    const stored = localStorage.getItem(`sdable:chat-rail:${projectId}`);
    layout = stored ? JSON.parse(stored) as Partial<ChatRailLayout> : null;
  } catch {
  }
  workspace.orderRailChanges(projectId, Array.isArray(layout?.changes) ? layout.changes : []);
  workspace.orderRailSessions(projectId, layout?.sessions && typeof layout.sessions === "object" ? layout.sessions : {});
}

export function changeBelongsInSessionRail(change: Pick<Change, "stage">) {
  return change.stage !== "Done" && change.stage !== "Cancelled";
}

export function sessionRailIndicator(activeTurn: boolean, completionPending: boolean) {
  if (activeTurn) return "running" as const;
  if (completionPending) return "completion-pending" as const;
  return null;
}

export function sessionIsActive(projectedSessionIds: readonly string[], localSessionIds: readonly string[], sessionId: string) {
  return projectedSessionIds.includes(sessionId) || localSessionIds.includes(sessionId);
}

export function preferredDiscussionSession(sessions: AgentSession[], selectedSessionId: string | null, orderedSessionIds: string[], changeId: string, reviews: EvidenceReviewBySessionId = {}) {
  const available = (session: AgentSession | undefined): session is AgentSession => Boolean(session && !isEvidenceReviewSession(session, reviews) && session.subject?.kind === "change" && session.subject.changeId === changeId && session.status !== "archived");
  const selected = sessions.find((session) => session.id === selectedSessionId);
  if (available(selected)) return selected;
  for (const sessionId of orderedSessionIds) {
    const ordered = sessions.find((session) => session.id === sessionId);
    if (available(ordered)) return ordered;
  }
  return sessions.find(available) ?? null;
}
