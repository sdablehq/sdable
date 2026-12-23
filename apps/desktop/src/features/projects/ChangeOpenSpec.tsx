import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { FocusIcon } from "../../components/ui/icons";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { useId, useState, type ReactNode } from "react";
import type { DefinitionDocuments } from "../../types/change";
import type { Locale, Translation } from "../../i18n/locales";
import { DefinitionDocumentContent, definitionDetailSections, definitionDocumentLabel, type DefinitionDocumentSection } from "../definition/DefinitionDocumentContent";
import "./ChangeOpenSpec.scss";

type Section = DefinitionDocumentSection;
type OpenSpecSection = Section | `file:${string}`;


export function ChangeOpenSpec({ documents, current = false, locale, t, specs, action }: { current?: boolean; documents: DefinitionDocuments | null; locale: Locale; t: Translation; specs: ReactNode; action?: ReactNode }) {
  const [section, setSection] = useState<OpenSpecSection>("proposal");
  const id = useId();
  const labels: Record<Section, string> = { proposal: definitionDocumentLabel("proposal", t), design: definitionDocumentLabel("design", t), specs: t.relatedSpecs, tasks: definitionDocumentLabel("tasks", t) };
  const files = documents?.files ?? [];
  const activeSection = (definitionDetailSections as readonly string[]).includes(section)
    ? section as Section : "proposal";
  if (documents && files.length > 0) {
    const sectionId = (path: string) => `file:${encodeURIComponent(path)}`;
    const active = files.some(file => section === sectionId(file.path)) ? section : sectionId(files[0]!.path);
    return <section className="change-openspec" aria-labelledby={`${id}-title`}>
      <header className="change-openspec__heading"><h3 className="change-openspec__title" id={`${id}-title`}>{t.openSpecTitle}{!current && <TooltipIcon label={t.openSpecOutdated} icon={<FocusIcon size={15} aria-hidden="true" />} />}</h3>{action}</header>
      <DocumentTabs tabs={files.map(file => ({ id: sectionId(file.path), label: file.path }))} value={active}
        onChange={value => setSection(value as OpenSpecSection)} label={t.openSpecTitle} className="change-openspec__body">
        {files.map(file => active === sectionId(file.path) && <DefinitionDocumentContent key={file.path}
          className="change-openspec__document" content={file.content} locale={locale} />)}
      </DocumentTabs>
    </section>;
  }
  return <section className={`change-openspec${documents ? "" : " change-openspec--empty"}`} aria-labelledby={`${id}-title`}>
    <header className="change-openspec__heading"><h3 className="change-openspec__title" id={`${id}-title`}>{t.openSpecTitle}{documents && !current && <TooltipIcon label={t.openSpecOutdated} icon={<FocusIcon size={15} aria-hidden="true" />} />}</h3>{action}</header>
    {documents && <>
      <DocumentTabs tabs={definitionDetailSections.map(id => ({ id, label: labels[id] }))} value={activeSection} onChange={value => setSection(value as OpenSpecSection)} label={t.openSpecTitle} className="change-openspec__body">
        {activeSection === "specs" ? documents.specs.length ? specs : <p className="muted">{t.openSpecNoSpecs}</p>
          : <DefinitionDocumentContent className="change-openspec__document"
              content={documents[activeSection]}
              locale={locale} />}
      </DocumentTabs>
    </>}
  </section>;
}
