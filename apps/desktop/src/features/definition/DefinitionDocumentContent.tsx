import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Locale, Translation } from "../../i18n/locales";
import { projectOpenSpecMarkdownForDisplay } from "../../lib/openSpecPresentation";

export const definitionDocumentSections = ["proposal", "specs", "design", "tasks"] as const;
export type DefinitionDocumentSection = typeof definitionDocumentSections[number];
export const definitionDetailSections: readonly DefinitionDocumentSection[] = ["proposal", "design", "specs", "tasks"];
export type DefinitionSpec = { capability?: string; content?: string };

export function definitionDocumentLabel(section: DefinitionDocumentSection, t: Translation): string {
  switch (section) {
    case "proposal": return t.definitionReviewProposal;
    case "specs": return t.definitionReviewRequirements;
    case "design": return t.definitionReviewDesign;
    case "tasks": return t.definitionReviewTasks;
  }
}

export function DefinitionDocumentContent({ content, locale, kind = "openSpec", className, pending = false }: {
  content?: string | undefined;
  locale: Locale;
  kind?: "openSpec" | "description";
  className?: string | undefined;
  pending?: boolean;
}) {
  if (content === undefined) return pending ? <div className="definition-review__pending" aria-hidden="true" /> : null;
  return <MarkdownView {...(className === undefined ? {} : { className })} content={kind === "openSpec" ? projectOpenSpecMarkdownForDisplay(content, locale) : content} />;
}

export function DefinitionSpecsContent({ specs, locale, emptyMessage, pending = false, className }: {
  specs?: readonly DefinitionSpec[] | undefined;
  locale: Locale;
  emptyMessage?: string | undefined;
  pending?: boolean;
  className?: string | undefined;
}) {
  if (!specs?.length) {
    if (emptyMessage !== undefined) return <p className="muted">{emptyMessage}</p>;
    return pending ? <div className="definition-review__pending" aria-hidden="true" /> : null;
  }
  return <>{specs.map((spec, index) => <DefinitionSpecContent key={spec.capability ?? index} spec={spec} locale={locale} className={className} pending={pending} />)}</>;
}

export function DefinitionSpecContent({ spec, locale, className, pending = false, showTitle = true }: {
  spec: DefinitionSpec;
  locale: Locale;
  className?: string | undefined;
  pending?: boolean;
  showTitle?: boolean;
}) {
  return <section>
    {showTitle && spec.capability && <h3>{spec.capability}</h3>}
    <DefinitionDocumentContent content={spec.content} locale={locale} className={className} pending={pending} />
  </section>;
}
