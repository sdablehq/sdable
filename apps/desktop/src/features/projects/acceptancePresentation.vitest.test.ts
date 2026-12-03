import { expect, test } from "vitest";
import { actionExecutionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { acceptReceiptCommand, findAcceptAction, latestAcceptAction } from "./acceptancePresentation";

const target = { projectId: "project", changeId: "change", commandId: "accept:A" };

function accept(id: string, sourceCommandId: string, receiptCommand: string | null, updatedAtMs: number, status: "failed" | "completed" | "cancelled") {
  return actionExecutionFixture({
    id, projectId: "project", changeId: "change", kind: "acceptChange", status, sourceCommandId, updatedAtMs,
    ...(receiptCommand === null ? {} : { resultSummary: { acceptCommandId: receiptCommand } }),
  });
}

test("a newer recovery owns the receipt state instead of the older failure", () => {
  const old = accept("accept:old", "accept:A", "accept:A", 10, "failed");
  const recovery = accept("accept:recovery", "recover:B", "accept:A", 20, "failed");
  expect(acceptReceiptCommand(recovery)).toBe("accept:A");
  expect(latestAcceptAction([old, recovery], target, "accept:A")?.id).toBe("accept:recovery");
});

test("history lookup stays on the exact requested Action", () => {
  const old = accept("accept:old", "accept:A", "accept:A", 10, "failed");
  const recovery = accept("accept:recovery", "recover:B", "accept:A", 20, "failed");
  expect(findAcceptAction([old, recovery], { ...target, commandId: "recover:B" })?.id).toBe("accept:recovery");
  expect(findAcceptAction([old, recovery], target)?.id).toBe("accept:old");
});
