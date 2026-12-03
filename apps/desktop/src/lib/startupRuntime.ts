import type { OpenSpecRuntimeStatus } from "../types/semantics";

type Result = { runtime: OpenSpecRuntimeStatus; error?: never } | { error: unknown; runtime?: never };

export function createStartupRuntime() {
  let result: Promise<Result> | undefined;
  const subscribers = new Set<(pending: Promise<Result>) => void>();
  return {
    start(read: () => Promise<OpenSpecRuntimeStatus>) {
      if (result) return;
      result = Promise.resolve().then(read).then(
        runtime => ({ runtime }),
        error => ({ error }),
      );
      for (const subscriber of subscribers) subscriber(result);
      subscribers.clear();
    },
    read() { return result; },
    subscribe(observer: (pending: Promise<Result>) => void) {
      if (result) observer(result);
      else subscribers.add(observer);
      return () => { subscribers.delete(observer); };
    },
  };
}

export const startupRuntime = createStartupRuntime();
