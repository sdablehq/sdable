import { expect, test } from "vitest";
import type { CheckConclusion, CheckItem } from "../../types/checks";
import { draftOpenSpecReceipt, managedDraftOpenSpecCheck } from "./startupChecks";

const openSpec = (conclusion: CheckConclusion): CheckItem => ({
  id: "draftOpenSpec",
  title: "OpenSpec startup check",
  state: { status: "settled", conclusion },
});

test("managed startup shows the same revision finding in the reply and after receipt recovery", () => {
  const check = openSpec({ kind: "blocked", reason: {
    code: "definitionNeedsRevision",
    message: "Preserve the current Scenario",
    details: [{ kind: "paths", label: "[ERROR] change-workspace-presentation/spec.md", paths: ["托管状态不替代 WorkRound 控制"] }],
  } });
  expect(managedDraftOpenSpecCheck({ checks: [check], components: [] })).toEqual(check);
  expect(managedDraftOpenSpecCheck({ status: "cancelled", resultSummary: { draftOpenSpec: check } })).toEqual(check);
});

test("managed startup reports a validator failure but lets a later failure keep its own cause", () => {
  const failure = openSpec({ kind: "failed", error: { code: 40501, message: "No validation result", data: { errorId: "validation" } } });
  expect(managedDraftOpenSpecCheck({ resultSummary: { data: { context: { startupChecks: [failure] } } } })).toEqual(failure);
  const passed = openSpec({ kind: "passed" });
  const laterFailure = { draftOpenSpec: passed, code: 40501, data: { errorId: "later" }, message: "The later operation failed" };
  expect(draftOpenSpecReceipt(laterFailure)).toEqual(passed);
  expect(managedDraftOpenSpecCheck({ status: "failed", resultSummary: laterFailure })).toBeUndefined();
});
