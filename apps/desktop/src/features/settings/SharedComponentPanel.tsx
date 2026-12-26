import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { CuaStatus, KataStatus } from "../../types/runtime";
import { BaseComponentActions } from "./BaseComponentActions";
import { manageCua, manageKata } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { SettingsRow } from "./SettingsGroup";

type Status = CuaStatus | KataStatus;
const operations = new Map<Status["id"], Promise<Status | null>>();
export function SharedComponentPanel({ id, t, active = true, revision = 0 }: {
  id: Status["id"]; t: Translation; active?: boolean; revision?: number;
}) {
  const manage = id === "kata" ? manageKata : manageCua;
  const [status, setStatus] = useState<Status | null>();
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
    void (operations.get(id) ?? manage(check ? "check" : "status")).then(
      value => { if (current) setStatus(value); },
      reason => { if (current) setError(toAppResponseError(reason, t.unknownError)); },
    ).finally(() => { if (current) setBusy(null); });
    return () => { current = false; };
  }, [active, revision, request, t.unknownError, id, manage]);

  function run(action: "install" | "uninstall") {
    if (busy || operations.has(id)) return;
    setBusy(action);
    setError(null);
    const operation = manage(action === "install" ? "install" : "remove").finally(() => { operations.delete(id); });
    operations.set(id, operation);
    void operation.then(
      setStatus,
      reason => setError(toAppResponseError(reason, t.unknownError)),
    ).finally(() => setBusy(null));
  }
  if (status === null || (id === "kata" && !status && !error)) return null;
  const title = id === "kata" ? t.kataTitle : t.cuaTitle;
  const description = id === "kata" ? t.kataDescription
    : status?.id === "cua" && !status.controlSupported ? t.cuaUnavailable : t.cuaDescription;
  const state = !status ? t.runtimeChecking : status.cleanupPending ? t.tiltCleanupPending
    : status.updateAvailable ? t.tiltUpdateRequired : status.ready ? t.cuaInstalled : status.installed ? t.cuaInvalid : t.cuaMissing;
  const version = status?.updateAvailable && status.installedVersion !== status.version ? status.installedVersion + " → " + status.version : status?.version;
  return <>
    <SettingsRow label={status ? title + " " + version + " · " + state : title}
      description={description}>
      {!status && error ? <ActionButton purpose="assist" onClick={() => refresh(value => value + 1)}>{t.refreshRuntime}</ActionButton>
        : status && <BaseComponentActions t={t} status={status} busy={busy} operate={run} />}
    </SettingsRow>
    <ErrorProjection error={error ?? status?.diagnostic ?? status?.error} fallback={t.unknownError} title={t.errorTitle}/>
  </>;
}
