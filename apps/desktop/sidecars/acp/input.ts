import type { Wire } from "./wire.ts";
export const CLAIM = "sdable.com/input-claim";
export const SUPPLEMENT = "sdable.com/turn-supplement";
export const FACTS = "sdable.com/native-facts";
export const ITEM = "sdable.com/item-status";
export const INPUT_MATCH = "sdable.com/input-match";
export type InputClaim = { version: number; sessionId: string; turnId: string; userEventId: string; display?: unknown };
export type TurnSupplement = { version: number; instructions: string; context?: unknown };
export type ReplayInputMatch = { version: number; sessionId: string; turnId: string; eventId: string };

export function turnSupplement(value: unknown): TurnSupplement | undefined {
  if (!value || typeof value !== "object") return;
  const supplement = value as Wire;
  if (supplement.version !== 1 || typeof supplement.instructions !== "string") return;
  return { version: 1, instructions: supplement.instructions, context: supplement.context };
}

export function supplementText(supplement: TurnSupplement | undefined): string {
  if (!supplement) return "";
  const context = supplement.context;
  const hasContext = context !== undefined && context !== null
    && (typeof context !== "object" || Array.isArray(context) || Object.keys(context).length > 0);
  return hasContext ? `${supplement.instructions}\n\n${JSON.stringify(context)}` : supplement.instructions;
}

export function withClaim(update: Wire, claim?: InputClaim): Wire {
  return claim ? { ...update, _meta: { ...update._meta, [CLAIM]: claim } } : update;
}
export function updateId(update: Wire): string | undefined { return update.messageId ?? update.toolCallId; }
