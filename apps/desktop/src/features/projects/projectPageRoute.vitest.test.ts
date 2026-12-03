import assert from "node:assert/strict";
import { test } from "vitest";
import { initialProjectPageRoute, navigateProjectPage, projectPageSurfaces, projectPageWithView } from "./projectPageRoute.ts";

test("obsolete Guide page destinations resolve to Changes without altering discussion identity", () => {
  const obsolete = { ...initialProjectPageRoute, space: "guide" as const };
  assert.equal(navigateProjectPage(initialProjectPageRoute, {space:"guide"}).space, "changes");
  assert.equal(projectPageSurfaces(obsolete).activeSessionSpace, "changes");
  assert.equal(projectPageSurfaces(obsolete).behaviorPanel, null);
  assert.equal(projectPageWithView(obsolete,"board").space,"changes");
  assert.equal(projectPageWithView(obsolete,"chat","guide").space,"guide");
  for (const space of ["changes","principles","specs","settings"] as const) {
    assert.equal(navigateProjectPage(initialProjectPageRoute,{space}).space,space);
  }
});
