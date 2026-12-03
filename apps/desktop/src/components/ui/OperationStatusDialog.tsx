import { useEffect, useState } from "react";
import { ActionButton } from "./ActionButton";
import { locales, type Translation } from "../../i18n/locales";
import { ErrorProjection } from "./ErrorProjection";
import { ProgressDialog } from "./ProgressDialog";
import { ProgressSteps } from "./ProgressSteps";

export function OperationStatusDialog({ identity, title, busy, error, detail, onCancel, cancelLabel, t, active = true }: {
  identity: string;
  title: string;
  busy: boolean;
  error?: unknown;
  detail?: string | null;
  onCancel?: (() => void) | undefined;
  cancelLabel?: string;
  t: Translation;
  active?: boolean;
}) {
  const locale = t === locales["en-US"] ? "en-US" : "zh-CN";
  const [open, setOpen] = useState(true);
  useEffect(() => { if (!active) setOpen(false); }, [active]);
  if (!active) return null;
  if (!open) return <ActionButton purpose="assist" onClick={() => setOpen(true)}>{locale === "zh-CN" ? "查看操作进度" : "View operation progress"}</ActionButton>;
  const status = busy ? t.statusCheckRunning : error != null ? t.errorTitle : t.integrationCheckDone;
  return <ProgressDialog title={title} busy={busy} closeLabel={t.close} status={status} onClose={() => setOpen(false)}>
    <ProgressSteps identity={identity} locale={locale} label={title} items={[{
      id: identity, title, status: busy ? "running" : error != null ? "failed" : "success",
      statusLabel: status, relations: "known", dependsOn: [],
      ...(detail ? { detail } : {}),
      ...(error != null ? { diagnostic: <ErrorProjection error={error} locale={locale} /> } : {}),
    }]} />
    {busy && onCancel && cancelLabel && <ActionButton purpose="assist" onClick={onCancel}>{cancelLabel}</ActionButton>}
  </ProgressDialog>;
}
