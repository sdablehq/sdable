import { useState } from "react";
import type { Change, Original } from "../../types/change";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import { useWork } from "../exploration/work";
import { CreationMaterials } from "./CreationMaterials";
import { LegacyScopeRead, OriginalView } from "./DefinitionReferences";

type Props = {
  change: Change;
  editable: boolean;
  zh: boolean;
  busy: boolean;
  save: (change: Change, originals: Original[], done: () => void) => Promise<void>;
};

export function DraftOriginals({ change, editable, zh, busy, save }: Props) {
  const { projectId, legacyScope, draftOriginals } = change;
  const work = useWork();
  const [draft, edit] = useState<{ revision: number; items: Original[] }>();
  useUnsavedDraft(projectId, "draft-originals", Boolean(draft));
  if (legacyScope) {
    const duplicate = legacyScope.plan === change.description;
    if (duplicate && !legacyScope.requirements.length && !legacyScope.materials.length && !legacyScope.revision) return null;
    return <LegacyScopeRead project={projectId} legacyScope={legacyScope} zh={zh} hidePlan={duplicate} />;
  }
  if (change.definitionDocuments) return null;
  const canEdit = editable && change.stage === "Draft";
  if (!canEdit && !draftOriginals?.length && !draft) return null;
  const stale = draft && (!canEdit || draft.revision !== change.revision);
  return <section className="definition-reference-scope">
    {draft ? <>
      <fieldset disabled={stale || busy}>
        <CreationMaterials project={projectId} zh={zh}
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
    </> : <>
      {draftOriginals?.map((item, index) => <OriginalView key={item.version} project={projectId} item={item} index={index} zh={zh} />)}
      {canEdit && <button type="button" disabled={busy} onClick={() => edit({revision: change.revision, items: draftOriginals ?? []})}>
        {draftOriginals?.length ? (zh ? "编辑参考材料" : "Edit references") : (zh ? "添加参考材料" : "Add references")}
      </button>}
    </>}
  </section>;
}
