import type { Wire } from "./wire.ts";

const enabled = process.env.SDABLE_AGENT_TIMING === "1";

function wireId(value: unknown): string | number | undefined {
  if (typeof value === "number" && Number.isSafeInteger(value)) return value;
  if (typeof value === "string" && /^(?:sdable:\d+|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$/i.test(value)) return value;
  return undefined;
}

export function cancelTrace(phase: string, message: Wire, request?: Wire): void {
  if (!enabled) return;
  const params = message.params ?? {};
  const turn = params.turn ?? {};
  const status = turn.status ?? message.result?.stopReason;
  process.stderr.write(`SDABLE_ACP_CANCEL ${JSON.stringify({
    phase, timestampUnixMs: Date.now(), processId: process.pid,
    requestId: wireId(message.id ?? params.requestId),
    hostRequestId: wireId(request?.id),
    providerSessionId: wireId(params.sessionId ?? params.threadId ?? request?.params?.sessionId),
    providerTurnId: wireId(turn.id ?? params.turnId),
    status: ["interrupted", "completed", "failed", "cancelled", "end_turn", "max_tokens", "max_turn_requests", "refusal"].includes(status) ? status : undefined,
    errorCode: typeof message.error?.code === "number" ? message.error.code : undefined,
  })}\n`);
}
