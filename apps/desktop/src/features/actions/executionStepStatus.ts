import type { ActionStep } from "../../types/action";
import { ERROR_CODES } from "../../lib/errorCatalog";

export function isDependencyBlockedStep(step: ActionStep): boolean {
  if (step.status !== "failed" || step.diagnostic?.code !== ERROR_CODES.previewServiceStartupFailed) return false;
  const data = step.diagnostic.data;
  if (!data || typeof data !== "object" || !("context" in data)) return false;
  const context = data.context;
  if (!context || typeof context !== "object" || !("service" in context)) return false;
  const service = context.service;
  return Boolean(service && typeof service === "object" && "failureKind" in service && service.failureKind === "dependencyFailed");
}
