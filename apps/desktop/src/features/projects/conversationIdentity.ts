import type { ProjectStore } from "../../state/project/projectStore";
import type { ChatDraft } from "./useAgentSessionRuntime";

export function conversationIdentity(project: ProjectStore, sessionId: string | null, draft: ChatDraft | null) {
  if (draft) return `draft:${draft.instanceId}`;
  const origin = Object.values(project.store.getState().sessions.draftSubmissions).find(item => item.session?.id === sessionId);
  return origin ? `draft:${origin.draft.instanceId}` : sessionId ?? "empty";
}
