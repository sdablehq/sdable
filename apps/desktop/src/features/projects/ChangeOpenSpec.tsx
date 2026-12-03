import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { FocusIcon } from "../../components/ui/icons";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { useId, useState, type ReactNode } from "react";
import type { DefinitionDocuments } from "../../types/change";
import type { Locale, Translation } from "../../i18n/locales";
import { DefinitionDocumentContent, definitionDetailSections, definitionDocumentLabel, type DefinitionDocumentSection } from "../definition/DefinitionDocumentContent";
import "./ChangeOpenSpec.scss";

type Section = DefinitionDocumentSection;


export function ChangeOpenSpec({ documents, current = false, locale, t, specs }: { current?: boolean; documents: DefinitionDocuments | null; locale: Locale; t: Translation; specs: ReactNode }) {
  const [section, setSection] = useState<Section>("proposal");
  const id = useId();
  const labels: Record<Section, string> = { proposal: definitionDocumentLabel("proposal", t), design: definitionDocumentLabel("design", t), specs: t.relatedSpecs, tasks: definitionDocumentLabel("tasks", t) };
  return <section className={`change-openspec${documents ? "" : " change-openspec--empty"}`} aria-labelledby={`${id}-title`}>
    <h3 className="change-openspec__title" id={`${id}-title`}>{t.openSpecTitle}{documents && !current && <TooltipIcon label={t.openSpecOutdated} icon={<FocusIcon size={15} aria-hidden="true" />} />}</h3>
    {documents && <>
      <DocumentTabs tabs={definitionDetailSections.map(id => ({ id, label: labels[id] }))} value={section} onChange={setSection} label={t.openSpecTitle} className="change-openspec__body">
        {section === "specs" ? documents.specs.length ? specs : <p className="muted">{t.openSpecNoSpecs}</p>
          : <DefinitionDocumentContent className="change-openspec__document" content={documents[section]} locale={locale} />}
      </DocumentTabs>
    </>}
  </section>;
}
