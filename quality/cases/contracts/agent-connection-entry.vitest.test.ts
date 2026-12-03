import assert from "node:assert/strict";
import { test } from "vitest";
import { initialProjectPageRoute, navigateProjectPage, projectPageWithView, projectPageSurfaces } from "../../../apps/desktop/src/features/projects/projectPageRoute.ts";

test("configure Agent atomically replaces each page and chat with the Settings route", () => {
  for (const space of ["changes", "settings", "specs", "principles", "guide"] as const) {
    for (const view of ["board", "chat", "detail", "preview", "creation"] as const) {
      const destination = navigateProjectPage({ ...initialProjectPageRoute, space, view }, { space: "settings", section: "agents" });
      const surface = projectPageSurfaces(destination);
      assert.equal(surface.activeSessionSpace, "settings");
      assert.equal(surface.settingsOpen, true);
      assert.equal(surface.workspaceView, "board");
      assert.equal(surface.behaviorPanel, null);
      assert.equal(surface.settingsSection, "agents");
      const chat = projectPageWithView(destination, "chat", "settings");
      assert.equal(projectPageSurfaces(chat).settingsOpen, false);
      assert.equal(projectPageSurfaces(projectPageWithView(chat, "board")).settingsOpen, true);
    }
  }
});
