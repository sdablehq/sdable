import type { ActionExecution } from "../../types/action";

export type ExecutionReadScope = { projectId: string; changeId?: string };
const serviceKinds = new Set<ActionExecution["kind"]>(["approveAndRun", "resumeChange", "startPreview", "stopPreview"]);

export function isServiceExecution(execution: ActionExecution): boolean {
  return serviceKinds.has(execution.kind);
}

function belongs(execution: ActionExecution, scope: ExecutionReadScope): boolean {
  return execution.projectId === scope.projectId && (scope.changeId === undefined || execution.changeId === scope.changeId);
}

function replacesProvisional(previous: ActionExecution, next: ActionExecution): boolean {
  return previous.id === next.id && !previous.changeId && !!next.changeId;
}

export function mergeExactExecution(previous: ActionExecution | null, next: ActionExecution, scope: ExecutionReadScope): ActionExecution | null {
  if (!belongs(next, scope) || (previous && belongs(previous, scope) && next.id !== previous.id)) return previous;
  if (previous && !belongs(previous, scope)) return next;
  return !previous || next.revision > previous.revision || replacesProvisional(previous, next) ? next : previous;
}

export function mergeExecutionEventList(previous: ActionExecution[], next: ActionExecution, scope: ExecutionReadScope): ActionExecution[] {
  if (!belongs(next, scope)) return previous;
  const scoped = previous.filter((item) => belongs(item, scope));
  const index = scoped.findIndex((item) => item.id === next.id);
  if (index < 0) return [...scoped, next];
  const current = scoped[index];
  if (!current || current.revision >= next.revision && !replacesProvisional(current, next)) return scoped;
  return scoped.map((item, position) => position === index ? next : item);
}

export function mergeExecutionSnapshot(previous: ActionExecution[], snapshot: ActionExecution[], scope: ExecutionReadScope): ActionExecution[] {
  const oldById = new Map(previous.filter((execution) => belongs(execution, scope)).map((execution) => [execution.id, execution]));
  const nextById = new Map<string, ActionExecution>();
  for (const execution of snapshot) {
    if (!belongs(execution, scope)) continue;
    const earlier = nextById.get(execution.id) ?? oldById.get(execution.id);
    nextById.set(execution.id, earlier && earlier.revision > execution.revision && !replacesProvisional(earlier, execution) ? earlier : execution);
  }
  return [...nextById.values()];
}
