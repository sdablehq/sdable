import { chooseNodeRuntime, getNodeRuntimeStatus, probeOpenSpecRuntime, selectNodeRuntime } from "../../lib/desktop";
import { applicationStore, publishApplicationRuntime, publishRuntimeFeedback } from "./applicationStore";
import { toAppResponseError } from "../../lib/errors";
let version = 0;
const pending = new Map<string, Promise<boolean>>();
export function nodeRuntimeWasRequested() { return version !== 0; }
export function runNodeRuntimeAction(kind: "refresh" | "choose" | "select", command: string | null, unknownError: string): Promise<boolean> {
  const key = JSON.stringify([kind, command]);
  const existing = pending.get(key);
  if (existing) return existing;
  const request = ++version;
  publishRuntimeFeedback({ refreshing: kind === "refresh", busy: kind !== "refresh", error: null });
  const promise = Promise.resolve().then(async () => {
    try {
      const next = kind === "refresh" ? await probeOpenSpecRuntime() : kind === "choose" ? await chooseNodeRuntime() : await selectNodeRuntime(command);
      if (request === version && next) { publishApplicationRuntime(next); return true; }
      return false;
    } catch (reason) {
      let readFailed = false;
      try {
        const saved = await getNodeRuntimeStatus();
        if (request === version) publishApplicationRuntime(saved);
      } catch { readFailed = true; }
      if (request === version) publishRuntimeFeedback({ historical: readFailed && applicationStore.getState().runtime !== null, error: toAppResponseError(reason, unknownError) });
      throw reason;
    } finally {
      if (request === version) publishRuntimeFeedback({ refreshing: false, busy: false });
      pending.delete(key);
    }
  });
  pending.set(key, promise);
  return promise;
}
