import type { Locale } from "../../i18n/locales";
import { locales } from "../../i18n/locales";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { DefinitionDocumentContent } from "./DefinitionDocumentContent";

export type DefinitionContextDeclaration = { context: string; content: string };
export type DefinitionContextBaseline = { context: string; content: string | null };
export type DefinitionContextSpec = { capability?: string; content?: string };

function contextOwner(capability: string): string {
  return capability.split("/")[0] ?? capability;
}

function ContextDeclaration({ context, specs, baseline, hasBaseline, locale }: {
  context: DefinitionContextDeclaration;
  specs: readonly DefinitionContextSpec[];
  baseline: DefinitionContextBaseline | undefined;
  hasBaseline: boolean;
  locale: Locale;
}) {
  const t = locales[locale];
  const zh = locale === "zh-CN";
  const domainSpecs = specs.filter(spec => spec.capability !== undefined && contextOwner(spec.capability) === context.context);
  const status = !hasBaseline || baseline === undefined
    ? undefined
    : baseline.content === null
      ? t.definitionReviewContextNew
      : baseline.content === context.content
        ? undefined
        : t.definitionReviewContextModified;
  return <section data-context={context.context}>
    <h3>{context.context}{status && <span className="definition-review__status"> · {status}</span>}</h3>
    <p className="muted">{t.definitionReviewContextPath}：<code>openspec/specs/{context.context}/context.yaml</code></p>
    <pre className="definition-context-reading__yaml"><code>{context.content}</code></pre>
    {domainSpecs.length > 0 && <section aria-label={zh ? "所属能力" : "Capabilities in this Context"}>
      <h4>{zh ? "所属能力" : "Capabilities in this Context"}</h4>
      {domainSpecs.map((spec, index) => <section key={spec.capability ?? index}>
        <h5>{spec.capability}</h5>
        <DefinitionDocumentContent content={spec.content} locale={locale} className="assistant-markdown" />
      </section>)}
    </section>}
  </section>;
}

export function DefinitionContextsReading({ contexts, specs, currentContexts, currentContextsError, locale, emptyMessage }: {
  contexts?: readonly DefinitionContextDeclaration[] | undefined;
  specs: readonly DefinitionContextSpec[];
  currentContexts?: readonly DefinitionContextBaseline[] | undefined;
  currentContextsError?: unknown;
  locale: Locale;
  emptyMessage?: string | undefined;
}) {
  const declarations = contexts ?? [];
  if (declarations.length === 0) return emptyMessage === undefined ? null : <p className="muted">{emptyMessage}</p>;
  const baselines = currentContexts === undefined
    ? undefined
    : new Map(currentContexts.map(baseline => [baseline.context, baseline]));
  return <>
    {currentContextsError != null && <ErrorProjection error={toAppResponseError(currentContextsError, locales[locale].unknownError)} locale={locale} />}
    {declarations.map(context => <ContextDeclaration key={context.context} context={context} specs={specs}
      baseline={baselines?.get(context.context)} hasBaseline={baselines !== undefined} locale={locale} />)}
  </>;
}
