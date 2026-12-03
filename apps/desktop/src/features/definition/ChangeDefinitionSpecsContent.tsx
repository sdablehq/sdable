import { DisclosureSummary } from "../../components/ui/Disclosure";
import type { Locale, Translation } from "../../i18n/locales";
import { projectSpecTitleForDisplay } from "../../lib/openSpecPresentation";
import type { Change } from "../../types/change";
import { DefinitionSpecContent } from "./DefinitionDocumentContent";

export function ChangeDefinitionSpecsContent({ change, locale, t }: { change: Change; locale: Locale; t: Translation }) {
  const specs = change.definitionDocuments?.specs ?? [];
  return <section className="detail-section detail-definition-list spec-impact-section">
    <header className="spec-impact-heading"><div className="spec-impact-heading__title"><span>{t.relatedSpecs}</span>{specs.length > 0 && <small>{specs.length}</small>}</div>{specs.length > 0 && <p>{t.affectedSpecsDerived}</p>}</header>
    {specs.length === 0 ? <div className="spec-impact-empty"><strong>{t.affectedSpecsPendingTitle}</strong><span>{t.affectedSpecsPendingDescription}</span></div>
      : <ul className="spec-impact-list">{specs.map((spec) => {
        const impact = change.specImpacts.find((item) => item.key.replace(/\/spec$/, "") === spec.capability);
        const added = impact?.kind === "added";
        const requirementCount = change.requirements.filter((requirement) => requirement.kind === "openSpec" && requirement.spec === spec.capability).length;
        return <li className="spec-impact-row" data-operation={impact?.kind} key={spec.capability}><details><DisclosureSummary>
          <span className="spec-impact-row__operation"><b>{added ? "+" : impact?.kind ? "~" : ""}</b>{added ? t.specImpactAdded : impact?.kind ? t.specImpactModified : ""}</span>
          <span className="spec-impact-row__identity"><strong>{projectSpecTitleForDisplay(impact?.title ?? spec.capability)}</strong></span>
          <span className="spec-impact-row__count">{t.specImpactRequirementCount(requirementCount)}</span>
        </DisclosureSummary><div className="change-openspec__spec-document">
          <DefinitionSpecContent spec={spec} locale={locale} className="spec-impact-markdown" showTitle={false} />
        </div></details></li>;
      })}</ul>}
  </section>;
}
