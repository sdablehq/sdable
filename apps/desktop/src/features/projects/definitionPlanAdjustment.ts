import { sendAgentMessage } from "../../lib/desktop";
import { AppResponseError, commandOutcomeIsUnknown, retainHandlingError, toAppResponseError } from "../../lib/errors";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { updateSessionData, type PendingAdjustment } from "../../state/project/sessionState";
import type { ProjectStore } from "../../state/project/projectStore";
import type { AgentPermissionMode, AgentSession } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import type { AgentSubmissionFailure, AgentSubmissionResult } from "../chat/composerSubmission";
import { classifyLifecycleSubmission } from "../chat/composerSubmission";

export async function sendDefinitionPlanRequest(sessionId: string, request: PendingAdjustment, title?: string): Promise<AgentSubmissionResult> {
  try {
    await sendAgentMessage(sessionId, request.turnId, request.selection.model, request.selection.reasoningEffort,
      request.selection.serviceTier, request.content, request.outputLocale, request.permissionMode, [], [], "sdable", title,
      request.definitionTarget, { text: request.content, taskBytes: 0 });
    return { kind: "accepted" };
  } catch (error) {
    return classifyLifecycleSubmission(error, request.outputLocale)
      ?? (commandOutcomeIsUnknown(error) ? { kind: "execution-failed", sessionId, error }
        : { kind: "admission-failed", error });
  }
}

export async function submitDefinitionPlanAdjustment({ project, session, proposalEventId, current, title, locale, unknownError, getPermission, admissionFailure, refresh }: {
  project: ProjectStore; session: AgentSession; proposalEventId: string;
  current: Pick<PendingAdjustment, "content" | "selection" | "definitionTarget">;
  title: string; locale: Locale; unknownError: string;
  getPermission: () => AgentPermissionMode | null;
  admissionFailure: () => Extract<AgentSubmissionFailure, { kind: "admission-failed" }> | null;
  refresh: () => Promise<unknown>;
}) {
  const key = `${session.projectId}:${session.id}:${proposalEventId}`;
  const previous = project.store.getState().sessions.adjustments[key];
  let request = previous;
  if (!request) {
    if (session.status === "archived") throw new Error("The original proposal Session is archived");
    const permissionMode = getPermission();
    if (permissionMode === null) throw new Error(unknownError);
    const blocked = admissionFailure();
    if (blocked) throw blocked.error ?? blocked.reason ?? unknownError;
    request = { turnId: `turn:${crypto.randomUUID()}`, content: current.content, selection: { ...current.selection },
      definitionTarget: { ...current.definitionTarget }, permissionMode, outputLocale: locale };
  }
  updateSessionData(project, state => ({ ...state, adjustments: { ...state.adjustments, [key]: request } }));
  const result = await sendDefinitionPlanRequest(session.id, request, title);
  const unknown = result.kind === "execution-failed"
    || (previous && result.kind === "admission-failed" && isNotAdmitted(result.error));
  if (!unknown) updateSessionData(project, state => {
    const adjustments = { ...state.adjustments }; delete adjustments[key]; return { ...state, adjustments };
  });
  let failure: unknown = result.kind === "accepted" ? undefined : result.error ?? (request.outputLocale === "zh-CN"
    ? "调整的接纳结果尚未确认；已保留原稿与提交身份，请重试核对。"
    : "Adjustment admission is unknown; the draft and original request identity are retained. Retry to reconcile.");
  try { await refresh(); }
  catch (readError) {
    if (failure === undefined) throw readError;
    const primary = toAppResponseError(failure, "Plan adjustment failed");
    const secondary = toAppResponseError(readError, "Plan material refresh failed");
    if (primary instanceof AppResponseError && secondary instanceof AppResponseError) retainHandlingError(primary, secondary);
    failure = primary;
  }
  if (failure !== undefined) throw failure;
  const sameTarget = request.definitionTarget.planId === current.definitionTarget.planId
    && request.definitionTarget.proposalEventId === current.definitionTarget.proposalEventId
    && request.definitionTarget.fingerprint === current.definitionTarget.fingerprint;
  const sameSelection = request.selection.model === current.selection.model
    && request.selection.reasoningEffort === current.selection.reasoningEffort && request.selection.serviceTier === current.selection.serviceTier;
  if (request.content !== current.content || !sameTarget || !sameSelection) throw new Error(request.outputLocale === "zh-CN"
    ? "原调整已接纳；后来编辑的草稿仍保留，未重新提交。"
    : "The original adjustment was admitted; the later edited draft is retained and was not sent.");
}
