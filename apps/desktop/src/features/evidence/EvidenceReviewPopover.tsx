import { ShieldIcon } from "../../components/ui/icons";
import { useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale } from "../../i18n/locales";
import { EvidenceReviewContent } from "./EvidenceReviewContent";
import { useEvidenceReviewScope } from "./EvidenceReviewScope";
import { useEvidenceReview, type EvidenceReviewReference } from "./useEvidenceReview";

export function EvidenceReviewPopover({ reference, revision, locale, label, title, triggerClassName = "reviewer-review-trigger" }: {
  reference: EvidenceReviewReference; revision: number; locale: Locale; label: string; title: string; triggerClassName?: string;
}) {
  const scope = useEvidenceReviewScope();
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  const zh = locale === "zh-CN";
  const read = useEvidenceReview(open ? reference : null, revision, zh ? "无法读取证明复核" : "Proof review could not be read");
  return <Popover.Root modal={false} open={open} onOpenChange={setOpen}>
    <Popover.Trigger className={triggerClassName}>
      {triggerClassName === "reviewer-review-trigger" && <ShieldIcon size={16} aria-hidden="true" />}
      {label}
    </Popover.Trigger>
    <Popover.Portal {...popup}><Popover.Positioner align="end" side="bottom" sideOffset={8} collisionPadding={8} className="reviewer-review-positioner"><Popover.Popup className="reviewer-review-popover" aria-label={title}>
      <header><h3>{title}</h3><ActionButton purpose="assist" onClick={() => setOpen(false)}>{zh ? "关闭" : "Close"}</ActionButton></header>
      <div className="reviewer-review-popover__read"><ActionButton purpose="assist" disabled={read.loading} onClick={read.retry}>{zh ? "重新读取" : "Read again"}</ActionButton>{read.loading && <span role="status">{zh ? "正在读取…" : "Reading…"}</span>}</div>
      {read.error && <><ErrorProjection error={read.error} locale={locale} compact />{read.detail && <p>{zh ? "最新读取失败；下方保留上次读到的记录。" : "The latest read failed. The last read record remains below."}</p>}</>}
      {read.detail && <EvidenceReviewContent key={read.identity} review={read.detail} locale={locale} onNavigateRequirement={scope?.onNavigateRequirement && scope.canNavigateRequirement ? key => scope.canNavigateRequirement!(reference.changeId, key) ? () => { setOpen(false); scope.onNavigateRequirement!(reference.changeId, key); } : null : undefined} />}
      {!read.detail && !read.loading && !read.error && <p>{zh ? "本轮尚无已保存的正式复核结果。" : "This round has no saved formal review result."}</p>}
    </Popover.Popup></Popover.Positioner></Popover.Portal>
  </Popover.Root>;
}
