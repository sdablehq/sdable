import { useState } from "react";
import { useStore } from "zustand";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { emptyDefinitionDraft, emptyDefinitionReading, rememberDefinitionReading } from "../../state/workspace/definitionState";

export function useDefinitionDraft(identity: string) {
  const owner = useWorkspaceOwner();
  const draft = useStore(owner.store, current => current.definition.drafts[identity] ?? emptyDefinitionDraft);
  return { owner, draft };
}

export function useDefinitionReading(identity: string | undefined) {
  const owner = useWorkspaceOwner();
  const shared = useStore(owner.store, current => identity ? current.definition.reading[identity] ?? emptyDefinitionReading : emptyDefinitionReading);
  const [local, setLocal] = useState(emptyDefinitionReading);
  return { reading: identity ? shared : local, remember: (patch: Partial<typeof emptyDefinitionReading>) => {
    if (identity) rememberDefinitionReading(owner, identity, patch);
    else setLocal(current => ({ ...current, ...patch }));
  } };

}
