import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { CuaStatus } from "../../types/runtime";
import { BaseComponentActions } from "./BaseComponentActions";
import { manageCua } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { SettingsRow } from "./SettingsGroup";

let operation: Promise<CuaStatus> | undefined;
export function CuaComponentPanel({ t, active = true, revision = 0 }: { t: Translation; active?: boolean; revision?: number }) {
  const [status, setStatus] = useState<CuaStatus>();
  const [busy, setBusy] = useState<"check" | "install" | "uninstall" | null>(null);
  const observed = useRef(revision);
  const [error, setError] = useState<ReturnType<typeof toAppResponseError> | null>(null);
  const [request, refresh] = useState(0);
  useEffect(() => {
    if (!active) return;
    let current = true;
    const check = observed.current !== revision;
    observed.current = revision;
    setBusy("check");
    setError(null);
    void (operation ?? manageCua(check ? "check" : "status")).then(
      value => { if (current) setStatus(value); },
      reason => { if (current) setError(toAppResponseError(reason, t.unknownError)); },
    ).finally(() => { if (current) setBusy(null); });
    return () => { current = false; };
  }, [active, revision, request, t.unknownError]);

  function run(action: "install" | "uninstall") {
    if (busy || operation) return;
    setBusy(action);
    setError(null);
    operation = manageCua(action === "install" ? "install" : "remove").finally(() => { operation = undefined; });
    void operation.then(
      setStatus,
      reason => setError(toAppResponseError(reason, t.unknownError)),
    ).finally(() => setBusy(null));
  }
  const state = !status ? t.runtimeChecking : status.cleanupPending ? t.tiltCleanupPending
    : status.updateAvailable ? t.tiltUpdateRequired : status.ready ? t.cuaInstalled : status.installed ? t.cuaInvalid : t.cuaMissing;
  const version = status?.updateAvailable && status.installedVersion !== status.version ? status.installedVersion + " → " + status.version : status?.version;
  return <>
    <SettingsRow label={status ? t.cuaTitle + " " + version + " · " + state : t.cuaTitle}
      description={status?.controlSupported === false ? t.cuaUnavailable : t.cuaDescription}>
      {!status && error ? <ActionButton purpose="assist" onClick={() => refresh(value => value + 1)}>{t.refreshRuntime}</ActionButton>
        : status && <BaseComponentActions t={t} status={status} busy={busy} operate={run} />}
    </SettingsRow>
    <ErrorProjection error={error ?? status?.diagnostic ?? status?.error} fallback={t.unknownError} title={t.errorTitle}/>
  </>;
}
