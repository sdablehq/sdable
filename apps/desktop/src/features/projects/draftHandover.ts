import type { ChatDraft } from "./useAgentSessionRuntime";

export function isHandoverDraft(draft: ChatDraft) {
  return draft.trigger === "changeNewSession"
    || (draft.trigger === "changesNewSession" && draft.subject === null && !draft.contextChangeIds?.length);
}
