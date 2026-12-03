import { ActionButton } from "../../components/ui/ActionButton";
import { useEffect, useRef, useState } from "react";
import { PreviewCaptureSource } from "../../components/preview/PreviewCaptureSource";
import type { RegisteredPreviewCapture } from "../../types/runtime";
import type { Translation, Locale } from "../../i18n/locales";
import { IconButton } from "../../components/ui/IconButton";
import { DeleteIcon } from "../../components/ui/icons";
import { readPreviewCapture } from "../../lib/desktop";
import { useContentRead } from "../../state/project/useContentRead";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useProjectData } from "../../state/project/useProjectStore";

export function PreviewCaptureCard({ registered, t, locale = "en-US", onDelete }: {
  registered: RegisteredPreviewCapture; t: Translation; locale?: Locale; onDelete: () => void;
}) {
  const { capture, sourceServiceId, sourceBundle } = registered;
  const [visible, setVisible] = useState(false);
  const identity = JSON.stringify([registered.projectId, registered.attemptId, capture.id, capture.filePath, capture.createdAtMs]);
  const read = useContentRead(registered.projectId, "captures", identity, identity,
    () => readPreviewCapture(registered.projectId, registered.attemptId, capture.id), visible);
  const image = read.value;
  const deletion = useProjectData(registered.projectId, data => data.operations.tasks[`deleteCapture:${registered.attemptId}:${capture.id}`]);
  const element = useRef<HTMLElement>(null);
  useEffect(() => {
    if (visible || !element.current) return;
    const observer = new IntersectionObserver((entries) => { if (entries.some((entry) => entry.isIntersecting)) { observer.disconnect(); setVisible(true); } });
    observer.observe(element.current);
    return () => observer.disconnect();
  }, [identity, visible]);
  const state = capture.webviewWindowState;
  return <article ref={element} onMouseEnter={() => setVisible(true)}>
    {image ? <img src={image} alt={capture.route} /> : <div>{t.loading}</div>}
    {read.error !== null && <ErrorProjection error={read.error} locale={locale} />}
    {deletion?.error != null && <ErrorProjection error={deletion.error} locale={locale} />}
    <footer><span><strong>{capture.route}</strong><small>{new Date(capture.createdAtMs).toLocaleString(locale)}</small><code>{capture.id}</code><PreviewCaptureSource serviceId={sourceServiceId} bundle={sourceBundle ?? null} locale={locale} /><small>{capture.requirementKeys.length ? capture.requirementKeys.join(" · ") : (locale === "zh-CN" ? "未关联要求" : "No requirement linked")} · {locale === "zh-CN" ? "截图不等同于 Evidence" : "Capture ≠ Evidence"}</small>
      {read.error !== null && <ActionButton purpose="assist" type="button" onClick={read.retry}>{locale === "zh-CN" ? "重试" : "Retry"}</ActionButton>}
      {state && <small>{state.isFullscreen ? t.previewNativeFullscreen : t.previewNativeWindowed} · {new Date(state.observedAtMs).toLocaleTimeString(locale)}</small>}
      {capture.evidenceRationale && <small>{capture.evidenceRationale}</small>}
    </span><IconButton purpose="destructive" label={t.deleteCapture} disabled={deletion?.pending} onClick={onDelete}><DeleteIcon size={13} /></IconButton></footer>
  </article>;
}
