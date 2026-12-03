import { expect, test } from "vitest";
import type { AgentTurn } from "../../types/session";
import { projectExecutionFeedback } from "./executionFeedback";

const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "answer", model: null,
  reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null,
  inputFingerprint: null, status: "running", phase: "streaming", outcome: null,
  providerTurnId: null, startedAtMs: 1000, finishedAtMs: null, error: null, revision: 1 };
const input = { sessionId: "session", turn, submissionPending: false,
  isRunning: false, history: { kind: "loaded" as const },
  preparingSessionId: "session", preparationTurnId: turn.id };

test("普通执行等待承接同一 Turn 的准备，不吞掉独立历史读面", () => {
  expect(projectExecutionFeedback({ ...input, history: { kind: "establishing" } })).toMatchObject({
    hideEstablishing: true, hidePreparation: true, ownsWaiting: true });
  for (const history of [null, { kind: "resumeOnly" as const }, { kind: "notStarted" as const },
    { kind: "unavailable" as const, reason: "read failed", retryable: true }]) {
    expect(projectExecutionFeedback({ ...input, history }).hideEstablishing).toBe(false);
  }
  expect(projectExecutionFeedback({ ...input, sessionId: "other" })).toMatchObject({
    hidePreparation: false, ownsWaiting: false });
});

test("本地提交优先于旧 Turn，只承接当前请求的准备", () => {
  const terminal = { ...turn, phase: "terminal" as const, status: "completed" as const, outcome: "completed" as const };
  const settled = { ...input, turn: terminal };
  expect(projectExecutionFeedback(settled).hidePreparation).toBe(true);
  const pending = { ...settled, submissionPending: true, submissionTurnId: "new-turn" };
  expect(projectExecutionFeedback(pending)).toMatchObject({
    hidePreparation: false, ownsWaiting: true, submissionTurnId: "new-turn" });
  expect(projectExecutionFeedback({ ...pending, preparationTurnId: "new-turn" }).hidePreparation).toBe(true);
});
