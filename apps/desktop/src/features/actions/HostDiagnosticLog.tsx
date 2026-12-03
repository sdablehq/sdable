import { useState } from "react";
import type { Locale } from "../../i18n/locales";
import type { LogBatch } from "../../types/runtime";
import { readHostDiagnostics } from "../../lib/desktop";
import { copyText } from "../../lib/clipboard";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";

export function HostDiagnosticLog({ locale }: { locale: Locale }) {
  const [batch, setBatch] = useState<LogBatch<string> | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [reading, setReading] = useState(false);
  const zh = locale === "zh-CN";
  async function read() {
    setReading(true);
    try { setBatch(await readHostDiagnostics()); setError(null); }
    catch (reason) { setError(reason); }
    finally { setReading(false); }
  }
  return <details onToggle={(event) => { if (event.currentTarget.open && !batch && !reading) void read(); }}>
    <summary>{zh ? "本地 Host 诊断" : "Local Host diagnostics"}</summary>
    <IconButton purpose="assist" label={zh ? "刷新读取" : "Refresh"} busy={reading} onClick={() => void read()}><RefreshIcon aria-hidden="true" /></IconButton>
    {batch && <ActionButton purpose="assist" onClick={() => void copyText(batch.content, { locale, title: zh ? "复制本地诊断" : "Copy local diagnostics" }).catch(() => undefined)}>{zh ? "复制" : "Copy"}</ActionButton>}
    {error != null && <ErrorProjection error={error} locale={locale} compact />}
    {batch?.error && <p role="status">{batch.error}</p>}
    {batch?.discontinuity && <p>{zh ? "仅显示最近记录；更早记录已轮转或截断。" : "Recent records only; earlier records rotated or were truncated."}</p>}
    <pre>{reading ? (zh ? "正在读取…" : "Reading…") : batch?.content || (error != null ? "" : (zh ? "暂无记录" : "No records"))}</pre>
  </details>;
}
