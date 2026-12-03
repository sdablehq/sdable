import type { ActionExecution } from "../../types/action";

export type AcceptDialogTarget = { projectId: string; changeId: string; commandId: string; executionId?: string };

export function acceptReceiptCommand(execution: ActionExecution): string | undefined {
  const summary = execution.resultSummary;
  return summary && typeof summary === "object" && "acceptCommandId" in summary && typeof summary.acceptCommandId === "string"
    ? summary.acceptCommandId : execution.sourceCommandId ?? undefined;
}

export function acceptActionBelongsToReceipt(execution: ActionExecution, target: Pick<AcceptDialogTarget, "projectId" | "changeId">, receiptCommand: string | undefined): boolean {
  return execution.kind === "acceptChange" && execution.projectId === target.projectId && execution.changeId === target.changeId
    && !!receiptCommand && (execution.sourceCommandId === receiptCommand || acceptReceiptCommand(execution) === receiptCommand);
}

export function latestAcceptAction(executions: ActionExecution[], target: Pick<AcceptDialogTarget, "projectId" | "changeId">, receiptCommand: string | undefined): ActionExecution | undefined {
  return executions
    .filter(execution => acceptActionBelongsToReceipt(execution, target, receiptCommand))
    .sort((left, right) => right.updatedAtMs - left.updatedAtMs)[0];
}

export function findAcceptAction(executions: ActionExecution[], target: AcceptDialogTarget, activeCommand?: string): ActionExecution | undefined {
  const request = activeCommand ?? target.commandId;
  return executions.find(item => item.kind === "acceptChange" && item.projectId === target.projectId
    && item.changeId === target.changeId && item.sourceCommandId === request);
}
