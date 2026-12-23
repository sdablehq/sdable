import type { Wire } from "./wire.ts";

export const boundary = "claudeHooks";

export function eligible(value: Wire): boolean {
  return !value.agent_id && ["PostToolBatch", "Stop"].includes(value.hook_event_name);
}

export function receipt(result: Wire, boundaryId?: string): Wire {
  return boundaryId === undefined ? { ...result, boundary } : { ...result, boundary, boundaryId };
}
