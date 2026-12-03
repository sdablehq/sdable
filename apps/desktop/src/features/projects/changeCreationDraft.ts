export type ChangeCreationDraft = {
  title: string;
  description: string;
  destinationRef: string;
  specKeys: string[];
  principleKeys: string[];
  contextChangeIds: string[];
  selectedServiceIds: string[];
};

export type ChangeCreationDraftOwner = {
  changeCreationDraft: ChangeCreationDraft;
  resetChangeCreationDraft: () => void;
  replaceChangeCreationDraft: (draft: ChangeCreationDraft) => void;
};

export function emptyChangeCreationDraft(): ChangeCreationDraft {
  return {
    title: "",
    description: "",
    destinationRef: "",
    specKeys: [],
    principleKeys: [],
    contextChangeIds: [],
    selectedServiceIds: [],
  };
}

export function updateChangeCreationDraft(draft: ChangeCreationDraft, patch: Partial<ChangeCreationDraft>): ChangeCreationDraft {
  return {
    ...draft,
    ...patch,
    ...(patch.specKeys ? { specKeys: [...patch.specKeys] } : {}),
    ...(patch.principleKeys ? { principleKeys: [...patch.principleKeys] } : {}),
    ...(patch.selectedServiceIds ? { selectedServiceIds: [...patch.selectedServiceIds] } : {}),
    ...(patch.contextChangeIds ? { contextChangeIds: [...patch.contextChangeIds] } : {}),
  };
}
