import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { manageCua, type CuaStatus } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { SettingsRow } from "./SettingsGroup";

let operation: Promise<CuaStatus> | undefined;
export function CuaComponentPanel({ t, active = true, revision = 0 }: { t: Translation; active?: boolean; revision?: number }) {
  const [status, setStatus] = useState<CuaStatus>();
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [error, setError] = useState<ReturnType<typeof toAppResponseError> | null>(null);
  const [request, refresh] = useState(0);
  useEffect(() => {
    if (!active) return;
    let current = true;
    setBusy(true);
    setError(null);
    void (operation ?? manageCua("status")).then(
      value => { if (current) setStatus(value); },
      reason => { if (current) setError(toAppResponseError(reason, t.unknownError)); },
    ).finally(() => { if (current) setBusy(false); });
    return () => { current = false; };
  }, [active, revision, request, t.unknownError]);

  function run(action: "install" | "remove") {
    if (busy || operation) return;
    setBusy(true);
    setConfirm(false);
    setError(null);
    operation = manageCua(action).finally(() => { operation = undefined; });
    void operation.then(
      setStatus,
      reason => setError(toAppResponseError(reason, t.unknownError)),
    ).finally(() => setBusy(false));
  }
  const state = !status ? t.runtimeChecking : status.valid ? t.cuaInstalled : status.installed ? t.cuaInvalid : t.cuaMissing;
  return <>
    <SettingsRow label={status ? t.cuaTitle + " " + status.version + " · " + state : t.cuaTitle}
      description={status?.controlSupported === false ? t.cuaUnavailable : t.cuaDescription}>
      {!status && error ? <ActionButton purpose="assist" onClick={() => refresh(value => value + 1)}>{t.refreshRuntime}</ActionButton>
        : status?.installed ? confirm ? <>
          <ActionButton purpose="assist" onClick={() => setConfirm(false)}>{t.cancel}</ActionButton>
          <ActionButton purpose="destructive" disabled={busy} onClick={() => run("remove")}>{t.cuaConfirm}</ActionButton>
        </> : <ActionButton purpose="destructive" disabled={busy} onClick={() => setConfirm(true)}>{t.cuaRemove}</ActionButton>
          : status && <ActionButton purpose="entry" busy={busy} busyLabel={t.cuaDownloading} onClick={() => run("install")}>{t.download}</ActionButton>}
    </SettingsRow>
    <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle}/>
  </>;
}
