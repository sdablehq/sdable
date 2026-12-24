import { ComposeIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { SdableCapabilityCard } from "./SdableCapabilityCard";
import { MarkdownView } from "../../components/ui/MarkdownView";
import type { CreatedChangeResult } from "../projects/sessionFeedback";
import type { Locale } from "../../i18n/locales";
import { capabilityViews } from "../../i18n/capabilityViews";
import "./createdChangeCard.scss";

export function CreatedChangeCard({ result, locale, onOpen }: { result: CreatedChangeResult; locale: Locale; onOpen: (id: string) => void }) {
  const introduction = result.introduction.trim().split(/\n\s*\n/).at(0)?.slice(0, 280) ?? "";
  const hasMore = introduction.length < result.introduction.trim().length;
  const t = capabilityViews[locale];
  return <SdableCapabilityCard className="created-change-card" title={t.createdChangeTitle} status={t.created} aria-label={t.createdChangeTitle}
    details={hasMore ? { label: locale === "zh-CN" ? "查看完整介绍" : "Read full introduction", content: <MarkdownView content={result.introduction} /> } : undefined}
    actions={<ActionButton purpose="advance" onClick={() => onOpen(result.id)}>{locale === "zh-CN" ? "打开变更" : "Open Change"}</ActionButton>}>
    <h3><ComposeIcon size={15} aria-hidden="true" />{result.title}</h3>
    <p className="created-change-card__summary">{introduction}{hasMore ? "…" : ""}</p>
  </SdableCapabilityCard>;
}
