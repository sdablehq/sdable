import type { ChangeSummary } from "../../types/change";
import type { AgentSession, SessionEvent } from "../../types/session";
import { sdableMcpToolName, sdableToolResult, serializeActivityItem } from "../chat/activityParts.ts";

export function isChangesNewSession(session: Pick<AgentSession, "sessionSpace" | "subject"> | null | undefined) {
  return session?.sessionSpace === "changes" && session.subject === null;
}

export function canSummarizeSession(session: AgentSession | null | undefined, events: SessionEvent[]) {
  return isChangesNewSession(session) && session?.status !== "archived" && events.length > 0;
}

export type CreatedChangeResult = { id: string; projectId: string; title: string; introduction: string };

export type CreatedChangePresentation = CreatedChangeResult & { anchor: null };

export function createdChangesForSession(session: AgentSession | null | undefined, events: SessionEvent[], changes: Pick<ChangeSummary, "id" | "projectId" | "title">[]): CreatedChangePresentation[] {
  if (!session || !isChangesNewSession(session)) return [];
  const results = new Map<string, CreatedChangePresentation>();
  for (const event of events) for (const part of event.parts) {
    const name = sdableMcpToolName(serializeActivityItem(part)) ?? part.toolData?.name;
    if (part.kind !== "toolCall" || name !== "sdable_create_change" || part.status !== "complete" || part.resultTruncated || !part.result) continue;
    try {
      const value = sdableToolResult(part.result);
      if (!value) continue;
      if (typeof value.id !== "string" || !value.id || value.projectId !== session.projectId || typeof value.title !== "string" || typeof value.description !== "string" || value.stage !== "Draft") continue;
      const current = changes.find((change) => change.id === value.id && change.projectId === session.projectId);
      results.set(value.id, { id: value.id, projectId: session.projectId, title: current?.title ?? value.title, introduction: value.description, anchor: null });
    } catch {  }
  }
  return [...results.values()];
}
