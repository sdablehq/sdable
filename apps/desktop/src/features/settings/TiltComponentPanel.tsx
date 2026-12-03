import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { checkTilt, installTilt, listTilt, uninstallTilt } from "../../lib/desktop";
import type { Translation } from "../../i18n/locales";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";

let errorLabel = "";
let operation: Promise<void> | null = null;
function publish(patch: Partial<ReturnType<typeof applicationStore.getState>["tilt"]>) {
  applicationStore.setState(current => ({ tilt: { ...current.tilt, ...patch } }));
}
const reader = createProjectionRead(listTilt,
  status => publish({ status, historical: false, readError: null }),
  reason => publish({ historical: true, readError: toAppResponseError(reason, errorLabel) }));
export function refreshTilt(check = false) {
  if (check) return runTiltOperation("check");
  return operation ?? reader.refresh();
}
function runTiltOperation(kind: "check" | "install" | "uninstall") {
  if (operation) return operation;
  reader.supersede();
  operation = Promise.resolve().then(async () => {
    try {
      const status = kind === "check" ? await checkTilt() : kind === "install" ? await installTilt() : await uninstallTilt();
      reader.supersede();
      publish({ status, historical: false, readError: null, error: null });
    } catch (reason) {
      publish({ historical: true, error: toAppResponseError(reason, errorLabel) });
      await reader.refresh();
    } finally { operation = null; publish({ busy: null }); }
  });
  publish({ busy: kind });
  return operation;
}
export function operateTilt(kind: "install" | "uninstall") { return runTiltOperation(kind); }

export function TiltComponentPanel({ t, active }: { t: Translation; active: boolean }) {
  errorLabel = t.unknownError;
  const { status, busy, error, readError, historical } = useApplicationStore(data => data.tilt);
  useEffect(() => { if (active) void refreshTilt(); }, [active]);
  const refresh = refreshTilt;
  const [presented, setPresented] = useState<{ identity: string; title: string } | null>(null);
  function operate(kind: "install" | "uninstall") {
    setPresented({ identity: crypto.randomUUID(), title: kind === "uninstall" ? status?.cleanupPending ? t.tiltCleanupRetry : t.tiltUninstall
      : status?.updateAvailable ? t.tiltUpdate : t.tiltInstall });
    return operateTilt(kind);
  }
  return <SettingsGroup title={t.baseComponentsTitle} description={t.tiltComponentDescription}
    headingAction={<IconButton purpose="assist" label={t.refreshRuntime} disabled={busy !== null} onClick={() => void refresh(true)}><RefreshIcon aria-hidden="true" /></IconButton>}>
    {busy && !presented && <p role="status">{busy === "install" ? t.tiltInstalling : busy === "uninstall" ? t.tiltUninstalling : t.runtimeChecking}</p>}
    {status && <EnvironmentCheckList checks={status.checks} historical={historical} t={t} />}
    {status && <SettingsRow label={status.name} description={(status.installedVersion ?? status.version) ? `v${status.installedVersion ?? status.version}${status.sourceKind === "test" ? " · test" : ""}` : undefined}>
      {status.cleanupPending
        ? <ActionButton purpose="destructive" busy={busy === "uninstall"} busyLabel={t.tiltUninstalling} disabled={busy !== null || status.inUse} title={status.inUse ? t.previewBundleInUse : undefined} onClick={() => void operate("uninstall")}>{status.cleanupPending ? t.tiltCleanupRetry : t.tiltUninstall}</ActionButton>
        : status.updateAvailable
          ? <ActionButton purpose="entry" busy={busy === "install"} busyLabel={t.tiltInstalling} disabled={busy !== null || status.inUse} title={status.inUse ? t.previewBundleInUse : undefined} onClick={() => void operate("install")}>{t.tiltUpdate}</ActionButton>
          : status.installed
            ? <ActionButton purpose="destructive" busy={busy === "uninstall"} busyLabel={t.tiltUninstalling} disabled={busy !== null || status.inUse} title={status.inUse ? t.previewBundleInUse : undefined} onClick={() => void operate("uninstall")}>{t.tiltUninstall}</ActionButton>
            : !status.ready && <ActionButton purpose="entry" busy={busy === "install"} busyLabel={t.tiltInstalling} disabled={busy !== null} onClick={() => void operate("install")}>{t.tiltInstall}</ActionButton>}
    </SettingsRow>}
    <ErrorProjection error={readError} fallback={t.unknownError} title={t.errorTitle}/>
    {presented && <OperationStatusDialog key={presented.identity} {...presented} active={active} busy={busy === "install" || busy === "uninstall"} error={error} t={t} />}
    <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle}/>
  </SettingsGroup>;
}
