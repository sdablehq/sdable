import type { ReactNode } from "react";
import type { Locale } from "../../i18n/locales";
import type { HumanBlocker } from "../../types/action";
import { capabilityViews } from "../../i18n/capabilityViews";
import { MarkdownView } from "./MarkdownView";

export function BlockerDecision({ locale, children }: { locale: Locale; children: ReactNode }) {
  return <section className="blocker-content__section">
    <h4>{capabilityViews[locale].blockerDecision}</h4>
    {children}
  </section>;
}

export function BlockerContent({ reason, blockers, locale, children, descriptionTitle }: {
  reason?: string | null | undefined; blockers?: HumanBlocker[] | null | undefined; locale: Locale; children?: ReactNode; descriptionTitle?: string;
}) {
  const t = capabilityViews[locale];
  return <div className="blocker-content">
    {!!(blockers?.length || reason) && <section className="blocker-content__section">
      <h4>{descriptionTitle ?? t.blockerDescription}</h4>
      {blockers?.length ? <ol className="blocker-content__items">
        {blockers.map((blocker, index) => <li key={`${index}-${blocker.title}`}>
          <strong>{blocker.title}</strong>
          <MarkdownView content={blocker.explanation} />
          <div className="blocker-content__human-action"><small>{t.blockerHumanAction}</small><MarkdownView content={blocker.humanAction} /></div>
        </li>)}
      </ol> : reason && <MarkdownView content={reason} />}
    </section>}
    {children && <BlockerDecision locale={locale}>{children}</BlockerDecision>}
  </div>;
}
