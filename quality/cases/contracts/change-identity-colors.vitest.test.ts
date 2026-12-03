import assert from "node:assert/strict";
import { onTestFinished, test, vi } from "vitest";
import { assignChangeIdentityColors, CHANGE_IDENTITY_COLOR_COUNT, COMMON_CHANGE_IDENTITY_COLORS, SECONDARY_CHANGE_IDENTITY_COLORS, readChangeIdentityColors, saveChangeIdentityColors } from "../../../apps/desktop/src/features/projects/changeIdentityColors.ts";
import type { ChangeSummary } from "../../../apps/desktop/src/types/change.ts";
import { required } from "../../fixtures/assertions.ts";

const change = (index: number, stage: ChangeSummary["stage"] = "Draft") => ({
  id: `change-${String(index).padStart(2, "0")}`, createdAtMs: index, stage,
});

test("the common tier fills before the secondary tier and repetition stays balanced", () => {
  assert.equal(COMMON_CHANGE_IDENTITY_COLORS, 12);
  assert.equal(SECONDARY_CHANGE_IDENTITY_COLORS, 20);
  const changes = Array.from({ length: CHANGE_IDENTITY_COLOR_COUNT + 3 }, (_, index) => change(index));
  const colors = assignChangeIdentityColors({}, [...changes].reverse());
  const order = [0, 1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17, 6, 7, 8, 9, 10, 11, ...Array.from({ length: 14 }, (_, index) => index + 18)];
  assert.deepEqual(changes.map(({ id }) => colors[id]), [...order, 0, 1, 2]);
});

test("existing identities survive sorting and terminal transitions; a free common color goes to the next Change", () => {
  const initial = Array.from({ length: COMMON_CHANGE_IDENTITY_COLORS + 1 }, (_, index) => change(index));
  const first = assignChangeIdentityColors({}, initial);
  const withoutFirst = initial.map((item, index) => index === 0 ? change(0, "Done") : item);
  const second = assignChangeIdentityColors(first, [...withoutFirst].reverse());
  assert.equal(second[required(initial[0]).id], undefined);
  assert.equal(second[required(initial[12]).id], 6);
  assert.equal(assignChangeIdentityColors(second, [...withoutFirst, change(20)])[change(20).id], 0);
  assert.deepEqual(assignChangeIdentityColors({ [change(0).id]: 11 }, [change(0), change(1)]), {
    [change(0).id]: 11, [change(1).id]: 0,
  });
});

test("saved identity mapping is project scoped and invalid slots are ignored", () => {
  const values = new Map<string, string>();
  onTestFinished(() => { vi.unstubAllGlobals(); });
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => { values.set(key, value); },
  });

  saveChangeIdentityColors("one", { a: 3 });
  assert.deepEqual(readChangeIdentityColors("one"), { a: 3 });
  assert.deepEqual(readChangeIdentityColors("two"), {});
  values.set("sdable:change-identity-colors:one", JSON.stringify({ a: 3, old: 11, new: 31, b: 32, c: -1, d: "4" }));
  assert.deepEqual(readChangeIdentityColors("one"), { a: 3, old: 11, new: 31 });
  vi.stubGlobal("localStorage", { getItem: () => { throw new Error("storage unavailable"); } });
  assert.deepEqual(readChangeIdentityColors("one"), {});
});
