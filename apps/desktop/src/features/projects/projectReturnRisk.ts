import { changeCreationDraftHasInput, type ChangeCreationDraft } from "./changeCreationDraft";

export type ProjectReturnRisk = {
  activeWork: boolean;
  unsavedInput: boolean;
};

export type ProjectReturnRiskInput = {
  composerDrafts: Record<string, string>;
  reviewerInputs: Record<string, { text: string }>;
  changeCreationDraft: ChangeCreationDraft;
  unsavedDrafts: Record<string, boolean>;
  activeTurns: Record<string, unknown>;
  hasLiveAgentSessions: boolean;
  pendingAccept: boolean;
  pendingOperations: boolean;
};

function hasText(value: string | undefined) {
  return Boolean(value?.trim());
}

export function projectReturnRisk(input: ProjectReturnRiskInput): ProjectReturnRisk {
  const unsavedInput = Object.values(input.composerDrafts).some(hasText)
    || Object.values(input.reviewerInputs).some(entry => hasText(entry.text))
    || changeCreationDraftHasInput(input.changeCreationDraft)
    || Object.values(input.unsavedDrafts).some(Boolean);
  const activeWork = input.hasLiveAgentSessions
    || Object.keys(input.activeTurns).length > 0
    || input.pendingAccept
    || input.pendingOperations;
  return { activeWork, unsavedInput };
}
