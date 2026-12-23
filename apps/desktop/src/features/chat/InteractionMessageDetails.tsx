import { usePopupContainer } from "../../components/ui/PopupContainer";
import { useId } from "react";
import { Tooltip } from "@base-ui/react/tooltip";
import type { Locale } from "../../i18n/locales";
import type { SessionEvent } from "../../types/session";
import { responseAnchor } from "./interactionTimeline";
import { AssistantLongText } from "./AssistantLongContent";
import "./interactionMessageDetails.scss";

export function InteractionMessageDetails({ event, kind, locale, sessionId }: { event: SessionEvent; kind: "result" | "continuation"; locale: Locale; sessionId?: string | undefined }) {
  const popup = usePopupContainer();
  const panelId = useId();
  const titleId = `${panelId}-title`;
  const original = kind === "result";
  const anchor = original ? responseAnchor(event) : null;
  const zh = locale === "zh-CN";
  const label = original ? (zh ? "原交互结果详情" : "Original interaction result details") : (zh ? "接续输入详情" : "Continuation input details");
  const frame = original ? undefined : event.parts.find(part => part.kind === "text" && part.id === `${event.eventId}:continuation`);
  const bodyTitle = original ? (zh ? "原交互结果正文" : "Original interaction result body")
    : frame ? (zh ? "实际接续消息正文" : "Actual continuation message body")
    : (zh ? "登记的接续正文" : "Recorded continuation body");
  const body = frame?.text ?? (event.parts.map(part => part.text).join("\n") || event.content);
  const bodyRange = frame?.displayRanges?.text ?? (!original && event.parts.length === 0 ? event.contentRange : undefined);
  const contextRange = frame?.displayRanges?.arguments;
  const context = frame?.argumentsTruncated ? null : frame?.arguments;
  return <Tooltip.Root key={event.eventId}>
    <Tooltip.Trigger delay={250} render={<span className="interaction-message-details__trigger" role="group" tabIndex={0} />}
      aria-label={label} aria-details={panelId}>
      {original ? label : (zh ? "接续输入" : "Continuation input")}
    </Tooltip.Trigger>
    <Tooltip.Portal {...popup}>
      <Tooltip.Positioner className="interaction-message-details__positioner" side="top" align="end" sideOffset={7}
        positionMethod="fixed" collisionAvoidance={{ side: "flip", align: "shift", fallbackAxisSide: "none" }} collisionPadding={8}>
        <Tooltip.Popup id={panelId} role="tooltip" className="interaction-message-details" aria-labelledby={titleId}>
          <p id={titleId} className="interaction-message-details__title">{bodyTitle}</p>
          {bodyRange ? <AssistantLongText sessionId={sessionId} range={bodyRange} prefix={body} generating={false} locale={locale} formatMarkdown={false} />
            : <pre className="interaction-message-details__body">{body}</pre>}
          <p className="interaction-message-details__title">{zh ? "附带上下文" : "Attached context"}</p>
          {original ? (anchor ? <dl className="interaction-message-details__source">
              <dt>{zh ? "来源消息" : "Source message"}</dt><dd>{anchor.assistantEventId}</dd>
              <dt>{zh ? "来源 Part" : "Source Part"}</dt><dd>{anchor.afterPartId}</dd>
            </dl> : <p>{zh ? "此历史结果未记录原消息和 Part 的位置。" : "The original message and Part location is unavailable for this historical result."}</p>)
            : contextRange ? <AssistantLongText sessionId={sessionId} range={contextRange} prefix={frame?.arguments ?? ""} generating={false} locale={locale} formatMarkdown={false} />
            : context === "[]" ? <p>{zh ? "此输入没有附带交互回答。" : "This input carried no interaction answers."}</p>
            : context ? <pre className="interaction-message-details__body">{context}</pre>
            : <p>{zh ? "实际投递上下文不可用。" : "The actual delivery context is unavailable."}</p>}
        </Tooltip.Popup>
      </Tooltip.Positioner>
    </Tooltip.Portal>
  </Tooltip.Root>;
}
