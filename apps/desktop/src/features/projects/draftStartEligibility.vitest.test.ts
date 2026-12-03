import { expect, test } from "vitest";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { draftApproveAndRunEligible } from "./draftStartEligibility";

test("detail Draft requires saved content and a current plan before the start entry becomes available", () => {
  const base = changeFixture({ projectId: "P", id: "C", stage: "Draft", description: "Goal" });
  expect(draftApproveAndRunEligible(base)).toBe(false);
  expect(draftApproveAndRunEligible({ ...base, definitionFingerprint: "definition" })).toBe(true);
  expect(draftApproveAndRunEligible({ ...base, definitionFingerprint: "definition", description: "  \n" })).toBe(false);
});

test("board card uses the projected current-plan fact without requiring definition documents", () => {
  const card = { projectId: "P", id: "C", title: "Draft", stage: "Draft" as const, revision: 3, createdAtMs: 1, stageEnteredAtMs: 1, hasDescription: true };
  expect(draftApproveAndRunEligible(card)).toBe(false);
  expect(draftApproveAndRunEligible({ ...card, hasCurrentDefinition: false })).toBe(false);
  expect(draftApproveAndRunEligible({ ...card, hasCurrentDefinition: true })).toBe(true);
  expect(draftApproveAndRunEligible({ ...card, hasDescription: false, hasCurrentDefinition: true })).toBe(false);
});
