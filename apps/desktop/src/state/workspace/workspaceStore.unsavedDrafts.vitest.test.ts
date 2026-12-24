import { expect, test } from "vitest";
import { createWorkspaceStore } from "./workspaceStore";
import { previewKey } from "./experimentPreview";

test("experiment drafts survive a new workspace, stay project-local and clear on removal", () => {
  const data = new Map<string, string>();
  const storage = () => ({
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => data.set(key, value),
    removeItem: (key: string) => data.delete(key),
  });
  const before = createWorkspaceStore(storage);
  before.selectProject("A");
  before.updatePreview("A", (preview) => ({
    ...preview,
    drafts: { trial: "in progress" },
    recipients: { trial: "discussion" },
    requests: { trial: { origin: "discussion", phase: "sending", revision: 2 } },
  }));
  const after = createWorkspaceStore(storage);
  after.selectProject("B");
  expect(after.read("B").preview.drafts).toEqual({});
  after.selectProject("A");
  expect(after.read("A").preview).toMatchObject({
    drafts: { trial: "in progress" },
    recipients: { trial: "discussion" },
    requests: {},
  });
  after.clearPreview("A");
  expect(data.has(previewKey("A"))).toBe(false);
  expect(after.read("A").preview.drafts).toEqual({});
});

test("a local storage failure keeps the draft in memory and marks the project unsaved", () => {
  const owner = createWorkspaceStore(() => {
    throw Error("unavailable");
  });
  owner.selectProject("A");
  owner.updatePreview("A", (preview) => ({ ...preview, drafts: { trial: "draft" } }));
  expect(owner.read("A").preview.drafts.trial).toBe("draft");
  expect(owner.read("A").previewSaveFailed).toBe(true);
});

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

test("old and malformed location hints never discard the annotation batch or unrelated drafts", () => {
  const row = {
    revision: 4,
    id: "old",
    scene: "original",
    locator: "scroll(0, 0)",
    text: "keep this",
    point: { x: 40, y: 20 },
    screen: { width: 400, height: 200 },
  };
  const capture = {
    entry: "index.html",
    area: { x: 30, y: 10, width: 20, height: 20 },
    capturedAt: 123,
    anchor: {
      kind: "web",
      route: 17,
      identity: 5,
      instance: 1,
      unique: true,
      space: "element",
      scroll: { x: 0, y: 40 },
      path: [["section", 2]],
      region: { x: 0.1, y: 0.2, width: 0.3, height: 0.4 },
    },
  };
  const data = JSON.stringify({
    annotations: {
      group: {
        rows: [
          row,
          { ...row, id: "new", capture },
          { ...row, id: "invalid", capture: { ...capture, anchor: { ...capture.anchor, path: [["<b>", 2]] } } },
        ],
        open: true,
      },
    },
    recipients: {},
    requests: {},
    drafts: { e: "draft" },
  });
  const store = createWorkspaceStore(() => ({ getItem: () => data, setItem() {}, removeItem() {} }));
  store.selectProject("A");
  const restored = store.read("A").preview;
  expect(restored.drafts.e).toBe("draft");
  expect(restored.annotations.group?.rows).toEqual([
    row,
    { ...row, id: "new", capture },
    { ...row, id: "invalid", capture: { ...capture, anchor: undefined } },
  ]);
});
