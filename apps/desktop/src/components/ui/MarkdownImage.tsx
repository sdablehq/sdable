import { useEffect, useRef, useState, type ComponentPropsWithoutRef } from "react";
import { useLocale } from "../../i18n";
import { scheduleAutoRead } from "../../lib/autoReadScheduler";
import { invoke } from "../../lib/desktopInvoke";
import { externalWebUrl } from "../../lib/externalUrl";
import { imagePath } from "../../lib/markdownImagePath";
import type { ChatRenderCache } from "./chatRenderCache";
import { useMarkdownReferenceSource, useSessionImageCache } from "./markdownReferenceSource";
import { ZoomableImage } from "./ImageView";
import "./MarkdownImage.scss";

type Preview = { blob: Blob; readAt: number };

// A session shares the bounded byte cache, but each mounted image owns its URL.
async function readImage(cache: ChatRenderCache | null, sessionId: string, target: string, retry: boolean) {
  const key = JSON.stringify(["chat-image", sessionId, target]);
  const cached = cache?.get<Preview>(key);
  if (!retry && cached && Date.now() - cached.readAt < 30_000) return cached.blob;

  const blob = await scheduleAutoRead(key, async () => {
    const bytes = await invoke<ArrayBuffer>("read_chat_image", { sessionId, target }, { reportFailure: false });
    // Native IPC carries raw bytes. The host has already validated the raster format.
    const data = new Uint8Array(bytes);
    const type = data[0] === 0x89 ? "image/png" : data[0] === 0xff ? "image/jpeg"
      : data[0] === 0x47 ? "image/gif" : "image/webp";
    return new Blob([data], { type });
  });
  cache?.set(key, { blob, readAt: Date.now() }, blob.size + key.length * 2);
  return blob;
}

export function MarkdownImage({ src, alt, title }: ComponentPropsWithoutRef<"img">) {
  const source = useMarkdownReferenceSource();
  const sessionId = source?.kind === "session" ? source.sessionId : null;
  const { t } = useLocale();
  const remote = externalWebUrl(src)?.href;
  const target = !remote && src ? imagePath(src) : null;
  const label = alt?.trim() || target?.split("/").at(-1) || t.agentContentImage;
  if (!remote && (!sessionId || !target)) {
    return <span className="markdown-image__failure">{label} · {t.agentContentImageUnavailable}</span>;
  }
  return <ImagePreview key={JSON.stringify([sessionId, src])} sessionId={sessionId}
    target={target} remote={remote} label={label} title={title} />;
}

function ImagePreview({ sessionId, target, remote, label, title }: {
  sessionId: string | null;
  target: string | null;
  remote: string | undefined;
  label: string;
  title: string | undefined;
}) {
  const { locale, t } = useLocale();
  const cache = useSessionImageCache();
  const container = useRef<HTMLSpanElement>(null);
  const [attempt, setAttempt] = useState(0);
  const [failed, setFailed] = useState(false);
  const [local, setLocal] = useState<string>();
  useEffect(() => {
    const element = container.current;
    if (!element || !sessionId || !target || failed) return;
    let disposed = false;
    let url: string | undefined;
    const observer = new IntersectionObserver(entries => {
      if (disposed || !entries.some(entry => entry.isIntersecting)) return;
      observer.disconnect();
      void readImage(cache, sessionId, target, attempt > 0).then(blob => {
        if (disposed) return;
        url = URL.createObjectURL(blob);
        setLocal(url);
      }).catch(() => {
        if (!disposed) setFailed(true);
      });
    }, { rootMargin: "240px" });
    observer.observe(element);
    return () => {
      disposed = true;
      observer.disconnect();
      if (url) URL.revokeObjectURL(url);
    };
  }, [sessionId, target, cache, attempt, failed]);

  const src = remote ?? local;
  return <span ref={container} className="markdown-image" title={title}>
    {failed ? <span className="markdown-image__failure">
      <span role="status">{label} · {t.agentContentImageUnavailable}</span>
      <button type="button" onClick={() => {
        setLocal(undefined);
        setFailed(false);
        setAttempt(n => n + 1);
      }}>{locale === "zh-CN" ? "重试图片" : "Retry image"}</button>
    </span> : src
      ? <ZoomableImage key={attempt} src={src} alt={label} locale={locale} inline onError={() => setFailed(true)} />
      : <span className="markdown-image__placeholder" aria-busy="true">{label}</span>}
  </span>;
}
