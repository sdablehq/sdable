import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { ActionButton } from "../../components/ui/ActionButton";
import type { EvidenceRecord } from "../../types/evidence";
import type { Translation } from "../../i18n/locales";

type Material = { id: string; label: string; record: EvidenceRecord; details: ReactNode };

export function RequirementEvidenceTabs({ materials, active, t, zh, onView }: {
  materials: Material[]; active: boolean; t: Translation; zh: boolean; onView: (record: EvidenceRecord) => void;
}) {
  const [selected, setSelected] = useState<string | null>(null);
  const [visited, setVisited] = useState<string[]>([]);
  const root = useRef<HTMLDivElement>(null);
  const positions = useRef(new Map<string, number>());
  const current = materials.find(item => item.id === selected) ?? materials[0];
  useEffect(() => {
    if (active && current && !visited.includes(current.id)) setVisited(previous => previous.includes(current.id) ? previous : [...previous, current.id]);
  }, [active, current?.id, visited]);
  useLayoutEffect(() => {
    if (!active || !current) return;
    const scroll = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (scroll) scroll.scrollTop = positions.current.get(current.id) ?? 0;
  }, [active, current?.id]);
  if (!current) return null;

  function select(id: string) {
    const scroll = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    if (scroll) positions.current.set(current!.id, scroll.scrollTop);
    setVisited(previous => previous.includes(id) ? previous : [...previous, id]);
    setSelected(id);
  }

  return <div ref={root} className="requirement-evidence-reader">
    <DocumentTabs tabs={materials} value={current.id} onChange={select} label={zh ? "证据切换" : "Evidence selection"}
      tabsClassName="requirement-evidence-tabs" className="requirement-evidence-panel">
      {materials.filter(item => visited.includes(item.id)).map(item => <div key={item.id} hidden={item.id !== current.id}>
        {item.details}
        <ActionButton purpose="manage" className="requirement-evidence__open-original" onClick={() => onView(item.record)}>{t.evidenceRawMaterial}</ActionButton>
      </div>)}
    </DocumentTabs>
  </div>;
}
