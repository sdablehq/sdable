import { useState, type ComponentProps, type ReactNode } from "react";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import "./sdableCapabilityCard.scss";

export function SdableCapabilityCard({ title, status, children, actions, details, collapse, className = "", ...props }: Omit<ComponentProps<"section">, "title"> & {
  title: string; status?: ReactNode | undefined; actions?: ReactNode | undefined; details?: { label: string; content: ReactNode; expanded?: boolean; onExpandedChange?: (expanded: boolean) => void } | undefined;
  collapse?: { expanded: boolean; label: string; onChange: (expanded: boolean) => void } | undefined;
}) {
  const [expanded, setExpanded] = useState(false);
  const detailsExpanded = details?.expanded ?? expanded;
  return <section {...props} className={`sdable-capability-card ${className}`}>
    <header className="sdable-capability-card__header">
      <img className="sdable-brand-mark" src="/assets/icons/brand/sdable-mark-gradient-light.svg" alt="" width="22" height="22" />
      <strong title={title}>{title}</strong>
      {status && <span className="sdable-capability-card__status" role="status">{status}</span>}
      {collapse && <button className="sdable-capability-card__toggle" type="button" aria-label={collapse.label} aria-expanded={collapse.expanded} onClick={() => collapse.onChange(!collapse.expanded)}><DisclosureChevron /></button>}
      {details && <button className="sdable-capability-card__toggle" type="button" aria-expanded={detailsExpanded} onClick={() => details.onExpandedChange ? details.onExpandedChange(!detailsExpanded) : setExpanded(!detailsExpanded)}>
        <span>{details.label}</span><DisclosureChevron />
      </button>}
    </header>
    {(!collapse || collapse.expanded) && <div className="sdable-capability-card__body">{children}{details && detailsExpanded && <div className="sdable-capability-card__details">{details.content}</div>}</div>}
    {actions && <footer className="sdable-capability-card__actions">{actions}</footer>}
  </section>;
}
