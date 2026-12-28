import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ActionButton } from "./ActionButton";
import { ErrorProjection } from "./ErrorProjection";
import type { Locale } from "../../i18n/locales";
import "./ImageView.scss";

export function ImageView({ src, alt, locale }: { src: string; alt: string; locale: Locale }) {
  const zh = locale === "zh-CN";
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => { setFailed(false); setAttempt(0); }, [src]);
  if (failed) return <div className="image-view image-view--failed">
    <ErrorProjection error={zh ? "无法显示图片" : "Unable to display image"} locale={locale} compact />
    <ActionButton purpose="assist" onClick={() => { setFailed(false); setAttempt(value => value + 1); }}>{zh ? "重试图片" : "Retry image"}</ActionButton>
  </div>;
  return <div className="image-view">
    <ZoomableImage key={attempt} src={src} alt={alt} locale={locale} onError={() => setFailed(true)} />
  </div>;
}

export function ZoomableImage({ src, alt, locale, onError, inline = false }: {
  src: string;
  alt: string;
  locale: Locale;
  onError: () => void;
  inline?: boolean;
}) {
  const zh = locale === "zh-CN";
  const [zoomed, setZoomed] = useState(false);
  const expandButton = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  useEffect(() => { setZoomed(false); }, [src]);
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
  const label = inline ? (zh ? `放大图片 ${alt}` : `Expand image ${alt}`) : (zh ? "放大证明图片" : "Expand evidence image");
  const overlay = zoomed && <div className="image-view__zoom" role="dialog" aria-modal="true"
    aria-label={inline ? alt : (zh ? "放大的证明图片" : "Expanded evidence image")}
    onClick={event => { if (event.target === event.currentTarget) closeZoom(); }}>
    <button ref={closeButton} type="button" className="image-view__zoom-close" onClick={closeZoom}
      aria-label={zh ? "关闭放大图片" : "Close expanded image"}>×</button>
    <img src={src} alt={alt} onError={onError} />
  </div>;
  return <>
    <button ref={expandButton} type="button" className="image-view__button" onClick={() => setZoomed(true)} aria-label={label}>
      <img className="image-view__image" src={src} alt={alt} loading={inline ? "lazy" : "eager"} onError={onError} />
      <span className="image-view__marker" aria-hidden="true">↗</span>
    </button>
    {inline && overlay ? createPortal(overlay, document.body) : overlay}
  </>;
}
