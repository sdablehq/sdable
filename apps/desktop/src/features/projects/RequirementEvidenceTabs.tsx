import { useEffect, useRef, useState, type ReactNode } from "react";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { IconButton } from "../../components/ui/IconButton";
import { MaximizeIcon } from "../../components/ui/icons";
import { EvidenceOriginal } from "./EvidenceOriginalDialog";
import type { EvidenceRecord } from "../../types/evidence";
import type { Translation } from "../../i18n/locales";

type Material = { id: string; label: ReactNode; record: EvidenceRecord; details: ReactNode };

// A long review can contain many files and terminal snapshots. Only mount
// the selected original as it approaches the reading viewport.
function InlineOriginal({ record, t }: { record: EvidenceRecord; t: Translation }) {
  const region = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const element = region.current;
    if (!element) return;
    const observer = new IntersectionObserver(entries => {
      if (entries.some(entry => entry.isIntersecting)) {
        setVisible(true);
        observer.disconnect();
      }
    }, { rootMargin: "200px" });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return <div className="evidence-inline" ref={region}>
    {visible && <EvidenceOriginal record={record} t={t} />}
  </div>;
}

export function RequirementEvidenceTabs({ materials, t, zh, onView }: {
  materials: Material[]; t: Translation; zh: boolean; onView: (record: EvidenceRecord) => void;
}) {
  const [selected, setSelected] = useState<string | null>(null);
  const [visited, setVisited] = useState<string[]>([]);
  const current = materials.find(item => item.id === selected) ?? materials[0];
  const shown = current && !visited.includes(current.id) ? [...visited, current.id] : visited;
  if (!current) return null;

  function select(id: string) {
    setVisited(previous => previous.includes(id) ? previous : [...previous, id]);
    setSelected(id);
  }

  return <div className="requirement-evidence-reader">
    <DocumentTabs tabs={materials} value={current.id} onChange={select} label={zh ? "证据切换" : "Evidence selection"}
      tabsClassName="requirement-evidence-tabs" className="requirement-evidence-panel">
      {materials.filter(item => shown.includes(item.id)).map(item => <div key={item.id} hidden={item.id !== current.id}>
        <IconButton purpose="assist" className="requirement-evidence__open-original" label={t.evidenceRawMaterial}
          onClick={() => onView(item.record)}><MaximizeIcon size={15} aria-hidden="true" /></IconButton>
        {item.id === current.id && <InlineOriginal record={item.record} t={t} />}
        {item.details}
      </div>)}
    </DocumentTabs>
  </div>;
}
