import { MarkdownWorkLink, workDestination } from "./markdownWorkLink";
import { useContext, useId, useRef, useState, type ComponentPropsWithoutRef, type MouseEvent } from "react";
import { externalWebUrl, openExternalUrl } from "../../lib/externalUrl";
import { canOpenLocalDocument, openLocalDocument, type LocalDocumentSource } from "../../lib/localDocument";
import { useMarkdownReferenceSource } from "./markdownReferenceSource";
import { useLocale } from "../../i18n";
import { copyText } from "../../lib/clipboard";
import type { Translation } from "../../i18n/locales";
import type { ExtraProps } from "react-markdown";
import { CopyIcon, SpecIcon } from "./icons";
import "./MarkdownLink.scss";

type Props = ComponentPropsWithoutRef<"a"> & ExtraProps;

function containsImage(node: ExtraProps["node"]): boolean {
  return !!node && (node.tagName === "img" || node.children.some(child => child.type === "element" && containsImage(child)));
}

type FileReference = { label: string; path: string; position: string; absolute: boolean };

const scheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;
const fileName = /\.[A-Za-z][A-Za-z0-9]*$/;
const position = /^(.*?)(?::(\d+)(?::(\d+))?)?$/;

function decodePath(value: string): string {
  try { return decodeURIComponent(value); }
  catch { return value; }
}

function localFileReference(href?: string): FileReference | null {
  if (!href) return null;
  if (href.startsWith("//")) return null;
  if (href.includes("#") || href.includes("?") || href.includes("\\")) return null;
  if (scheme.test(href)) return null;
  const match = position.exec(href);
  if (!match) return null;
  const path = decodePath(match[1] ?? "");
  const segments = path.split("/").filter(Boolean);
  const name = segments.at(-1) ?? "";
  const absolute = path.startsWith("/");
  const explicit = absolute || path.startsWith("./") || path.startsWith("../");
  if (!name || (!explicit && !fileName.test(name))) return null;
  const line = match[2];
  const column = match[3];
  const suffix = line ? `:${line}${column ? `:${column}` : ""}` : "";
  return { label: `${name}${suffix}`, path, position: suffix, absolute };
}

function textExpressesLocation(text: string, target: string, label: string) {
  if (/\s/.test(text)) return false;
  if (text === target || text === target.replace(/^\.\//, "")) return true;
  if (text === label) return true;
  return text.endsWith(`/${label}`);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function failureReason(error: unknown, t: Translation): string | null {
  if (!isRecord(error) || !isRecord(error.data) || !isRecord(error.data.context)) return null;
  const reason = error.data.context.reason;
  switch (reason) {
    case "missing": return t.markdownOpenFailureMissing;
    case "unreadable": return t.markdownOpenFailureUnreadable;
    case "directory": return t.markdownOpenFailureDirectory;
    case "unsupported": return t.markdownOpenFailureUnsupported;
    case "sourceUnavailable": return t.markdownOpenFailureSourceUnavailable;
    case "launchFailed": return t.markdownOpenFailureLaunch;
    default: return null;
  }
}

export function MarkdownLink({ href, children, title, node }: Props) {
  const { t } = useLocale();
  const url = externalWebUrl(href);
  const referenceSource = useMarkdownReferenceSource();
  const busy = useRef(false);
  const [failure, setFailure] = useState<unknown>(null);
  const [copied, setCopied] = useState(false);
  const targetId = useId();
  const WorkLink = useContext(MarkdownWorkLink);
  if (href && workDestination.test(href)) return <WorkLink href={href}>{children}</WorkLink>;
  if (!url) {
    const file = localFileReference(href);
    if (!file) return <span title={href}>{children}</span>;
    const reference = file;
    const target = `${file.path}${file.position}`;
    const text = typeof children === "string" ? children.trim() : null;
    const merged = text !== null && textExpressesLocation(text, target, file.label);
    const openable = canOpenLocalDocument(file.path, referenceSource);
    const source: LocalDocumentSource | undefined = file.absolute ? undefined : referenceSource ?? undefined;
    async function activate() {
      if (busy.current) return;
      busy.current = true;
      setFailure(null);
      try { await openLocalDocument(reference.path, source); }
      catch (error) { setFailure(error); }
      finally { busy.current = false; }
    }
    async function copyPath() {
      try {
        await copyText(reference.path);
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1500);
      } catch { }
    }
    const copyLabel = copied ? t.markdownCopied : t.markdownCopyPath;
    const summary = failureReason(failure, t) ?? t.markdownOpenFailureFallback;
    return <span className="markdown-reference">
      {!merged && <>{children} </>}
      <span className="markdown-reference__file" title={title ? `${title} · ${target}` : target}>
        {openable
          ? <button type="button" className="markdown-reference__file-open" onClick={() => void activate()} aria-label={t.markdownOpenFile(file.label)} aria-describedby={targetId} title={target}>
              <SpecIcon size={13} aria-hidden="true" />
              <span className="markdown-reference__file-label">{file.label}</span>
            </button>
          : <>
              <SpecIcon size={13} aria-hidden="true" />
              <span className="markdown-reference__file-label">{file.label}</span>
            </>}
        <span id={targetId} className="sr-only">{target}</span>
        <button type="button" className="markdown-reference__file-copy" onClick={() => void copyPath()} aria-label={copyLabel} title={copyLabel}>
          <CopyIcon size={13} aria-hidden="true" />
        </button>
      </span>
      {failure !== null && <span className="markdown-reference__failure" role="alert">
        <span>{t.markdownOpenFailed(summary)}</span>
        {openable && <button type="button" className="markdown-reference__retry" onClick={() => void activate()}>{t.markdownRetryOpen}</button>}
      </span>}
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
  // Keep preview and retry buttons outside the external navigation target.
  const preview = referenceSource?.kind === "session" && containsImage(node);
  return <span className="markdown-reference">
    {preview && children}
    <a href={url.href} target="_blank" rel="noopener noreferrer" title={title ? `${title} · ${url.href}` : url.href} onClick={event => void activate(event)} onAuxClick={event => void activate(event)}>
      {!preview && <span>{bare ? `${url.hostname}${url.pathname === "/" ? "" : url.pathname}` : children}</span>}
      {!bare && <small className="markdown-reference__domain">{url.hostname}</small>}
      <span className="markdown-reference__external" aria-hidden="true">↗</span>
    </a>
  </span>;
}
