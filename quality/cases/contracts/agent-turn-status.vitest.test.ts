import assert from "node:assert/strict";
import { test } from "vitest";
import { isTurnRunning, isTurnTimeLive } from "../../../apps/desktop/src/features/chat/turnTimePresentation.ts";
import type { AgentTurn } from "../../../apps/desktop/src/types/session.ts";

const turn = { id: "turn:a", sessionId: "session:a", eventId: "assistant:a", phase: "streaming", status: "running", outcome: null, startedAtMs: 1000, finishedAtMs: null } as AgentTurn;

test("active execution and live time use durable Turn facts", () => {
  for (const phase of ["accepted", "dispatching", "dispatched", "streaming", "settling"] as const) {
    assert.equal(isTurnRunning({ ...turn, phase }), true);
  }
  assert.equal(isTurnRunning({ ...turn, phase: "terminal" }), false);
  assert.equal(isTurnRunning({ ...turn, status: "cancelling" }), false);
  assert.equal(isTurnTimeLive(turn), true);
  assert.equal(isTurnTimeLive({ ...turn, status: "cancelling" }), true);
  assert.equal(isTurnTimeLive({ ...turn, phase: "terminal" }), false);
  for (const outcome of ["completed", "failed", "interrupted", "unknown"] as const) {
    assert.equal(isTurnRunning({ ...turn, outcome }), false);
  }
});
