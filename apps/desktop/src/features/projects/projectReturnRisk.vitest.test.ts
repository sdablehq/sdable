import { describe, expect, it } from "vitest";
import { emptyChangeCreationDraft } from "./changeCreationDraft";
import { projectReturnRisk, type ProjectReturnRiskInput } from "./projectReturnRisk";

const base: ProjectReturnRiskInput = {
  composerDrafts: {},
  reviewerInputs: {},
  changeCreationDraft: emptyChangeCreationDraft(),
  unsavedDrafts: {},
  activeTurns: {},
  hasLiveAgentSessions: false,
  pendingAccept: false,
  pendingOperations: false,
};

describe("project return risk", () => {
  it("treats a clean idle project as risk free", () => {
    expect(projectReturnRisk(base)).toEqual({ activeWork: false, unsavedInput: false });
  });

  it("reports unsaved text and draft selections as loss risk", () => {
    expect(projectReturnRisk({ ...base, composerDrafts: { draft: "  hello  " } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, composerDrafts: { draft: "   " } }).unsavedInput).toBe(false);
    expect(projectReturnRisk({ ...base, reviewerInputs: { session: { text: "comment" } } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, changeCreationDraft: { ...emptyChangeCreationDraft(), title: "Draft" } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, changeCreationDraft: { ...emptyChangeCreationDraft(), specKeys: ["a/spec"] } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, changeCreationDraft: { ...emptyChangeCreationDraft(), destinationRef: "release" } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, unsavedDrafts: { "project-entry-draft:x": true } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, unsavedDrafts: { "agent-intents-draft:x": true } }).unsavedInput).toBe(true);
    expect(projectReturnRisk({ ...base, unsavedDrafts: { "cleared:x": false } }).unsavedInput).toBe(false);
  });

  it("reports live sessions, active turns, pending accept and in-flight operations as current work", () => {
    expect(projectReturnRisk({ ...base, hasLiveAgentSessions: true }).activeWork).toBe(true);
    expect(projectReturnRisk({ ...base, activeTurns: { session: {} } }).activeWork).toBe(true);
    expect(projectReturnRisk({ ...base, pendingAccept: true }).activeWork).toBe(true);
    expect(projectReturnRisk({ ...base, pendingOperations: true }).activeWork).toBe(true);
    expect(projectReturnRisk({ ...base, activeTurns: { session: {} } }).unsavedInput).toBe(false);
  });
});
