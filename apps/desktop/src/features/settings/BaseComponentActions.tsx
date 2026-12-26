import { useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import type { TiltStatus, CuaStatus } from "../../types/runtime";

export function BaseComponentActions({ status, busy, t, operate }: {
  status: TiltStatus | CuaStatus;
  busy: "check" | "install" | "uninstall" | null;
  t: Translation;
  operate: (action: "install" | "uninstall") => void;
}) {
  const [confirm, setConfirm] = useState(false);
  const cua = status.id === "cua";
  const disabled = busy !== null || status.inUse;
  const title = status.inUse ? t.previewBundleInUse : undefined;
  const install = status.updateAvailable ? (cua ? t.cuaUpdate : t.tiltUpdate) : (cua ? t.download : t.tiltInstall);
  const remove = status.cleanupPending ? t.tiltCleanupRetry : (cua ? t.cuaRemove : t.tiltUninstall);
  if (confirm && status.installed && !status.cleanupPending) return <>
    <ActionButton purpose="assist" onClick={() => setConfirm(false)}>{t.cancel}</ActionButton>
    <ActionButton purpose="destructive" disabled={disabled} onClick={() => {
      setConfirm(false);
      operate("uninstall");
    }}>{t.cuaConfirm}</ActionButton>
  </>;
  return <>
    {!status.cleanupPending && (status.updateAvailable || (!status.installed && !status.ready)) &&
      <ActionButton purpose="entry" busy={busy === "install"} busyLabel={cua ? t.cuaDownloading : t.tiltInstalling}
        disabled={disabled} title={title} onClick={() => operate("install")}>{install}</ActionButton>}
    {(status.installed || status.cleanupPending) &&
      <ActionButton purpose="destructive" busy={busy === "uninstall"} busyLabel={cua ? t.cuaRemoving : t.tiltUninstalling}
        disabled={disabled} title={title} onClick={() => cua && !status.cleanupPending ? setConfirm(true) : operate("uninstall")}>{remove}</ActionButton>}
  </>;
}
