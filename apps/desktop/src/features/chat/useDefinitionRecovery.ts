import { useStore } from "zustand";
import type { ProjectStore } from "../../state/project/projectStore";
import { updateSessionData, runSessionRequest, settleSessionRequest } from "../../state/project/sessionState";
import { confirmDefinitionReview, getDefinitionSaveCommand } from "../../lib/desktop";
import { AppResponseError, retainHandlingError, toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { Locale } from "../../i18n/locales";
import { canResumeDefinitionSave } from "./definitionSavePresentation";
import { retainDefinitionSaveResult } from "../projects/definitionSaveSubmission";

export type DefinitionRecoveryFeedback = {
  sessionId: string;
  commandId: string;
  busy: boolean;
  error: ApplicationCommandError | null;
};

export function useDefinitionRecovery(locale: Locale, refresh: (sessionId: string) => Promise<ApplicationCommandError | null | void>, projectScope: ProjectStore) {
  const recoveries = useStore(projectScope.store, state => state.sessions.recoveries);
  const feedback = Object.values(recoveries).find(item => item.busy) ?? Object.values(recoveries).at(-1) ?? null;
  async function resume(sessionId: string, commandId: string) {
    const key = `${sessionId}:${commandId}`;
    return runSessionRequest(projectScope, `recovery:${key}`, async () => {
      const publish = (busy: boolean, error: ApplicationCommandError | null) => updateSessionData(projectScope, state => ({ ...state,
        recoveries: { ...state.recoveries, [key]: { sessionId, commandId, busy, error } },
      }));
      publish(true, null);
      let error: ApplicationCommandError | null = null;
      const failure = (reason: unknown) => toAppResponseError(reason, locale === "zh-CN" ? "恢复失败" : "Recovery failed");
      try {
        const existing = await getDefinitionSaveCommand(projectScope.projectId, commandId, locale);
        if (!existing) throw new Error(locale === "zh-CN" ? "原保存请求不存在" : "The original save command is unavailable");
        retainDefinitionSaveResult(projectScope, existing);
        if (canResumeDefinitionSave(existing)) {
          if (!existing.planId) throw new Error(locale === "zh-CN" ? "原方案身份不可用" : "The original plan identity is unavailable");
          const response = await confirmDefinitionReview(projectScope.projectId, existing.planId, existing.command.proposal.eventId, existing.command.proposal.fingerprint, commandId, locale);
          if (response.kind === "accepted") {
            retainDefinitionSaveResult(projectScope, response.save);
            if (response.save.error) throw response.save.error;
          }
        }
      } catch (reason) { error = failure(reason); }
      try {
        const refreshError = await refresh(sessionId);
        if (error instanceof AppResponseError && refreshError instanceof AppResponseError) retainHandlingError(error, refreshError);
      } catch (reason) {
        const refreshError = failure(reason);
        if (error instanceof AppResponseError && refreshError instanceof AppResponseError) retainHandlingError(error, refreshError);
      }
      publish(false, error);
      settleSessionRequest(projectScope, `recovery:${key}`);
    });
  }
  return { feedback, resume };
}
