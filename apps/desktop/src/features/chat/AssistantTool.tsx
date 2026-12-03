import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ToolDetails, displayToolValue } from "./ToolDetails";
import { boundedPreview, parseToolArguments } from "./toolDisplay";
import type { ToolDetailCopy } from "../../i18n/toolDetailCopy";
import type { Locale } from "../../i18n/locales";
import type { SessionMessagePart } from "../../types/session";
import type { ToolCallMessagePartProps } from "@assistant-ui/react";
import { useMemo, useState } from "react";

type AssistantToolProps = ToolCallMessagePartProps & {
  copy: ToolDetailCopy;
  locale: Locale;
  runningLabel: string;
  completeLabel: string;
  sessionId?: string | undefined;
  ranges?: SessionMessagePart["displayRanges"];
  partStatus?: SessionMessagePart["status"] | undefined;
  toolData?: SessionMessagePart["toolData"];
  active?: boolean;
  disclosure?: { get(): boolean; set(open: boolean): void } | undefined;
};

export function AssistantTool({ toolName, argsText, result, status, partStatus, toolData, copy, sessionId, ranges, locale, runningLabel, completeLabel, active, disclosure }: AssistantToolProps) {
  const [localOpen, setLocalOpen] = useState(false);
  const open = disclosure?.get() ?? localOpen;
  const zh = locale === "zh-CN";
  const rawArguments = typeof argsText === "string" ? argsText : "";
  const rawResult = typeof result === "string" ? result : displayToolValue(result);
  const observedStatus = partStatus ?? (status.type === "running" ? "running" : status.type === "complete" ? "complete" : "incomplete");
  const failed = observedStatus === "failed";
  const hasDetail = failed || Boolean(rawArguments.trim() || rawResult.trim() || ranges);
  const parsedArguments = useMemo(() => open ? parseToolArguments(rawArguments) : null, [open, rawArguments]);
  const preview = boundedPreview(rawArguments || rawResult);
  const running = observedStatus === "running";
  const statusLabel = running ? runningLabel
    : failed ? (zh ? "失败" : "Failed")
    : observedStatus === "incomplete" ? (zh ? "未完成" : "Incomplete")
    : completeLabel;

  const heading = <>
    <strong data-active={running && (active ?? true)}>{toolName}</strong>
    <small className="assistant-tool__status" data-status={observedStatus}>{statusLabel}</small>
  </>;

  if (!hasDetail) return <div className="assistant-tool assistant-tool--static"><div className="assistant-tool__heading">{heading}</div></div>;
  return (
    <details className="assistant-tool" open={open} onToggle={(event) => {
      if (event.target !== event.currentTarget) return;
      disclosure?.set(event.currentTarget.open);
      setLocalOpen(event.currentTarget.open);
    }}>
      <DisclosureSummary reveal="hover">
        {heading}
        {preview.text.trim() && <span className="assistant-tool__preview">{preview.text.trim().replace(/\s+/g, " ")}</span>}
        {preview.omittedChars > 0 && <small className="assistant-tool__omitted">{zh
          ? `省略 ${preview.omittedChars.toLocaleString(locale)} 个字符`
          : `${preview.omittedChars.toLocaleString(locale)} characters omitted`}</small>}
      </DisclosureSummary>
      {open && parsedArguments && <div className="assistant-tool__content">
        <ToolDetails args={parsedArguments} result={result} copy={copy} locale={locale} sessionId={sessionId} ranges={ranges} {...(partStatus ? { status: partStatus } : {})} {...(toolData !== undefined ? { toolData } : {})} />
        {failed ? <ErrorProjection error={[toolName, partStatus, rawArguments, rawResult].filter(Boolean).join("\n")} locale={locale} compact announce={false} />
          : observedStatus === "incomplete" && <ErrorCopyButton error={[toolName, partStatus, rawArguments, rawResult].filter(Boolean).join("\n")} locale={locale} copyLabel={copy.toolDetailRaw} />}
      </div>}
    </details>
  );
}
