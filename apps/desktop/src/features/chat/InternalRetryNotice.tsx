import "./internalRetryNotice.scss";
import type { Locale, Translation } from "../../i18n/locales";
import type { AgentInternalRetry } from "../../types/session";
import { ActivityTypeIcon } from "./ActivityTypeIcon";

type InternalRetryCopy = Pick<Translation,
  "agentInternalRetry" | "agentInternalRetryAttempt" | "agentInternalRetryNextAttempt">;

type InternalRetryNoticeProps = {
  retry: AgentInternalRetry;
  agentName: string;
  copy: InternalRetryCopy;
  locale: Locale;
};

export function InternalRetryNotice({ retry, agentName, copy, locale }: InternalRetryNoticeProps) {
  const nextAt = retry.nextRetryAt ? new Date(retry.nextRetryAt) : null;
  const nextLabel = nextAt && !Number.isNaN(nextAt.getTime())
    ? copy.agentInternalRetryNextAttempt(nextAt.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit" }))
    : null;
  return <div className="assistant-activity__item assistant-activity__item--static internal-retry" role="status" aria-live="polite">
    <div className="assistant-activity__item-heading">
      <ActivityTypeIcon kind="retry" />
      <strong className="assistant-activity__item-label" data-active="true">{copy.agentInternalRetry(agentName)}</strong>
      {retry.attempt != null && <small>{copy.agentInternalRetryAttempt(retry.attempt, retry.maxAttempts ?? null)}</small>}
    </div>
    <p className="internal-retry__reason">{retry.reason}</p>
    {nextLabel && <p className="internal-retry__next">{nextLabel}</p>}
  </div>;
}
