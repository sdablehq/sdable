import type { SessionMessagePart } from "../types/session";

export function displayPartText(value: unknown): string {
  if (typeof value === "string") return value;
  if (value === undefined || value === null) return "";
  try {
    return JSON.stringify(value) ?? String(value);
  } catch {
    return String(value);
  }
}

export function hasFinalAnswerText(part: SessionMessagePart): boolean {
  return part.kind === "text" && part.messagePhase === "finalAnswer" && displayPartText(part.text).trim().length > 0;
}
