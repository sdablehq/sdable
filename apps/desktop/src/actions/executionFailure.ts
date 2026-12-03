import type { ActionExecution } from "../types/action";
import { isAppResponse } from "../lib/errors.ts";

export function executionFailure(execution: ActionExecution, fallback: string, stepDetail?: string): unknown {
  const response = isAppResponse(execution.resultSummary) && execution.resultSummary.code !== 0
    ? execution.resultSummary : null;
  const data = response?.data;
  const technicalDetail = data && typeof data === "object" && "technicalDetail" in data
    ? data.technicalDetail : undefined;
  if (stepDetail !== undefined && stepDetail !== execution.resultReason && stepDetail !== technicalDetail) return stepDetail;
  if (response) return response;
  const message = stepDetail ?? execution.resultReason ?? fallback;
  return execution.errorCode
    ? { code: execution.errorCode, message, data: { technicalDetail: message } }
    : message;
}
