import { DefinitionReferences, LegacyScopeRead } from "../projects/DefinitionReferences";
import { useDefinitionReading } from "./useDefinitionState";
import { type ReactNode } from "react";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { locales, type Locale } from "../../i18n/locales";
import { type DefinitionReview as DefinitionReviewData } from "../../lib/definitionReview";
import { DefinitionDocumentContent, definitionDocumentLabel, definitionDocumentSections, type DefinitionDocumentSection, type DefinitionSpec } from "../definition/DefinitionDocumentContent";
import { DefinitionSpecDeltaReading, DefinitionSpecProposal } from "../definition/DefinitionSpecReading";
import { DefinitionContextsReading, type DefinitionContextBaseline } from "../definition/DefinitionContextReading";
import type { DefinitionReviewProjection } from "../../types/session";
import { definitionReviewMuted, definitionReviewStatus } from "./definitionReviewPresentation";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";

type ReviewSection = "overview" | "description" | "contexts" | DefinitionDocumentSection | `file:${string}`;

type DefinitionReviewProps = {
  projectId?: string | undefined;
  review: DefinitionReviewData;
  locale: Locale;
  hideTitle?: boolean;
  actions?: ReactNode;
  proposalEventId?: string | undefined;
  viewIdentity?: string | undefined;
  projection?: DefinitionReviewProjection | null | undefined;
  currentSpecs?: readonly DefinitionSpec[] | undefined;
  currentSpecsError?: unknown;
  currentContexts?: readonly DefinitionContextBaseline[] | undefined;
  currentContextsError?: unknown;
  hideStatus?: boolean;
};

export function DefinitionReview({ projectId, review, locale, actions, proposalEventId, viewIdentity, projection, currentSpecs, currentSpecsError, currentContexts, currentContextsError, hideTitle = false, hideStatus = false }: DefinitionReviewProps) {
  const t = locales[locale];
  const languageNotice = review.locale !== locale ? (locale === "zh-CN" ? `方案原语言：${review.locale}；确认使用原方案语言。` : `Original proposal language: ${review.locale}; confirmation uses the original language.`) : undefined;
  const { reading, remember } = useDefinitionReading(viewIdentity);
  const { expanded } = reading;
  const selectSection = (value: ReviewSection) => remember({ section: value });
  const expandDetails = (value: boolean) => remember({ expanded: value });
  const contexts = review.documents.contexts ?? [];
  const files = review.documents.files ?? [];
  const { delivery: historicalScope } = review;
  const external = files.length > 0 || Boolean(historicalScope && !review.documents.proposal);
  const fileSection = (path: string) => `file:${encodeURIComponent(path)}` as const;
  const tabs = external
    ? [
      { id: "overview" as const, label: locale === "zh-CN" ? "总览" : "Overview" },
      { id: "description" as const, label: t.definitionReviewDescription },
      ...files.map(file => ({ id: fileSection(file.path), label: file.path })),
    ]
    : [
      { id: "overview" as const, label: locale === "zh-CN" ? "总览" : "Overview" },
      { id: "description" as const, label: t.definitionReviewDescription },
      ...(contexts.length > 0 ? [{ id: "contexts" as const, label: t.definitionReviewContexts }] : []),
      ...definitionDocumentSections.map(id => ({ id, label: definitionDocumentLabel(id, t) })),
    ];

  const section = tabs.some(tab => tab.id === reading.section) ? reading.section : "overview";
  const overview = section === "overview";
  const show = (id: typeof section) => overview || section === id;
  const diagnostics = projection?.diagnostics ?? [];
  const detailContent = <>
    {diagnostics.map((error, index) => <ErrorProjection key={index} error={toAppResponseError(error, t.unknownError)} locale={locale} />)}
  </>;
  const status = hideStatus ? languageNotice
    : projection?.state === "validated" && !projection.reason && !projection.qualificationStale
      ? null : projection ? definitionReviewStatus(projection, locale) : languageNotice;
  return <section id={proposalEventId ? "definition-proposal-" + encodeURIComponent(proposalEventId) : undefined}
    data-proposal-event-id={proposalEventId}
    className="definition-review" data-state={projection?.state} data-muted={projection ? definitionReviewMuted(projection) : false}
    data-valid={projection ? projection.state === "validated" && projection.reason === null ? "true" : "false" : "false"}>
    {status && <p className="definition-review__status" role="status">{status}</p>}
    <div className="definition-review__document">
      <DocumentTabs tabs={tabs} value={section} onChange={selectSection} label={t.definitionReviewTitle}>
        {overview && !hideTitle && review.title && <section className="definition-review__title-section">
          <h2>{review.title}</h2>
        </section>}
        {overview && <DefinitionReferences project={projectId ?? ""} items={review.documents.references} zh={locale === "zh-CN"} />}
        {overview && historicalScope && <LegacyScopeRead legacyScope={historicalScope} project={projectId ?? ""} zh={locale === "zh-CN"} />}
        {show("description") && (!overview || historicalScope?.plan !== review.description) && <section className="definition-review__section" data-overview={overview ? "true" : undefined}>
          {overview && <h2 className="definition-review__section-title">{t.definitionReviewDescription}</h2>}
          <div className="definition-review__section-body">
            <DefinitionDocumentContent content={review.description} locale={locale} kind="description" className="assistant-markdown" />
          </div>
        </section>}
        {show("contexts") && contexts.length > 0 && <section className="definition-review__section" data-overview={overview ? "true" : undefined}>
          {overview && <h2 className="definition-review__section-title">{t.definitionReviewContexts}</h2>}
          <div className="definition-review__section-body">
            <DefinitionContextsReading contexts={contexts} specs={review.documents.specs}
              currentContexts={currentContexts} currentContextsError={currentContextsError}
              locale={locale} emptyMessage={t.definitionReviewContextEmpty} />
          </div>
        </section>}
        {external ? files.map(file => {
          const id = fileSection(file.path);
          if (!show(id)) return null;
          return <section key={id} className="definition-review__section" data-overview={overview ? "true" : undefined}>
            {overview && <h2 className="definition-review__section-title">{file.path}</h2>}
            <div className="definition-review__section-body">
              <DefinitionDocumentContent content={file.content} locale={locale} className="assistant-markdown" />
            </div>
          </section>;
        }) : definitionDocumentSections.map(id => {
          if (!show(id)) return null;
          if (id === "specs") {
            const specs = review.documents.specs;
            return <section key={id} className="definition-review__section" data-overview={overview ? "true" : undefined}>
              {overview && <h2 className="definition-review__section-title">{t.definitionReviewRequirements}</h2>}
              <div className="definition-review__section-body">
                {overview
                  ? <DefinitionSpecProposal specs={specs} locale={locale} emptyMessage={t.definitionReviewNoSpecs} />
                  : <DefinitionSpecDeltaReading specs={specs} currentSpecs={currentSpecs} currentSpecsError={currentSpecsError}
                      locale={locale} emptyMessage={t.definitionReviewNoSpecs} />}
              </div>
            </section>;
          }
          const content = review.documents[id];
          return <section key={id} className="definition-review__section" data-overview={overview ? "true" : undefined}>
            {overview && <h2 className="definition-review__section-title">{tabs.find(tab => tab.id === id)!.label}</h2>}
            <div className="definition-review__section-body">
              <DefinitionDocumentContent content={content} locale={locale} className="assistant-markdown" />
            </div>
          </section>;
        })}
      </DocumentTabs>
    </div>
    {diagnostics.length > 0 && <details open={expanded} onToggle={event => expandDetails(event.currentTarget.open)}>
      <summary>{locale === "zh-CN" ? "诊断" : "Diagnostics"}</summary>{detailContent}
    </details>}
    {actions && <section key={proposalEventId} className="definition-review__actions" aria-label={t.planConfirmationAria}>{actions}</section>}
  </section>;
}
