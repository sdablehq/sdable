import { DisclosureSummary } from "../../components/ui/Disclosure";
import type { ToolDetailCopy } from "../../i18n/toolDetailCopy";
import type { Locale } from "../../i18n/locales";
import type { AgentContentRangeRef, SessionMessagePartStatus, SessionToolData } from "../../types/session";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { AssistantContentBlock } from "./AssistantContentBlock";
import { readFullValue } from "../projects/history/messageRanges";
import { useEffect, useRef, useState } from "react";
import { contentReadIdentity, useAutoRead } from "./autoRead";
import "./toolDetails.scss";

export function displayToolValue(value: unknown): string {
  if (value === undefined || value === null || value === "") return "";
  if (typeof value === "string") return value;
  try { return JSON.stringify(value, null, 2) ?? String(value); }
  catch { return String(value); }
}

function parsed(value: unknown): unknown {
  if (typeof value !== "string") return value;
  try { return JSON.parse(value); } catch { return value; }
}

function Scalar({ value }: { value: unknown }) {
  const text = value === null ? "null" : String(value);
  if (text.length > 140 || text.includes("\n")) return <details className="tool-details__text">
    <DisclosureSummary reveal="hover">{text.slice(0, 100).replace(/\s+/g, " ")}…</DisclosureSummary>
    <pre>{text}</pre>
  </details>;
  return <span className="tool-details__value">{text}</span>;
}

function ValueView({ value, copy, depth = 0 }: { value: unknown; copy: ToolDetailCopy; depth?: number }) {
  if (value === null || typeof value !== "object") return <Scalar value={value} />;
  const entries = Object.entries(value);
  if (depth >= 4) return <Scalar value={JSON.stringify(value, null, 2)} />;
  if (!entries.length) return <span>{Array.isArray(value) ? "[]" : "{}"}</span>;
  if (Array.isArray(value)) return <details className="tool-details__collection">
    <DisclosureSummary reveal="hover">{entries.length} {copy.toolDetailItems}</DisclosureSummary>
    <ol>{value.map((child, index) => <li key={index}><ValueView value={child} copy={copy} depth={depth + 1} /></li>)}</ol>
  </details>;
  return <dl className="tool-details__fields">
    {entries.slice(0, 6).map(([key, child]) => <div key={key}>
      <dt title={key}>{copy.toolDetailField(key)}</dt>
      <dd>{child !== null && typeof child === "object" && !Array.isArray(child) ? <details open={key === "error" || undefined}>
        <DisclosureSummary reveal="hover">{Object.keys(child).length} {copy.toolDetailItems}</DisclosureSummary>
        <ValueView value={child} copy={copy} depth={depth + 1} />
      </details> : <ValueView value={child} copy={copy} depth={depth + 1} />}</dd>
    </div>)}
    {entries.length > 6 && <div><dd><details><DisclosureSummary reveal="hover">+{entries.length - 6} {copy.toolDetailItems}</DisclosureSummary>
      <ValueView value={Object.fromEntries(entries.slice(6))} copy={copy} depth={depth + 1} />
    </details></dd></div>}
  </dl>;
}

function PartialRange({ sessionId, range, prefix, copy, markdown }: {
  sessionId?: string | undefined;
  range: AgentContentRangeRef;
  prefix: string;
  copy: ToolDetailCopy;
  markdown: boolean;
}) {
  const identity = contentReadIdentity(sessionId, range);
  const [full, setFull] = useState<string | null>(null);
  const identityLive = useRef(identity);
  identityLive.current = identity;
  useEffect(() => { setFull(null); }, [identity]);
  const read = async (): Promise<boolean> => {
    if (!sessionId) throw new Error(copy.toolDetailUnavailable);
    const value = markdown ? prefix + await readFullValue(sessionId, range.eventId, range) : await readFullValue(sessionId, range.eventId, range);
    if (identityLive.current !== identity) return false;
    setFull(value);
    return false;
  };
  const auto = useAutoRead({ identity, enabled: Boolean(sessionId) && full === null, read });
  if (full !== null) return markdown ? <MarkdownView content={full} /> : <ValueView value={parsed(full)} copy={copy} />;
  return <div ref={auto.ref} className="tool-details__partial" data-auto-read="true">
    <pre>{prefix}</pre>
    <span>{copy.toolDetailPartialRange(prefix.length.toLocaleString(), range.totalBytes.toLocaleString())}</span>
    {sessionId && <span role="status">{copy.toolDetailAutoReading}</span>}
    {!sessionId && <span role="status">{copy.toolDetailUnavailable}</span>}
    {range.upstreamTruncated && <span role="status">{copy.toolDetailUpstreamTruncated}</span>}
    {auto.error && <span className="tool-details__partial-error" role="alert">{auto.error}</span>}
  </div>;
}

export function ToolDetails({ args, result, text, toolData, status, copy, locale, sessionId, ranges }: {
  args: unknown; result: unknown; text?: string | null; toolData?: SessionToolData | null;
  status?: SessionMessagePartStatus; copy: ToolDetailCopy; locale: Locale;
  sessionId?: string | undefined;
  ranges?: Partial<Record<"text" | "arguments" | "result" | "toolData", AgentContentRangeRef>> | undefined;
}) {
  const input = displayToolValue(args);
  const output = displayToolValue(result);
  const textRange = ranges?.text;
  const inputRange = ranges?.arguments;
  const outputRange = ranges?.result;
  const dataRange = ranges?.toolData;
  return <div className="tool-details">
    {dataRange && <section aria-label={copy.toolDetailProviderContent}><h4>{copy.toolDetailProviderContent}</h4>
      <PartialRange sessionId={sessionId} range={dataRange} prefix="" copy={copy} markdown={false} /></section>}
    {text?.trim() && <section aria-label={copy.toolDetailProviderContent}><h4>{copy.toolDetailProviderContent}</h4>
      {textRange ? <PartialRange sessionId={sessionId} range={textRange} prefix={text} copy={copy} markdown /> : <MarkdownView content={text} />}</section>}
    {toolData?.content && toolData.content.length > 0 && <section aria-label={copy.toolDetailProviderContent}><h4>{copy.toolDetailProviderContent}</h4>
      {toolData.content.map((entry, index) => {
        if (entry.type === "text") return <ValueView key={index} value={entry.text} copy={copy} />;
        if (entry.type === "diff") return <div key={index} className="tool-details__reported-diff"><strong>{copy.toolDetailReportedDiff}: {entry.path}</strong>
          {entry.oldText !== null && <pre><span>−</span> {entry.oldText}</pre>}
          <pre><span>+</span> {entry.newText}</pre>
        </div>;
        return <AssistantContentBlock key={index} block={entry} locale={locale} />;
      })}
    </section>}
    {toolData?.locations && toolData.locations.length > 0 && <section aria-label={copy.toolDetailLocations}><h4>{copy.toolDetailLocations}</h4><ul>{toolData.locations.map((location, index) => <li key={index}>{location.path}{location.line === undefined ? "" : `:${location.line}`}</li>)}</ul></section>}
    {toolData?.contentTruncated && <p className="tool-details__truncated">{copy.toolDetailTruncated}</p>}
    {input && <section aria-label={copy.toolDetailInput}><h4>{copy.toolDetailInput}</h4>
      {inputRange ? <PartialRange sessionId={sessionId} range={inputRange} prefix={input} copy={copy} markdown={false} /> : <ValueView value={parsed(args)} copy={copy} />}</section>}
    {output && <section aria-label={copy.toolDetailOutput}><h4>{copy.toolDetailOutput}</h4>
      {outputRange ? <PartialRange sessionId={sessionId} range={outputRange} prefix={output} copy={copy} markdown={false} /> : <ValueView value={parsed(result)} copy={copy} />}</section>}
    <details className="tool-details__raw">
      <DisclosureSummary reveal="hover">{copy.toolDetailRaw}</DisclosureSummary>
      {status && <section><h4>{copy.toolDetailField("partStatus")}</h4><pre>{status}</pre></section>}
      {input && <section><h4>{copy.toolDetailInput}</h4><pre>{input}</pre></section>}
      {output && <section><h4>{copy.toolDetailOutput}</h4><pre>{output}</pre></section>}
      {toolData && <section><h4>{copy.toolDetailProviderContent}</h4><pre>{displayToolValue(toolData)}</pre></section>}
    </details>
  </div>;
}
