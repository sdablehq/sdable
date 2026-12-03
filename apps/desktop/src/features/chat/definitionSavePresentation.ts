import type { DefinitionSaveCommand, DefinitionSaveResult } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import type { Locale } from "../../i18n/locales";
import { capabilityViews } from "../../i18n/capabilityViews";

export function canResumeDefinitionSave(result: DefinitionSaveResult | undefined, execution = result?.action) {
  return result?.ownerActive === false && result.command.canResume !== false
    && result.result?.actionExecutionId !== result.command.actionExecutionId
    && execution?.status !== "completed" && execution?.status !== "cancelled";
}

export function definitionSaveObservation(projectId: string, sessionId: string, command: DefinitionSaveCommand, actions: ActionExecution[], results: DefinitionSaveResult[], locale: Locale) {
  const result = results.find(item => item.command.commandId === command.commandId
    && item.command.proposal.eventId === command.proposal.eventId && item.command.actionExecutionId === command.actionExecutionId);
  const ownedProjectAction = result?.action;
  const execution = actions.find(action => action.id === command.actionExecutionId && action.projectId === projectId
    && (action.sessionId === sessionId || ownedProjectAction?.id === action.id
      && ownedProjectAction.sourceCommandId === command.commandId));
  const receipt = result?.createdChange;
  const created = receipt?.projectId === projectId && receipt.stage === "Draft"
    && (command.changeId === null || receipt.id === command.changeId) ? receipt : null;
  const saved = result?.result?.status === "completed" && result.result.actionExecutionId === command.actionExecutionId;
  const interrupted = result?.ownerActive === false;
  const status = saved ? locale === "zh-CN" ? "完整方案已保存" : "Full Definition saved"
    : execution?.status === "completed" ? locale === "zh-CN" ? "执行已结束，保存回执尚未读取" : "Execution ended; save receipt has not been read"
    : command.canResume === false ? locale === "zh-CN" ? "历史确认，保存未完成" : "Historical confirmation with an unfinished save"
    : execution?.status === "active" && interrupted ? locale === "zh-CN" ? "保存已中断，可继续保存原方案" : "Saving was interrupted; the original proposal can be resumed"
    : execution ? capabilityViews[locale].executionStatus[execution.status]
    : result?.error || command.lastError ? locale === "zh-CN" ? "保存未完成，请查看诊断" : "Saving is unfinished; see diagnostic"
    : locale === "zh-CN" ? "保存命令已接纳，执行状态尚未读取" : "Save command admitted; execution status has not been read";
  return { result, execution, created, saved, status };
}
