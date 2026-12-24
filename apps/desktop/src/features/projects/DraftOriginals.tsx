import { useEffect, useRef, useState } from "react";
import type { Change, Original } from "../../types/change";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import { useWork } from "../exploration/work";
import { CreationMaterials } from "./CreationMaterials";
import { LegacyScopeRead, ReferenceMaterials } from "./DefinitionReferences";

type Props = {
  requested?: boolean;
  handled?: () => void;
  change: Change;
  editable: boolean;
  zh: boolean;
  busy: boolean;
  save: (change: Change, originals: Original[], done: () => void) => Promise<void>;
};

export function DraftOriginals({ change, editable, zh, busy, save, requested, handled }: Props) {
  const { projectId, legacyScope, draftOriginals } = change;
  const work = useWork();
  const [draft, edit] = useState<{ revision: number; items: Original[] }>();
  const anchor = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!requested) return;
    handled?.();
    if (!editable || legacyScope || change.definitionDocuments || busy || change.stage !== "Draft") return;
    edit(current => current ?? {revision: change.revision, items: draftOriginals ?? []});
    anchor.current?.scrollIntoView({block:"nearest"});
  }, [requested, handled, editable, busy, change, legacyScope, draftOriginals]);
  useUnsavedDraft(projectId, "draft-originals", Boolean(draft));
  if (legacyScope) {
    const duplicate = legacyScope.plan === change.description;
    if (duplicate && !legacyScope.requirements.length && !legacyScope.materials.length && !legacyScope.revision) return null;
    return <LegacyScopeRead project={projectId} legacyScope={legacyScope} zh={zh} hidePlan={duplicate} />;
  }
  if (change.definitionDocuments) return null;
  const canEdit = editable && change.stage === "Draft";
  const stale = draft && (!canEdit || draft.revision !== change.revision);
  return <section ref={anchor} className="draft-originals">
    {draft ? <>
      <fieldset disabled={stale || busy}>
        <CreationMaterials project={projectId} zh={zh} openPicker space={work?.catalog.changeSpaces.find(row=>row.change===change.id)?.space}
          versions={work?.project === projectId ? work.catalog.experiments.flatMap((e) => e.versions) : []}
          value={draft.items} update={(items) => edit({ ...draft, items: items ?? [] })} />
      </fieldset>
      {stale && <p role="alert">{zh ? "草稿已更改，请重新核对定稿。" : "Draft changed. Check the originals again."}</p>}
      <div className="definition-reference-row">
        <button disabled={busy} onClick={() => edit(undefined)}>{zh ? "取消" : "Cancel"}</button>
        <button disabled={busy || stale} onClick={() => void save(change, draft.items, () => edit(undefined))}>
          {zh ? "保存参考材料" : "Save references"}
        </button>
      </div>
    </> : <ReferenceMaterials project={projectId} zh={zh} items={draftOriginals?.map(original => ({ original })) ?? []}
      action={canEdit && <button type="button" disabled={busy}
        aria-label={draftOriginals?.length ? (zh ? "编辑参考材料" : "Edit references") : (zh ? "添加参考材料" : "Add references")}
        onClick={() => edit({ revision: change.revision, items: draftOriginals ?? [] })}>
        {draftOriginals?.length ? (zh ? "编辑" : "Edit") : (zh ? "添加" : "Add")}
      </button>} />}
  </section>;
}
