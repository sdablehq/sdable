import { expect, test } from "vitest";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { recordChangeIdentityColors } from "./changeIdentityColors";

const active = (id: string, createdAtMs: number) => changeFixture({ id, projectId: "project", stage: "Running", createdAtMs });

test("recording one page preserves identities assigned for other pages", () => {
  const first = recordChangeIdentityColors({}, [active("a", 1)]);
  const second = recordChangeIdentityColors(first, [active("b", 2)]);
  expect(second.a).toBe(first.a);
  expect(second.b).toBeDefined();
  expect(second.b).not.toBe(second.a);
  const third = recordChangeIdentityColors(second, [active("c", 3)]);
  expect(third).toMatchObject(second);
  expect(third.c).toBeDefined();
  expect(new Set(Object.values(third)).size).toBe(3);
});

test.each(["Done", "Cancelled"] as const)("an observed %s releases its slot before assigning this page", stage => {
  const previous = recordChangeIdentityColors({}, [active("leaving", 1), active("off-page", 2)]);
  const next = recordChangeIdentityColors(previous, [
    active("new", 3),
    { ...active("leaving", 1), stage },
  ]);
  expect(next).toEqual({ "off-page": previous["off-page"], new: previous.leaving });
});
