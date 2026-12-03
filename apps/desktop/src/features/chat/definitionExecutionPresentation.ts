import type { ActionExecution } from "../../types/action";

export function showDefinitionExecution(eventId: string, execution?: ActionExecution): boolean {
  if (!execution || execution.kind !== "defineChange") return true;
  if (execution.confirmationBasis === eventId) return false;
  return Boolean(execution.confirmationBasis) || execution.status === "failed";
}
