import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Locale } from "../../i18n/locales";
import type { AgentContentRangeRef, SessionMessagePartStatus } from "../../types/session";
import { AssistantLongText } from "./AssistantLongContent";

export function AssistantReasoning({ text, range, generating, locale, sessionId, activityKind, status }: {
  text: string;
  range: AgentContentRangeRef | undefined;
  generating: boolean;
  locale: Locale;
  sessionId: string | undefined;
  activityKind: string | null | undefined;
  status: SessionMessagePartStatus | undefined;
}) {
  if (!text.trim() && !range) return null;
  return <div className="assistant-reasoning" data-reasoning="true"
    data-activity-kind={activityKind ?? undefined} data-status={status}>
    {range ? <AssistantLongText sessionId={sessionId} range={range} prefix={text} generating={generating} locale={locale} />
      : <MarkdownView content={text} className="assistant-markdown" generating={generating} />}
  </div>;
}
