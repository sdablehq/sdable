import { Concept } from "../../components/ui/Concept";
import { useEffect, useRef } from "react";
import type { Translation } from "../../i18n/locales";
import { useChangeQueryPage } from "./useChangeQueryPage";
import { ChangePageControls } from "./ChangePageControls";
import { ChangeContextNames } from "./ChangeContextNames";
import "./ChangeContextChoices.scss";

const MAX_CONTEXT_CHANGES = 5;

type Props = {
  projectId: string;
  t: Translation;
  ownerId: string | null;
  selectedIds: string[];
  emptyLabel: string;
  onChange: (selectedIds: string[]) => void;
};

export function ChangeContextChoices({ projectId, t, ownerId, selectedIds, emptyLabel, onChange }: Props) {
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => { if (ownerId) root.current?.scrollIntoView({ block: "nearest" }); }, [ownerId]);
  const query = useChangeQueryPage(projectId, { excludeStage: "Cancelled", limit: 50 });
  const options = (query.page?.items.map((item) => item.change) ?? []).filter((change) => change.id !== ownerId);

  function toggle(id: string, checked: boolean) {
    if (!checked) {
      onChange(selectedIds.filter((item) => item !== id));
      return;
    }
    if (selectedIds.includes(id) || selectedIds.length >= MAX_CONTEXT_CHANGES) return;
    onChange([...selectedIds, id]);
  }

  return <div ref={root} className="draft-inline-choices change-context-choices" aria-busy={query.loading}>
    {selectedIds.length > 0 && <div>
      <strong>{t.selectedChanges}</strong>
      <ChangeContextNames projectId={projectId} ids={selectedIds} t={t} />
      {selectedIds.map((id) => <button type="button" key={id} onClick={() => toggle(id, false)} aria-label={`${t.cancel} ${id}`}>× {id}</button>)}
    </div>}
    <div className="change-context-choices__options" role="group" aria-label={t.contextChanges} tabIndex={0}>
      {query.page && options.length === 0 && <small>{emptyLabel}</small>}
      {options.map((change) => <label className="choice-row" key={change.id}>
        <input type="checkbox" checked={selectedIds.includes(change.id)} disabled={!selectedIds.includes(change.id) && selectedIds.length >= MAX_CONTEXT_CHANGES} onChange={(event) => toggle(change.id, event.target.checked)} />
        <span><Concept display="icon" kind="change" /> {change.title}</span>
      </label>)}
    </div>
    <ChangePageControls query={query} t={t} />
  </div>;
}
