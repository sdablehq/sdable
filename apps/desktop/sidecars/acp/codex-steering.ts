import type { Wire } from "./wire.ts";

export const boundary = "postModelRequest";

export function eligible(value: Wire): boolean {
  return value.hook_event_name === "PostModelRequest" && value.status === "completed";
}

export function receipt(result: Wire, boundaryId?: string): Wire {
  return boundaryId === undefined ? { ...result, boundary } : { ...result, boundary, boundaryId };
}
