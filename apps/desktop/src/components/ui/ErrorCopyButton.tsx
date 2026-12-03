import { useMemo, useState } from "react";
import type { Locale } from "../../i18n/locales";
import { errorLocale, errorPresentation, redactDiagnosticText, type ErrorPresentation } from "../../lib/errors";
import { ActionButton } from "./ActionButton";
import { IconButton } from "./IconButton";
import { CopyIcon } from "./icons";
import { copyText } from "../../lib/clipboard";

type Props = {
  error?: unknown;
  projection?: ErrorPresentation;
  locale?: Locale;
  compact?: boolean;
  copyLabel?: string;
};

export function ErrorCopyButton({ error, projection, locale, compact = true, copyLabel }: Props) {
  const language = errorLocale(locale);
  const zh = language === "zh-CN";
  const payload = useMemo(() => JSON.stringify(projection ?? errorPresentation(error, zh ? "发生了未知错误" : "An unknown error occurred", language), (_key, value) => typeof value === "string" ? redactDiagnosticText(value) : value, 2), [projection, error, language, zh]);
  const [result, setResult] = useState<{ payload: string; state: "copied" | "failed" } | null>(null);
  const [busy, setBusy] = useState(false);
  const state = result?.payload === payload ? result.state : null;
  const label = state === "copied" ? (zh ? "已复制" : "Copied") : copyLabel ?? (zh ? "复制报错信息" : "Copy error details");
  async function copy() {
    setBusy(true);
    try {
      await copyText(payload, { locale: language, title: zh ? "复制失败" : "Copy failed" });
      setResult({ payload, state: "copied" });
    } catch {
      setResult({ payload, state: "failed" });
    } finally { setBusy(false); }
  }
  return <span className="error-copy" onClick={event => event.stopPropagation()}>
    {compact ? <IconButton purpose="assist" label={label} busy={busy} onClick={() => void copy()}><CopyIcon size={14} aria-hidden="true" /></IconButton>
      : <ActionButton type="button" purpose="assist" busy={busy} onClick={() => void copy()}><CopyIcon size={14} aria-hidden="true" /><span>{label}</span></ActionButton>}
    {state === "copied" && <span className="error-copy__status" role="status">{label}</span>}
    {state === "failed" && <span className="error-copy__fallback">
      <span role="status">{zh ? "复制失败，请重试或选择下方内容手动复制。" : "Copy failed. Retry or select the details below to copy manually."}</span>
      <textarea aria-label={zh ? "报错诊断信息" : "Error diagnostics"} readOnly value={payload} onFocus={event => event.currentTarget.select()} />
    </span>}
  </span>;
}
