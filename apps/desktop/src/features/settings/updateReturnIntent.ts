type UpdateIntentEvent = { kind: "started" | "failed" | "finished"; id: number; error?: unknown };
let nextId = 0;
const listeners = new Set<(event: UpdateIntentEvent) => void>();

export function observeUpdateIntent(listener: (event: UpdateIntentEvent) => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function startUpdateIntent() {
  const id = ++nextId;
  for (const listener of listeners) listener({ kind: "started", id });
  return id;
}

export function finishUpdateIntent(id: number) {
  for (const listener of listeners) listener({ kind: "finished", id });
}

export function failUpdateIntent(id: number, error: unknown) {
  for (const listener of listeners) listener({ kind: "failed", id, error });
}
