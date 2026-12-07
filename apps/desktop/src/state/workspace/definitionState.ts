import type { DefinitionDocumentSection } from "../../features/definition/DefinitionDocumentContent";
import type { WorkspaceStore } from "./workspaceStore";

export type DefinitionReadingSection = "overview" | "description" | "contexts" | DefinitionDocumentSection | `file:${string}`;
export type DefinitionDraft = { content: string; customizing: boolean; revision: number };
export type DefinitionState = {
  selectedPlans: Record<string, string>;
  drafts: Record<string, DefinitionDraft>;
  reading: Record<string, { section: DefinitionReadingSection; expanded: boolean }>;
};

export function createDefinitionState(): DefinitionState {
  return { drafts: {}, reading: {}, selectedPlans: {} };
}

export function readDefinitionDraft(owner: WorkspaceStore, identity: string) {
  return owner.store.getState().definition.drafts[identity];
}

export const emptyDefinitionDraft: DefinitionDraft = { content: "", customizing: false, revision: 0 };
export const emptyDefinitionReading = { section: "overview" as DefinitionReadingSection, expanded: false };

export function editDefinitionDraft(owner: WorkspaceStore, identity: string, patch: Partial<Pick<DefinitionDraft, "content" | "customizing">>) {
  owner.store.setState(current => {
    const previous = current.definition.drafts[identity] ?? emptyDefinitionDraft;
    return { definition: { ...current.definition, drafts: { ...current.definition.drafts,
      [identity]: { ...previous, ...patch, revision: previous.revision + 1 },
    } } };
  });
}

export function clearDefinitionDraft(owner: WorkspaceStore, identity: string, expectedRevision: number) {
  owner.store.setState(current => {
    const value = current.definition.drafts[identity] ?? emptyDefinitionDraft;
    if (value.revision !== expectedRevision) return current;
    const drafts = { ...current.definition.drafts }; delete drafts[identity];
    return { definition: { ...current.definition, drafts } };
  });
}

export function rememberDefinitionReading(owner: WorkspaceStore, identity: string, patch: Partial<typeof emptyDefinitionReading>) {
  owner.store.setState(current => ({ definition: { ...current.definition,
    reading: { ...current.definition.reading, [identity]: { ...(current.definition.reading[identity] ?? emptyDefinitionReading), ...patch } },
  } }));
}

export function rememberDefinitionPlan(owner: WorkspaceStore, identity: string, planId: string) {
  owner.store.setState(({ definition }) => ({
    definition: { ...definition, selectedPlans: { ...definition.selectedPlans, [identity]: planId } },
  }));
}
