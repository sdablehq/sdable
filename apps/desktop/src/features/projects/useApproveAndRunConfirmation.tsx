import { useEffect, useRef, useState } from "react";
import { readDraftStartBasis } from "../../lib/changeOperationReads";
import { locales, type Locale } from "../../i18n/locales";
import type { ChangeSummary } from "../../types/change";
import { getChangeExecutionRecovery, type ChangeExecutionRecovery } from "../../lib/executionRecovery";
import { isFullCommitOid } from "../../lib/commitIdentity";
import { executionRecoveryCopy } from "../../i18n/executionRecoveryCopy";
import { ApproveAndRunDialog, type ApproveAndRunBasis, type ApproveAndRunRead } from "./ApproveAndRunDialog";

type ApprovalRequest = {
  projectId: string;
  changeId: string;
  locale: Locale;
  kind: "draft" | "recovery";
  operation?: "resume" | "rework";
  minimumRevision?: number;
  resolve: (basis: ApproveAndRunBasis | null) => void;
};

export function useApproveAndRunConfirmation(projectId: string | null, locale: Locale, onReturnToReview: (changeId: string) => void) {
  const requestRef = useRef<ApprovalRequest | null>(null);
  const currentProject = useRef(projectId);
  currentProject.current = projectId;
  const [pending, setPending] = useState<{ request: ApprovalRequest; read: ApproveAndRunRead } | null>(null);

  function settle(request: ApprovalRequest, basis: ApproveAndRunBasis | null) {
    if (requestRef.current !== request) return;
    requestRef.current = null;
    setPending(null);
    request.resolve(currentProject.current === request.projectId ? basis : null);
  }

  useEffect(() => () => {
    const request = requestRef.current;
    if (request?.projectId === projectId) settle(request, null);
  }, [projectId]);

  function readDraft(request: ApprovalRequest) {
    const { minimumRevision } = request;
    if (requestRef.current !== request || minimumRevision === undefined) return;
    setPending({ request, read: { status: "loading" } });
    const isCurrent = () => requestRef.current === request && currentProject.current === request.projectId;
    void readDraftStartBasis(request.projectId, request.changeId, minimumRevision)
      .then(result => {
        if (!isCurrent()) return;
        const t = locales[request.locale];
        if (!result || result.change.id !== request.changeId || result.change.projectId !== request.projectId
          || result.change.stage !== "Draft" || !result.change.description.trim()
          || result.change.revision < minimumRevision) {
          setPending({ request, read: { status: "unavailable", reason: t.changeExecutionDraftUnavailable } });
        } else if (!result.change.definitionFingerprint) {
          setPending({ request, read: { status: "unavailable", reason: t.draftStartNeedsPlan } });
        } else if (!result.graph.currentCommit.trim() || !result.graph.refName.trim()) {
          setPending({ request, read: { status: "unavailable", reason: t.changeExecutionBasisUnavailable } });
        } else {
          setPending({ request, read: { status: "ready", basis: { kind: "draft", ...result, locale: request.locale } } });
        }
      }).catch(error => {
        if (isCurrent()) setPending({ request, read: { status: "failed", error } });
      });
  }

  function requestApproval(summary: Pick<ChangeSummary, "projectId" | "id" | "revision">): Promise<ApproveAndRunBasis | null> {
    if (requestRef.current || !projectId || summary.projectId !== currentProject.current) return Promise.resolve(null);
    return new Promise(resolve => {
      const request: ApprovalRequest = { projectId, changeId: summary.id, locale, kind: "draft", minimumRevision: summary.revision, resolve };
      requestRef.current = request;
      readDraft(request);
    });
  }

  function readRecovery(request: ApprovalRequest) {
    if (requestRef.current !== request || !request.operation) return;
    setPending({ request, read: { status: "loading" } });
    const isCurrent = () => requestRef.current === request && currentProject.current === request.projectId;
    void getChangeExecutionRecovery(request.projectId, request.changeId).then((observation: ChangeExecutionRecovery) => {
      if (!isCurrent()) return;
      const c = executionRecoveryCopy[request.locale];
      const recovery = observation.recovery;
      if (observation.change.id !== request.changeId || observation.change.projectId !== request.projectId || observation.operation !== request.operation) {
        setPending({ request, read: { status: "unavailable", reason: c.mismatch } });
      } else if (recovery && (!observation.change.title?.trim() || !observation.change.description?.trim()
        || !Number.isSafeInteger(observation.change.revision) || observation.change.attemptId !== recovery.attemptId
        || observation.change.workspace?.id !== recovery.workspaceId || observation.change.workspace?.revision !== recovery.workspaceRevision
        || !recovery.confirmationBasis || !recovery.attemptId || !recovery.workspaceId || !Number.isSafeInteger(recovery.workspaceRevision)
        || !recovery.worktreePath || !recovery.branch || !isFullCommitOid(recovery.commit)
        || !["managedBranch", "approvedExecutionCommit"].includes(recovery.source)
        || recovery.definitionConfirmed !== true || !recovery.lossExplanation)) {
        setPending({ request, read: { status: "unavailable", reason: c.incomplete } });
      } else if (recovery) {
        setPending({ request, read: { status: "ready", basis: { kind: "recovery", observation, locale: request.locale } } });
      } else {
        settle(request, { kind: "healthy", change: observation.change, locale: request.locale });
      }
    }).catch(error => { if (isCurrent()) setPending({ request, read: { status: "failed", error } }); });
  }

  function requestRecovery(summary: Pick<ChangeSummary, "id" | "projectId">, operation: "resume" | "rework"): Promise<ApproveAndRunBasis | null> {
    if (requestRef.current || !projectId || summary.projectId !== currentProject.current) return Promise.resolve(null);
    return new Promise(resolve => {
      const request: ApprovalRequest = { projectId, changeId: summary.id, locale, kind: "recovery", operation, resolve };
      requestRef.current = request;
      readRecovery(request);
    });
  }

  const confirmationDialog = pending && pending.request.projectId === projectId
    ? <ApproveAndRunDialog locale={pending.request.locale} read={pending.read} operation={pending.request.operation}
        onReturn={() => { if (pending.request.kind === "draft") onReturnToReview(pending.request.changeId); settle(pending.request, null); }}
        onRetry={() => pending.request.kind === "recovery" ? readRecovery(pending.request) : readDraft(pending.request)}
        onApprove={basis => settle(pending.request, basis)} />
    : null;
  return { requestApproval, requestRecovery, confirmationDialog };
}
