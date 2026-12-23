import { expect, test } from "vitest";
import { createWorkspaceStore } from "./workspaceStore";

test("unsaved draft registrations are isolated by project and clear without touching other state", () => {
  const store = createWorkspaceStore();
  store.editComposerDrafts("A", { draft: "saved elsewhere" });
  store.setUnsavedDraft("A", "agent-intents-draft:1", true);
  store.setUnsavedDraft("B", "project-governance-draft:2", true);
  expect(store.read("A").unsavedDrafts).toEqual({ "agent-intents-draft:1": true });
  expect(store.read("B").unsavedDrafts).toEqual({ "project-governance-draft:2": true });
  const before = store.store.getState();
  store.setUnsavedDraft("A", "agent-intents-draft:1", true);
  expect(store.store.getState()).toBe(before);
  store.setUnsavedDraft("A", "agent-intents-draft:1", false);
  expect(store.read("A").unsavedDrafts).toEqual({});
  expect(store.read("A").composerDrafts).toEqual({ draft: "saved elsewhere" });
  expect(store.read("B").unsavedDrafts).toEqual({ "project-governance-draft:2": true });
});
