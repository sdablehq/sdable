import type { ReactNode, Ref } from "react";
import { DisclosureSummary } from "./Disclosure";
import type { Locale } from "../../i18n/locales";

export function BlockerTime({ at, locale }: { at?: number | null | undefined; locale: Locale }) {
  const zh = locale === "zh-CN";
  if (at == null) return <span>{zh ? "时间未记录" : "Time not recorded"}</span>;
  return <time dateTime={new Date(at).toISOString()} title={zh ? "来源 Turn 开始时间" : "Source turn start"}>
    {new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "short" }).format(at)}
  </time>;
}

export function BlockerHistory({ summaryRef, title, status, time, children }: {
  summaryRef?: Ref<HTMLElement>; title: string; status: string; time: ReactNode; children: ReactNode;
}) {
  return <details>
    <DisclosureSummary ref={summaryRef} className="work-round-blocker__summary" aria-label={`${title} · ${status}`}>
      <span className="work-round-blocker__identity"><span title={title}>{title}</span>{time}</span>
      <span className="work-round-blocker__status">{status}</span>
    </DisclosureSummary>
    {children}
  </details>;
}
