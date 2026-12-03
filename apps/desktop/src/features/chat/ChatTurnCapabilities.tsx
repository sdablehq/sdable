import { PreviewCaptureSource } from "../../components/preview/PreviewCaptureSource";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError, isNotAdmitted, type ApplicationCommandError } from "../../lib/errors";
import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { readPreviewCapture } from "../../lib/desktop";
import type { Locale } from "../../i18n/locales";
import { capabilityViews } from "../../i18n/capabilityViews";
import type { ChatReadyBasis } from "../../lib/changeOperationReads";
import type { AgentTurn } from "../../types/session";
import { capturesForTurn, chatOutcome, type ChatChange } from "./chatCapabilityPresentation";
import { SdableCapabilityCard } from "./SdableCapabilityCard";
import type { RegisteredPreviewCapture } from "../../types/runtime";

function CaptureCard({ item, locale, readImage }: { item: ReturnType<typeof capturesForTurn>[number]; locale: Locale; readImage: typeof readPreviewCapture }) {
  const { capture } = item;
  const key = `${item.projectId}/${item.attemptId}/${capture.id}`;
  const [image, setImage] = useState<{ key: string; url?: string; error?: ApplicationCommandError }>();
  useEffect(() => {
    let active = true;
    void readImage(item.projectId, item.attemptId, capture.id)
      .then(url => { if (active) setImage({ key, url }); })
      .catch(error => { if (active) setImage(previous => ({ ...(isNotAdmitted(error) && previous?.key === key ? previous : {}), key, error: toAppResponseError(error, capabilityViews[locale].unavailable) })); });
    return () => { active = false; };
  }, [key, item.projectId, item.attemptId, capture.id, readImage, locale]);
  const current = image?.key === key ? image : undefined;
  const t = capabilityViews[locale];
  return <SdableCapabilityCard title={t.capture} className="chat-capture">
    <div className="chat-capability-body">
      {capture.evidenceRationale && <p>{capture.evidenceRationale}</p>}
      {current?.url ? <img src={current.url} alt={capture.evidenceRationale || t.observation} />
        : current?.error ? <ErrorProjection error={current.error} title={t.unavailable} compact />
          : <p role="status">{t.loading}</p>}
      {!!capture.requirementKeys?.length && <ul className="chat-capture__requirements">{capture.requirementKeys.map(key => <li key={key}><code>{key}</code></li>)}</ul>}
      <PreviewCaptureSource serviceId={item.sourceServiceId} bundle={item.sourceBundle ?? null} locale={locale} />
      <small>{t.boundary}</small>
    </div>
  </SdableCapabilityCard>;
}

export function ChatTurnCapabilities({ turn, sessionId, change, readyBasis, captures, locale, onOpen, readImage = readPreviewCapture }: {
  turn?: AgentTurn | undefined; sessionId?: string | undefined; change: ChatChange | null;
  readyBasis?: ChatReadyBasis | null | undefined; captures: RegisteredPreviewCapture[];
  locale: Locale; onOpen: (change: ChatChange) => void; readImage?: typeof readPreviewCapture;
}) {
  if (!turn || !change || turn.sessionId !== sessionId) return null;
  const outcome = chatOutcome(turn, change, readyBasis);
  const t = capabilityViews[locale];
  return <>
    {capturesForTurn(turn, change, captures).map(item => <CaptureCard key={`${item.attemptId}/${item.capture.id}`} item={item} locale={locale} readImage={readImage} />)}
    {outcome && <SdableCapabilityCard title={t.executionResult} status={t.ready} className="chat-outcome" data-status={outcome.kind}
      actions={<ActionButton purpose="assist" onClick={() => onOpen(change)}>{t.review}</ActionButton>}>
      <div className="chat-capability-body"><strong>{change.title}</strong></div>
    </SdableCapabilityCard>}
  </>;
}
