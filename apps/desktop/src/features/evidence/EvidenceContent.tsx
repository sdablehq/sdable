import { useEffect, useRef, useState } from "react";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { EvidenceKind, EvidenceOrigin } from "../../types/evidence";
import type { Locale } from "../../i18n/locales";
import { evidenceOriginLabel } from "./evidenceReading";
import "./EvidenceContent.scss";

export function EvidenceContent({ kind, content, locale, summary, origin }: {
  kind: EvidenceKind; content: string; locale: Locale;
  summary?: string | null; origin?: EvidenceOrigin | undefined;
}) {
  const zh = locale === "zh-CN";
  const [source, setSource] = useState(false);
  const [imageFailed, setImageFailed] = useState(false);
  const [imageRetry, setImageRetry] = useState(0);
  const [zoomedFor, setZoomedFor] = useState<{ kind: EvidenceKind; content: string } | null>(null);
  const zoomed = zoomedFor?.kind === kind && zoomedFor.content === content;
  const expandButton = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  useEffect(() => { setSource(false); setImageFailed(false); setImageRetry(0); setZoomedFor(null); }, [kind, content]);
  useEffect(() => {
    if (!zoomed) return;
    closeButton.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") { event.preventDefault(); closeButton.current?.focus(); }
      if (event.key === "Escape") { event.preventDefault(); setZoomedFor(null); expandButton.current?.focus(); }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [zoomed]);
  const closeZoom = () => { setZoomedFor(null); expandButton.current?.focus(); };
  if (!content) return <p className="evidence-content__empty">{zh ? "材料内容为空" : "Evidence is empty"}</p>;
  if (kind === "image") return <div className="evidence-content evidence-content--image">
    {imageFailed ? <ErrorProjection error={zh ? "无法显示图片" : "Unable to display image"} locale={locale} compact /> : <button ref={expandButton} type="button" className="evidence-content__image-button" onClick={() => setZoomedFor({ kind, content })} aria-label={zh ? "放大证明图片" : "Expand evidence image"}>
      <img key={imageRetry} className="evidence-content__image" src={content} alt={summary ?? (zh ? "证明图片" : "Evidence image")} onError={() => setImageFailed(true)} /><span aria-hidden="true">↗</span>
    </button>}
    {imageFailed && <ActionButton purpose="assist" onClick={() => { setImageFailed(false); setImageRetry(value => value + 1); }}>{zh ? "重试图片" : "Retry image"}</ActionButton>}
    {zoomed && !imageFailed && <div className="evidence-content__zoom" role="dialog" aria-modal="true" aria-label={zh ? "放大的证明图片" : "Expanded evidence image"} onClick={(event) => { if (event.target === event.currentTarget) closeZoom(); }}>
      <button ref={closeButton} type="button" className="evidence-content__zoom-close" onClick={closeZoom} aria-label={zh ? "关闭放大图片" : "Close expanded image"}>×</button>
      <img src={content} alt={summary ?? (zh ? "证明图片" : "Evidence image")} onError={() => { setImageFailed(true); setZoomedFor(null); }} />
    </div>}
  </div>;
  return <div className={`evidence-content evidence-content--${kind}`}>
    {origin && <p className="evidence-content__origin">{evidenceOriginLabel(origin, locale)}</p>}
    <div className="evidence-content__controls"><span>{source ? (zh ? "原始内容" : "Source") : (zh ? "完整内容" : "Full content")}</span>
      {kind === "text" && <ActionButton purpose="assist" onClick={() => setSource(value => !value)}>{source ? (zh ? "阅读视图" : "Reading view") : (zh ? "原始内容" : "Source")}</ActionButton>}
    </div>
    {source || kind !== "text" ? <pre className="evidence-content__code"><code>{content}</code></pre> : <MarkdownView className="evidence-content__markdown" content={content} />}
  </div>;
}
