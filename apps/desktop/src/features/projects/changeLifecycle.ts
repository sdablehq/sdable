import type { Translation } from "../../i18n/locales";
import type { ChangeStage } from "../../types/change";
import type { CapabilityDecision } from "../../types/projection";

export const CHANGE_STAGES: readonly ChangeStage[] = ["Draft", "Running", "Ready", "Done", "Cancelled"];
export const TERMINAL_STAGES: readonly ChangeStage[] = ["Done", "Cancelled"];
export const MAIN_STAGES: readonly ChangeStage[] = ["Draft", "Running", "Ready", "Done"];

export type ChangeLifecycleOperation = "approveAndRun" | "stop" | "resume" | "rework" | "accept" | "delete";
export type ChangeLifecycleOperationMap = Partial<Record<string, ChangeLifecycleOperation>>;

export function changeLifecycleOperationFor(
  operations: ChangeLifecycleOperationMap,
  changeId: string,
): ChangeLifecycleOperation | null {
  return operations[changeId] ?? null;
}

export function capabilityIsApplicable(decision: CapabilityDecision): boolean {
  return decision.status !== "notApplicable" && decision.status !== "satisfied";
}

export function capabilityIsAllowed(decision: CapabilityDecision): boolean {
  return decision.status === "allowed";
}

export function workspaceRecoveryCanContinue(decision: CapabilityDecision): boolean {
  return decision.status === "blocked" && decision.reason === "workspaceRecoveryRequired";
}

export function capabilityRetainsPendingOperation(operation: ChangeLifecycleOperation, decision: CapabilityDecision): boolean {
  return capabilityIsAllowed(decision) || (operation === "resume" && workspaceRecoveryCanContinue(decision));
}

export function changeStageLabel(stage: ChangeStage, t: Translation): string {
  switch (stage) {
    case "Draft": return t.stageDraft;
    case "Running": return t.stageRunning;
    case "Ready": return t.stageReady;
    case "Done": return t.stageDone;
    case "Cancelled": return t.stageCancelled;
  }
}
