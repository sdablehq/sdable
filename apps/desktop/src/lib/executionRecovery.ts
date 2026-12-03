import type { Locale } from "../i18n/locales";
import type { Change } from "../types/change";
import type { RecoveredChangeResult } from "../types/runtime";
import { invoke } from "./desktop";

export interface WorkspaceRecoveryConfirmation {
  confirmationBasis: string;
  attemptId: string;
  workspaceId: string;
  workspaceRevision: number;
  worktreePath: string;
  branch: string;
  commit: string;
  source: "managedBranch" | "approvedExecutionCommit";
  definitionConfirmed: boolean;
  lossExplanation: string;
}

export interface ChangeExecutionRecovery {
  change: Change;
  operation: "resume" | "rework";
  recovery: WorkspaceRecoveryConfirmation | null;
}

export function getChangeExecutionRecovery(projectId: string, changeId: string): Promise<ChangeExecutionRecovery> {
  return invoke("get_change_execution_recovery", { projectId, changeId });
}

export function recoverChangeExecution(projectId: string, changeId: string, confirmationBasis: string, outputLocale: Locale, commandId: string): Promise<RecoveredChangeResult> {
  return invoke("recover_change_execution", { projectId, changeId, confirmationBasis, outputLocale, commandId });
}
