import type { CheckItem } from "../../types/checks";
import type { ExecutionUnready } from "../../types/runtime";
import { AppResponseError, toAppResponseError, type ApplicationCommandError } from "../../lib/errors";

export type StartupCheckPresentation = ExecutionUnready["unready"] & { failure?: ApplicationCommandError };

export function startupCheckFailure(reason: unknown, fallback: string): StartupCheckPresentation | null {
  const failure = toAppResponseError(reason, fallback);
  if (!(failure instanceof AppResponseError) || !failure.data || typeof failure.data !== "object") return null;
  const context = (failure.data as { context?: unknown }).context;
  if (!context || typeof context !== "object") return null;
  const checks = (context as { startupChecks?: unknown }).startupChecks;
  if (!Array.isArray(checks) || !checks.every(check => check && typeof check.id === "string" && typeof check.title === "string" && check.state && ["notRun", "settled"].includes(check.state.status))) return null;
  return { components: [], checks: checks as CheckItem[], failure };
}

const record = (value: unknown) => value && typeof value === "object" ? value as Record<string, unknown> : undefined;

export function draftOpenSpecCheck(checks: readonly CheckItem[]) {
  return checks.find(check => check.id === "draftOpenSpec" && check.state.status === "settled");
}

function savedDraftOpenSpecCheck(value: unknown): CheckItem | undefined {
  const check = record(value);
  if (check?.id === "draftOpenSpec" && typeof check.title === "string" && record(check.state)?.status === "settled") return check as unknown as CheckItem;
  return undefined;
}

export function draftOpenSpecReceipt(summary: unknown): CheckItem | undefined {
  const value = record(summary);
  const checks = record(record(value?.data)?.context)?.startupChecks;
  return (Array.isArray(checks) ? checks.map(savedDraftOpenSpecCheck).find(Boolean) : undefined)
    ?? savedDraftOpenSpecCheck(value?.draftOpenSpec);
}

export function managedDraftOpenSpecCheck(result: unknown): CheckItem | undefined {
  const value = record(result);
  const check = Array.isArray(value?.checks)
    ? value.checks.map(savedDraftOpenSpecCheck).find(Boolean)
    : draftOpenSpecReceipt(value?.resultSummary) ?? draftOpenSpecCheck(startupCheckFailure(result, "")?.checks ?? []);
  if (check?.state.status !== "settled") return undefined;
  const { kind } = check.state.conclusion;
  return kind === "blocked" || kind === "failed" ? check : undefined;
}
