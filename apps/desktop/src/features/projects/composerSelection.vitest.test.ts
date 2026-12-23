import { expect, test } from "vitest";
import { requestedSelectionUpdate } from "./composerSelection";

const current = { model: "second", reasoningEffort: "high" as string | null, serviceTier: null as string | null };

test("a late result for a superseded selection is ignored", () => {
  expect(requestedSelectionUpdate(current, "first", { model: "first-native", readOnly: false })).toBeNull();
});

test("the current selection applies either the read-only native value or clears read-only", () => {
  expect(requestedSelectionUpdate(current, "second", { model: "second-native", readOnly: true })).toEqual({
    model: "second-native",
    reasoningEffort: null,
    serviceTier: null,
    readOnly: true,
  });
  expect(
    requestedSelectionUpdate({ ...current, readOnly: true }, "second", { model: "second-native", readOnly: false }),
  ).toEqual({ ...current, readOnly: false });
});

test("a settled query without a selection change leaves the page state untouched", () => {
  expect(requestedSelectionUpdate(undefined, "second", { model: "second-native", readOnly: false })).toBeNull();
  expect(requestedSelectionUpdate(current, "second", { model: "second-native", readOnly: false })).toBeNull();
});
