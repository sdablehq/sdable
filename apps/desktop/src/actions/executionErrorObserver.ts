import type { ActionExecution } from "../types/action";
import { errorLocale, reportError, type ErrorReportOptions } from "../lib/errorReporting.ts";
import { executionFailure } from "./executionFailure.ts";

type Reference = { projectId: string; executionId: string };
type Observation = { execution: ActionExecution; current: boolean };
type Report = (error: unknown, options?: ErrorReportOptions) => unknown;
const keyOf = (ref: Reference) => JSON.stringify([ref.projectId, ref.executionId]);
const terminal = (execution: ActionExecution) => ["failed", "completed", "cancelled"].includes(execution.status);

export class ExecutionErrorObserver {
  private readonly observations = new Map<string, Observation>();
  private readonly pending = new Map<string, Reference>();
  private readonly listeners = new Set<(ref: Reference) => void>();
  private readonly report: Report;
  constructor(report: Report = reportError) { this.report = report; }

  private reportFailure(execution: ActionExecution) {
    this.report(executionFailure(execution, errorLocale() === "zh-CN" ? "执行失败" : "Execution failed"), {
      title: execution.title,
      observationKey: `execution:${keyOf({ projectId: execution.projectId, executionId: execution.id })}`,
    });
  }

  track(ref: Reference) {
    const key = keyOf(ref);
    const previous = this.observations.get(key);
    if (previous) {
      previous.current = true;
      if (previous.execution.status === "failed") this.reportFailure(previous.execution);
      if (terminal(previous.execution)) return;
    }
    if (this.pending.has(key)) return;
    this.pending.set(key, ref);
    for (const listener of this.listeners) listener(ref);
  }

  observe(execution: ActionExecution | null | undefined, mode: "history" | "live" | "current" = "history") {
    if (!execution) return;
    const ref = { projectId: execution.projectId, executionId: execution.id };
    const key = keyOf(ref);
    const previous = this.observations.get(key);
    if (previous && previous.execution.revision > execution.revision) return;
    const current = mode === "current" || this.pending.has(key) || previous?.current === true
      || (mode === "live" && previous?.execution.status !== "failed");
    this.observations.set(key, { execution, current });
    if (execution.status === "failed" && current) this.reportFailure(execution);
    if (terminal(execution)) this.pending.delete(key);
    else this.pending.set(key, ref);
  }

  reconcile(projectId: string, executions: ActionExecution[], requestedIds: readonly string[]) {
    for (const execution of executions) if (execution.projectId === projectId) this.observe(execution);
    const ids = new Set(executions.filter(execution => execution.projectId === projectId).map(execution => execution.id));
    const requested = new Set(requestedIds);
    for (const [key, ref] of this.pending) {
      if (ref.projectId === projectId && requested.has(ref.executionId) && !ids.has(ref.executionId)) this.pending.delete(key);
    }
  }

  pendingReferences(): Reference[] { return [...this.pending.values()]; }
  subscribe(listener: (ref: Reference) => void): () => void {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  }
}

export const executionErrorObserver = new ExecutionErrorObserver();
