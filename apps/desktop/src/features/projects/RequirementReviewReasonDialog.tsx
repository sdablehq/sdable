import { useId } from "react";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Locale, Translation } from "../../i18n/locales";
import "./RequirementReviewReasonDialog.scss";

export function RequirementReviewReasonDialog({ identity, status, statusLabel, reason, historical, locale, t, onClose }: {
  identity: string;
  status: "unverified" | "notApproved" | "approved";
  statusLabel: string;
  reason: string;
  historical: boolean;
  locale: Locale;
  t: Translation;
  onClose: () => void;
}) {
  const zh = locale === "zh-CN";
  const titleId = useId();
  return <Dialog className="requirement-reason-dialog" labelledBy={titleId} onClose={onClose}>
    <section className="confirmation-card requirement-reason-dialog__card">
      <header className="requirement-reason-dialog__heading"><h2 id={titleId}>{zh ? "复核理由" : "Review reason"}</h2><DialogCloseButton label={t.close} onClick={onClose} /></header>
      <p className="requirement-reason-dialog__identity">{identity}</p>
      <p className="requirement-reason-dialog__verdict">
        <span className={`requirement-switcher__status requirement-switcher__status--${status}`}>{statusLabel}</span>
        {historical && <span>{zh ? "已记录的复核结论 · 当前工作区的适用性尚未验证" : "Recorded review conclusion · applicability to the current workspace is unverified"}</span>}
      </p>
      <div className="requirement-reason-dialog__body"><MarkdownView content={reason} /></div>
    </section>
  </Dialog>;
}
