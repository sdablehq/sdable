import { useEffect, useRef, useState } from "react";
import { ActionButton } from "./ActionButton";
import { ErrorProjection } from "./ErrorProjection";
import type { Locale } from "../../i18n/locales";
import "./ImageView.scss";

export function ImageView({ src, alt, locale }: { src: string; alt: string; locale: Locale }) {
  const zh = locale === "zh-CN";
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [zoomed, setZoomed] = useState(false);
  const expandButton = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  useEffect(() => { setFailed(false); setAttempt(0); setZoomed(false); }, [src]);
  useEffect(() => {
    if (!zoomed) return;
    closeButton.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") { event.preventDefault(); closeButton.current?.focus(); }
      if (event.key === "Escape") { event.preventDefault(); setZoomed(false); expandButton.current?.focus(); }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [zoomed]);
  const closeZoom = () => { setZoomed(false); expandButton.current?.focus(); };
  if (failed) return <div className="image-view image-view--failed">
    <ErrorProjection error={zh ? "无法显示图片" : "Unable to display image"} locale={locale} compact />
    <ActionButton purpose="assist" onClick={() => { setFailed(false); setAttempt(value => value + 1); }}>{zh ? "重试图片" : "Retry image"}</ActionButton>
  </div>;
  return <div className="image-view">
    <button ref={expandButton} type="button" className="image-view__button" onClick={() => setZoomed(true)} aria-label={zh ? "放大证明图片" : "Expand evidence image"}>
      <img key={attempt} className="image-view__image" src={src} alt={alt} onError={() => setFailed(true)} />
      <span className="image-view__marker" aria-hidden="true">↗</span>
    </button>
    {zoomed && <div className="image-view__zoom" role="dialog" aria-modal="true" aria-label={zh ? "放大的证明图片" : "Expanded evidence image"} onClick={(event) => { if (event.target === event.currentTarget) closeZoom(); }}>
      <button ref={closeButton} type="button" className="image-view__zoom-close" onClick={closeZoom} aria-label={zh ? "关闭放大图片" : "Close expanded image"}>×</button>
      <img src={src} alt={alt} onError={() => { setFailed(true); setZoomed(false); }} />
    </div>}
  </div>;
}
