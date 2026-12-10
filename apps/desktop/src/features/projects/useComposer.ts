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

/**
 * 页面动作只表达用户意图：打开菜单只读目录，选定模型才请求参数；原生会话的
 * 准备、复用与释放由 Host 按草稿作用域管理，页面不持有原生 reservation。
 */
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
      // The scope only exposes its current model. Project that readable value and
      // stop submitting configuration changes from the page.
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
      // Wait for every in-flight parameter query for this adapter before releasing
      // its draft scope, so a late preparation cannot land after the cleanup. The
      // release is scoped to this adapter and the draft identity can be prepared
      // again after switching back.
      const pending = [...preparations.current];
      void Promise.allSettled(pending)
        .then(() => releaseAgentDraftScope(projectId, adapter, draftId))
        .catch(() => {});
    };
  }, [adapter, draftId, projectId]);

  return { openModelMenu, selectModel };
}
