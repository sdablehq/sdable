import { supplementText, type TurnSupplement } from "./input.ts";
import type { Wire } from "./wire.ts";

export const TURN_INSTRUCTIONS_ERROR = "sdable.com/turn-instructions";
export class UnconfirmedTurnInstructions extends Error {}

type Pending = {
  segments: string[];
  supplement: TurnSupplement;
  response: "pending" | "returned";
  cancelled: boolean;
};

export function blockTurnInstructions(): Wire {
  return { decision: "block", reason: "Sdable could not deliver the instructions for this prompt." };
}

function promptText(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function textSegments(blocks: Wire[]): string[] {
  return blocks
    .filter(block => block.type === "text")
    .map(block => String(block.text ?? ""))
    .filter(segment => segment.trim().length > 0);
}

function matchesSubmittedPrompt(segments: string[], prompt: string): boolean {
  if (!segments.length) return true;
  let cursor = 0;
  for (const segment of segments) {
    const index = prompt.indexOf(segment, cursor);
    if (index < 0) return false;
    cursor = index + segment.length;
  }
  return true;
}

function delivery(supplement: TurnSupplement): Wire {
  return {
    hookSpecificOutput: {
      hookEventName: "UserPromptSubmit",
      additionalContext: supplementText(supplement),
    },
  };
}

export class TurnInstructions {
  private pending = new Map<string, Pending>();
  private steering = new Map<string, Pending[]>();

  prepare(session: string, blocks: Wire[], supplement: TurnSupplement | undefined): Pending | undefined {
    if (!supplement || !supplementText(supplement).trim()) return;
    if (this.pending.has(session)) throw new Error("An instruction Hook is already pending for this session");
    const claim: Pending = { segments: textSegments(blocks), supplement, response: "pending", cancelled: false };
    this.pending.set(session, claim);
    return claim;
  }

  prepareSteering(session: string, blocks: Wire[], supplement: TurnSupplement | undefined): Pending | undefined {
    if (!supplement || !supplementText(supplement).trim()) return;
    const claims = this.steering.get(session) ?? [];
    const claim: Pending = { segments: textSegments(blocks), supplement, response: "pending", cancelled: false };
    claims.push(claim);
    this.steering.set(session, claims);
    return claim;
  }

  output(input: Wire): Wire {
    if (input.hook_event_name !== "UserPromptSubmit") return blockTurnInstructions();
    const prompt = promptText(input.prompt);
    const claims = this.steering.get(input.session_id);
    if (claims?.length) {
      if (claims.some(claim => claim.cancelled && matchesSubmittedPrompt(claim.segments, prompt))) {
        return blockTurnInstructions();
      }
      const index = claims.findIndex(claim => claim.response === "pending" && matchesSubmittedPrompt(claim.segments, prompt));
      if (index >= 0) {
        const [claim] = claims.splice(index, 1);
        if (!claim) return blockTurnInstructions();
        if (!claims.length) this.steering.delete(input.session_id);
        return delivery(claim.supplement);
      }
    }
    const claim = this.pending.get(input.session_id);
    if (!claim) return {};
    if (claim.cancelled) return blockTurnInstructions();
    if (claim.response === "returned") return {};
    if (!matchesSubmittedPrompt(claim.segments, prompt)) return blockTurnInstructions();
    claim.response = "returned";
    return delivery(claim.supplement);
  }

  cancel(session: string): void {
    const claim = this.pending.get(session);
    if (claim) claim.cancelled = true;
    for (const steering of this.steering.get(session) ?? []) steering.cancelled = true;
  }

  finish(session: string, claim: Pending): void {
    if (this.pending.get(session) === claim) this.pending.delete(session);
  }

  finishSteering(session: string, claim: Pending): void {
    const claims = this.steering.get(session);
    if (!claims) return;
    const index = claims.indexOf(claim);
    if (index >= 0) claims.splice(index, 1);
    if (!claims.length) this.steering.delete(session);
  }

  clearSteering(session: string): void {
    this.steering.delete(session);
  }
}
