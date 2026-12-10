import type { ChatDraft } from "./useAgentSessionRuntime";

/**
 * A Composer draft keeps a stable Turn identity only when its first send can be
 * handed over with the native binding prepared for the same draft scope.
 */
export function isHandoverDraft(draft: ChatDraft) {
  return draft.trigger === "changeNewSession"
    || (draft.trigger === "changesNewSession" && draft.subject === null && !draft.contextChangeIds?.length);
}
