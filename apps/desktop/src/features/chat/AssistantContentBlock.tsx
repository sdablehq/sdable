import { useRef, useState, type MouseEvent } from "react";
import type { SessionContentBlock } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { locales } from "../../i18n/locales";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { externalWebUrl, openExternalUrl } from "../../lib/externalUrl";
import "./assistantContentBlock.scss";

const DISPLAYABLE_IMAGE = /^(data:image\/|blob:|https?:\/\/)/i;

function ContentImage({ source, locale }: { source: string; locale: Locale }) {
  const copy = locales[locale];
  const [failedSource, setFailedSource] = useState<string>();
  if (DISPLAYABLE_IMAGE.test(source) && failedSource !== source) {
    return <img className="input-image--message assistant-content__image" src={source}
      alt={copy.agentContentImage} onError={() => setFailedSource(source)} />;
  }
  return <span className="assistant-content__image-unavailable" role="img"
    aria-label={`${copy.agentContentImage}: ${copy.agentContentImageUnavailable}`}>
    {copy.agentContentImageUnavailable}
  </span>;
}

function ResourceLinkView({ block }: { block: Extract<SessionContentBlock, { type: "resourceLink" }> }) {
  const busy = useRef(false);
  const url = externalWebUrl(block.uri);
  const content = <>
    <strong className="assistant-content__resource-name">{block.name}</strong>
    <span className="assistant-content__resource-target">{block.uri}</span>
  </>;
  if (!url) return <div className="assistant-content assistant-content__resource-link">{content}</div>;
  const target = url;
  async function activate(event: MouseEvent<HTMLAnchorElement>) {
    event.preventDefault();
    if (event.type === "auxclick" && event.button !== 1) return;
    if (busy.current) return;
    busy.current = true;
    try { await openExternalUrl(target); }
    catch { }
    finally { busy.current = false; }
  }
  return <div className="assistant-content assistant-content__resource-link">
    <a href={target.href} target="_blank" rel="noopener noreferrer" title={block.uri}
      aria-label={`${block.name}: ${block.uri}`} onClick={event => void activate(event)}
      onAuxClick={event => void activate(event)}>
      {content}
      <span className="assistant-content__external" aria-hidden="true">↗</span>
    </a>
  </div>;
}

function ResourceView({ block, locale }: { block: Extract<SessionContentBlock, { type: "resource" }>; locale: Locale }) {
  if (block.text) return <div className="assistant-content assistant-content__resource-text">
    <MarkdownView content={block.text} />
  </div>;
  if (block.image) return <div className="assistant-content"><ContentImage source={block.image} locale={locale} /></div>;
  return <div className="assistant-content assistant-content__resource-reference">
    <span className="assistant-content__resource-target">{block.uri}</span>
    {block.mimeType && <small className="assistant-content__resource-type">{block.mimeType}</small>}
  </div>;
}

export function AssistantContentBlock({ block, locale }: { block: SessionContentBlock; locale: Locale }) {
  const copy = locales[locale];
  if (block.type === "image") return <div className="assistant-content"><ContentImage source={block.source} locale={locale} /></div>;
  if (block.type === "resourceLink") return <ResourceLinkView block={block} />;
  if (block.type === "resource") return <ResourceView block={block} locale={locale} />;
  return <div className="assistant-content assistant-content__audio" role="note">{copy.agentContentAudioUnsupported}</div>;
}
