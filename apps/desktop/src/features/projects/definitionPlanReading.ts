import type { ActionExecution } from "../../types/action";
import type { Change } from "../../types/change";

export type DefinitionPlanReading =
  | { kind: "missing" }
  | { kind: "current" }
  | { kind: "outdated" }
  | { kind: "rejected"; executionId: string; diagnostic: unknown }
  | { kind: "incomplete"; executionId: string; diagnostic: unknown };

type PlanChange = Pick<Change, "id" | "delivery" | "definitionDocuments" | "definitionFingerprint">;

export function latestDefinitionExecution(change: PlanChange, executions: readonly ActionExecution[]) {
  return executions
    .filter(execution => execution.kind === "defineChange" && execution.changeId === change.id)
    .sort((left, right) => right.startedAtMs - left.startedAtMs || right.revision - left.revision)[0];
}

export function definitionPlanReading(change: PlanChange, executions: readonly ActionExecution[]): DefinitionPlanReading {
  const base: DefinitionPlanReading = !change.definitionDocuments && !change.delivery ? { kind: "missing" }
    : change.definitionFingerprint ? { kind: "current" } : { kind: "outdated" };
  if (base.kind === "current") return base;
  const execution = latestDefinitionExecution(change, executions);
  if (!execution || execution.status === "completed" || execution.status === "cancelled") return base;
  const validate = execution.steps.find(step => step.key === "validate" && step.status === "failed");
  const diagnostic = validate?.diagnostic ?? validate?.detail ?? execution.resultSummary ?? execution.blocker;
  if (execution.status === "active") return { kind: "incomplete", executionId: execution.id, diagnostic };
  if (base.kind === "outdated") {
    return validate ? base : { kind: "incomplete", executionId: execution.id, diagnostic };
  }
  if (validate) return { kind: "rejected", executionId: execution.id, diagnostic };
  return { kind: "incomplete", executionId: execution.id, diagnostic };
}
