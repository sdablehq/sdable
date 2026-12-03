import { useRef, type ComponentPropsWithoutRef, type MouseEvent } from "react";
import { externalWebUrl, openExternalUrl } from "../../lib/externalUrl";
import "./MarkdownLink.scss";

type Props = ComponentPropsWithoutRef<"a">;

type FileReference = { label: string };

const scheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;
const fileName = /\.[A-Za-z][A-Za-z0-9]*$/;
const position = /^(.*?)(?::(\d+)(?::(\d+))?)?$/;

function localFileReference(href?: string): FileReference | null {
  if (!href) return null;
  if (href.startsWith("//")) return null;
  if (href.includes("#") || href.includes("?") || href.includes("\\")) return null;
  if (scheme.test(href)) return null;
  const match = position.exec(href);
  if (!match) return null;
  const path = match[1] ?? "";
  const segments = path.split("/").filter(Boolean);
  const name = segments.at(-1) ?? "";
  const explicit = path.startsWith("/") || path.startsWith("./") || path.startsWith("../");
  if (!name || (!explicit && !fileName.test(name))) return null;
  const line = match[2];
  const column = match[3];
  const suffix = line ? `:${line}${column ? `:${column}` : ""}` : "";
  return { label: `${name}${suffix}` };
}

function textExpressesLocation(text: string, href: string, label: string) {
  if (/\s/.test(text)) return false;
  if (text === href || text === href.replace(/^\.\//, "")) return true;
  if (text === label) return true;
  return text.endsWith(`/${label}`);
}

export function MarkdownLink({ href, children, title }: Props) {
  const url = externalWebUrl(href);
  const busy = useRef(false);
  if (!url) {
    const file = localFileReference(href);
    if (!file) return <span title={href}>{children}</span>;
    const text = typeof children === "string" ? children.trim() : null;
    const merged = text !== null && textExpressesLocation(text, href ?? "", file.label);
    return <span className="markdown-reference">
      {!merged && <>{children} </>}
      <span className="markdown-reference__file" title={title ? `${title} · ${href}` : href}>
        <span className="markdown-reference__file-label">{file.label}</span>
        <span className="sr-only">{` ${href}`}</span>
      </span>
    </span>;
  }
  async function activate(event: MouseEvent<HTMLAnchorElement>) {
    event.preventDefault();
    if (event.type === "auxclick" && event.button !== 1) return;
    if (busy.current || !url) return;
    busy.current = true;
    try { await openExternalUrl(url); }
    catch {  }
    finally { busy.current = false; }
  }
  const bare = typeof children === "string" && (children === href || children === url.href);
  return <span className="markdown-reference">
    <a href={url.href} target="_blank" rel="noopener noreferrer" title={title ? `${title} · ${url.href}` : url.href} onClick={event => void activate(event)} onAuxClick={event => void activate(event)}>
      <span>{bare ? `${url.hostname}${url.pathname === "/" ? "" : url.pathname}` : children}</span>
      {!bare && <small className="markdown-reference__domain">{url.hostname}</small>}
      <span className="markdown-reference__external" aria-hidden="true">↗</span>
    </a>
  </span>;
}
