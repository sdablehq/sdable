import { applicationStore, type ApplicationAgentOperation } from "./applicationStore";

const pending = new Map<string, { operation: ApplicationAgentOperation; promise: Promise<unknown> }>();
export function runApplicationAgentOperation<T>(adapter: string, operation: ApplicationAgentOperation, execute: () => Promise<T>): Promise<T | null> {
  const directoryRead = operation === "checking";
  const key = JSON.stringify([adapter, directoryRead ? "directory" : "lifecycle"]);
  const current = pending.get(key);
  if (current) return Promise.resolve(null);
  applicationStore.setState(data => ({ agentFeedback: {
    ...data.agentFeedback, ...(directoryRead
      ? { connectorChecks: { ...data.agentFeedback.connectorChecks, [adapter]: true } }
      : { operations: { ...data.agentFeedback.operations, [adapter]: operation } }),
  } }));
  const task = Promise.resolve().then(execute).finally(() => {
    if (pending.get(key)?.promise !== task) return;
    pending.delete(key);
    applicationStore.setState(data => {
      const operations = { ...data.agentFeedback.operations };
      const connectorChecks = { ...data.agentFeedback.connectorChecks };
      if (directoryRead) delete connectorChecks[adapter]; else delete operations[adapter];
      return { agentFeedback: { ...data.agentFeedback, operations, connectorChecks } };
    });
  });
  pending.set(key, { operation, promise: task });
  return task;
}
