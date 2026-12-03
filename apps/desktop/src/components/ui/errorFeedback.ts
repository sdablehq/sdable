import { ERROR_CATALOG, ERROR_CODES } from "../../lib/errorCatalog";
import type { ErrorPresentation } from "../../lib/errors";
import type { Locale } from "../../i18n/locales";

export function errorFeedback(projection: ErrorPresentation, locale: Locale, inUse: boolean) {
  const zh = locale === "zh-CN";
  const descriptor = projection.code === null ? undefined : ERROR_CATALOG[projection.code];
  const source = [projection.module ?? descriptor?.domain, projection.scenario ?? descriptor?.scenario].filter(Boolean).join(" / ");
  const unknown = projection.executionOutcome === "unconfirmed";
  const turnFailed = projection.code === ERROR_CODES.agentTurnFailed;
  return {
    source: source || (zh ? "来源未提供" : "Source not supplied"),
    state: unknown ? (zh ? "执行结果待确认" : "Execution outcome unconfirmed")
      : inUse ? (zh ? "本次会话访问未完成" : "Session access did not complete")
      : turnFailed ? (zh ? "Agent 回合未完成" : "Agent turn did not complete")
      : (zh ? "已收到错误报告" : "Error reported"),
    guidance: unknown
      ? (zh ? "请先核对相关任务的当前状态与结果，再决定后续操作。如需协助，可复制诊断信息用于排查。" : "Check the task’s current state and result before taking further action. Copy the diagnostics if you need help.")
      : inUse
        ? (zh ? "请检查是否有其他客户端正在使用此会话，再按会话页面的指引处理。此提示不会停止其他实例。" : "Check whether another client is using this session, then follow the session page’s guidance. This notice does not stop other instances.")
        : (zh ? "请查看相关任务或会话的当前状态，并按所在页面的指引处理。如需协助，可复制诊断信息用于排查。" : "Check the current state of the task or session and follow its page’s guidance. Copy the diagnostics if you need help."),
  };
}
