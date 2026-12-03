import { useEffect, useMemo, useRef } from "react";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { useTextRangeSource } from "./textRangeSource";
import type { AgentContentRangeRef } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { contentReadIdentity, useAutoRead } from "./autoRead";
import { useInputImageSources } from "./inputImageSources";
import { orderedInputImages } from "../projects/history/inputPreviewHandoff";
import { UserMessageImage } from "./InputImages";
import "./assistantLongContent.scss";

const EARLIER_PARTS_PAGE_BUDGET = 6;

function unavailable(locale: Locale) {
  return locale === "zh-CN" ? "当前会话不可用，无法读取完整内容" : "The full content is unavailable for this conversation";
}

export function AssistantLongText({ sessionId, range, prefix, generating, locale, formatMarkdown = true, transformText, preview, onComplete }: {
  sessionId: string | undefined;
  range: AgentContentRangeRef;
  prefix: string;
  generating: boolean;
  locale: Locale;
  preview?: string | undefined;
  onComplete?: ((text: string) => void) | undefined;
  formatMarkdown?: boolean;
  transformText?: ((text: string, pending: boolean) => string) | undefined;
}) {
  const zh = locale === "zh-CN";
  const identity = contentReadIdentity(sessionId, range);
  const source = useTextRangeSource(sessionId, range, prefix, locale);
  const complete = source.offset === null;
  useEffect(() => {
    if (complete) onComplete?.(source.text);
  }, [complete, source.text, onComplete]);
  const auto = useAutoRead({ identity, enabled: Boolean(sessionId) && (!generating || Boolean(range.selection)) && !complete, read: source.read });
  const loaded = range.selection ? source.text.slice(range.selection.startUtf16, range.selection.endUtf16) : source.text;
  const visibleText = !complete && preview !== undefined ? preview : transformText ? transformText(loaded, generating || !complete) : loaded;
  const loadedBytes = range.totalBytes - (source.offset ?? range.totalBytes);

  return <div ref={auto.ref} className="assistant-long-content" data-total-bytes={range.totalBytes} data-auto-read="true">
    {formatMarkdown
      ? <MarkdownView content={visibleText} className="assistant-markdown" generating={generating || !complete} />
      : <pre className="assistant-long-content__prefix">{visibleText}</pre>}
    {!complete && <div className="assistant-long-content__notice" role="status">
      {generating
        ? (zh ? `内容仍在生成，显示 ${loadedBytes.toLocaleString(locale)} / ${range.totalBytes.toLocaleString(locale)} 字节的有界预览`
          : `Still generating. Showing ${loadedBytes.toLocaleString(locale)} of ${range.totalBytes.toLocaleString(locale)} bytes`)
        : (zh ? `正在自动读取完整内容 ${loadedBytes.toLocaleString(locale)} / ${range.totalBytes.toLocaleString(locale)} 字节`
          : `Loading the full content (${loadedBytes.toLocaleString(locale)} of ${range.totalBytes.toLocaleString(locale)} bytes).`)}
    </div>}
    {!sessionId && <div className="assistant-long-content__notice" role="status">{unavailable(locale)}</div>}
    {range.upstreamTruncated && <div className="assistant-long-content__notice" role="status">{zh
      ? "Provider 已截断该内容，完整值不可用"
      : "The Provider truncated this content; the full value is unavailable"}</div>}
    {!complete && auto.error && <div className="assistant-long-content__error" role="alert">{auto.error}</div>}
  </div>;
}

export function UnloadedImages({ sessionId, ranges, locale, inline = [], preview, onComplete }: {
  sessionId: string | undefined;
  ranges: AgentContentRangeRef[];
  inline?: readonly string[] | undefined;
  preview?: readonly string[] | undefined;
  onComplete?: ((images: string[]) => void) | undefined;
  locale: Locale;
}) {
  const zh = locale === "zh-CN";
  const { loaded, auto } = useInputImageSources({ sessionId, ranges });
  const ordered = useMemo(() => loaded && orderedInputImages(inline, ranges, ranges.map(range => loaded.get(range.index ?? 0))), [loaded, inline, ranges]);
  const orderedKey = ordered?.join("\u0000");
  useEffect(() => {
    if (!ordered?.length) return;
    let live = true;
    void (async () => {
      if (preview) await Promise.all(ordered.map(src => {
        const image = new Image();
        image.src = src;
        return image.decode();
      }));
      if (live) onComplete?.(ordered);
    })().catch(() => undefined);
    return () => { live = false; };
  }, [orderedKey]);
  const name = zh ? "输入图片" : "Input image";
  if (ordered) return <div ref={auto.ref} className="assistant-long-content__images">{ordered.map((source, index) => <UserMessageImage key={index} source={source} name={name} />)}</div>;
  return <div ref={auto.ref} className="assistant-long-content" role="status" data-auto-read="true">
    {orderedInputImages(inline, ranges, ranges.map(range => preview?.[range.index ?? 0])).map((src, i) => <UserMessageImage key={i} source={src} name={name} />)}
    <div className="assistant-long-content__notice">{zh
      ? `正在自动读取 ${ranges.length.toLocaleString(locale)} 张图片`
      : `Reading ${ranges.length.toLocaleString(locale)} images automatically`}</div>
    {!sessionId && <div className="assistant-long-content__notice">{unavailable(locale)}</div>}
    {auto.error && <div className="assistant-long-content__error" role="alert">{auto.error}</div>}
  </div>;
}

export function EarlierPartsAuto({ sessionId, eventId, count, total, locale, onLoad }: {
  sessionId: string | undefined;
  eventId: string;
  count: number;
  total?: number | undefined;
  locale: Locale;
  onLoad: (eventId: string) => Promise<boolean>;
}) {
  const zh = locale === "zh-CN";
  const budgetRef = useRef(0);
  const onLoadRef = useRef(onLoad);
  onLoadRef.current = onLoad;
  const read = async (): Promise<boolean> => {
    if (budgetRef.current >= EARLIER_PARTS_PAGE_BUDGET) return false;
    const progressed = await onLoadRef.current(eventId);
    budgetRef.current += 1;
    return progressed;
  };
  const auto = useAutoRead({
    identity: JSON.stringify(["earlier-parts", sessionId ?? "", eventId]),
    enabled: count > 0,
    read,
    onNaturalTrigger: () => { budgetRef.current = 0; },
  });
  if (count <= 0) return null;
  return <div ref={auto.ref} className="assistant-earlier-parts" role="status" data-auto-read="true">
    <span>{zh ? `较早的 ${count.toLocaleString(locale)} 个活动尚未加载` : `${count.toLocaleString(locale)} earlier activities are not loaded`}</span>
    {total !== undefined && <span className="assistant-earlier-parts__total">{zh
      ? `（共 ${total.toLocaleString(locale)} 个）` : ` (${total.toLocaleString(locale)} total)`}</span>}
    {auto.loading && <span className="assistant-earlier-parts__loading">{zh ? "正在自动读取…" : "Reading automatically…"}</span>}
    {auto.error && <span className="assistant-earlier-parts__error" role="alert">{auto.error}</span>}
  </div>;
}
