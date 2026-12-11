import { useCallback, useEffect, useRef } from "react";
import { ensureAgentModels, isDesktopShellAvailable, loadAgentDraftModelParameters, loadAgentIntentModelParameters, releaseAgentDraftScope, type AgentModelParameters } from "../../lib/desktop";
import type { AgentPermissionMode } from "../../types/session";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { isHandoverDraft } from "./draftHandover";
import type { ChatDraft } from "./useAgentSessionRuntime";

type ComposerScope = {
  projectId: string | null | undefined;
  composerIdentity: string;
  draft: ChatDraft | null | undefined;
  adapter: string | null | undefined;
  permission: AgentPermissionMode | null;
  modelOnDemand: boolean;
};

function draftOptions(draft: ChatDraft) {
  if (draft.subject?.kind !== "change") return { contextChangeIds: draft.contextChangeIds ?? [] };
  return {
    changeId: draft.subject.changeId,
    contextChangeIds: draft.contextChangeIds ?? [],
  };
}

export function useComposer({ projectId, composerIdentity, draft, adapter, permission, modelOnDemand }: ComposerScope) {
  const draftId = draft?.instanceId;
  const workspace = useWorkspaceOwner();
  const preparations = useRef(new Set<Promise<unknown>>());

  const openModelMenu = useCallback(() => {
    if (!modelOnDemand || !adapter || !isDesktopShellAvailable()) return;
    void ensureAgentModels(adapter).catch(() => {});
  }, [adapter, modelOnDemand]);

  const applyParameters = useCallback((requested: string, parameters: AgentModelParameters) => {
    if (!projectId) return;
    const current = workspace.read(projectId).composerSelections[composerIdentity];
    if (current?.model !== requested) return;
    if (parameters.readOnly) {
      workspace.editComposerSelection(projectId, composerIdentity, {
        model: parameters.model,
        reasoningEffort: null,
        serviceTier: null,
        readOnly: true,
      });
    } else if (current.readOnly) {
      workspace.editComposerSelection(projectId, composerIdentity, { ...current, readOnly: false });
    }
  }, [composerIdentity, projectId, workspace]);

  const selectModel = useCallback((model: string) => {
    if (!modelOnDemand || !adapter || !isDesktopShellAvailable()) return;
    if (permission !== "requestApproval" && permission !== "approveForMe") return;
    const pending = projectId && draft && isHandoverDraft(draft)
      ? loadAgentDraftModelParameters(projectId, adapter, draft.instanceId, permission, model, draftOptions(draft))
      : loadAgentIntentModelParameters(adapter, model);
    const settled = pending.then(parameters => applyParameters(model, parameters));
    preparations.current.add(settled);
    const forget = () => { preparations.current.delete(settled); };
    void settled.then(forget, forget);
  }, [adapter, applyParameters, draft, modelOnDemand, permission, projectId]);

  useEffect(() => {
    if (!projectId || !adapter || !draftId || !isDesktopShellAvailable()) return;
    return () => {
      const pending = [...preparations.current];
      void Promise.allSettled(pending)
        .then(() => releaseAgentDraftScope(projectId, adapter, draftId))
        .catch(() => {});
    };
  }, [adapter, draftId, projectId]);

  return { openModelMenu, selectModel };
}
