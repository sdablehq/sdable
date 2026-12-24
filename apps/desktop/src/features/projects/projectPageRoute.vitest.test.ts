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

test("delivery pages have independent routes and keep their origin across detail tabs", () => {
  for (const view of ["board", "allChanges", "cancelled"] as const) {
    const page = navigateProjectPage(initialProjectPageRoute, { space: "changes", view });
    assert.equal(page.view, view);
    const detail = projectPageWithView(page, "detail");
    const preview = projectPageWithView(detail, "preview");
    assert.equal(preview.returnTo, view);
    assert.deepEqual(projectPageWithView(preview, preview.returnTo!), page);
    assert.deepEqual(navigateProjectPage(preview, { space: "changes", view: "board" }), initialProjectPageRoute);
  }
});
