import { useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import type { TiltStatus, CuaStatus, KataStatus } from "../../types/runtime";

export function BaseComponentActions({ status, busy, t, operate }: {
  status: TiltStatus | CuaStatus | KataStatus;
  busy: "check" | "install" | "uninstall" | null;
  t: Translation;
  operate: (action: "install" | "uninstall") => void;
}) {
  const [confirm, setConfirm] = useState(false);
  const kata = status.id === "kata";
  const shared = status.id !== "tilt";
  const disabled = busy !== null || status.inUse;
  const title = status.inUse ? t.previewBundleInUse : undefined;
  const install = status.updateAvailable ? (kata ? t.kataUpdate : shared ? t.cuaUpdate : t.tiltUpdate) : (shared ? t.download : t.tiltInstall);
  const remove = status.cleanupPending ? t.tiltCleanupRetry : (kata ? t.kataRemove : shared ? t.cuaRemove : t.tiltUninstall);
  if (confirm && status.installed && !status.cleanupPending) return <>
    <ActionButton purpose="assist" onClick={() => setConfirm(false)}>{t.cancel}</ActionButton>
    <ActionButton purpose="destructive" disabled={disabled} onClick={() => {
      setConfirm(false);
      operate("uninstall");
    }}>{kata ? t.kataConfirm : t.cuaConfirm}</ActionButton>
  </>;
  return <>
    {!status.cleanupPending && (status.updateAvailable || (!status.installed && !status.ready)) &&
      <ActionButton purpose="entry" busy={busy === "install"} busyLabel={shared ? t.cuaDownloading : t.tiltInstalling}
        disabled={disabled} title={title} onClick={() => operate("install")}>{install}</ActionButton>}
    {(status.installed || status.cleanupPending) &&
      <ActionButton purpose="destructive" busy={busy === "uninstall"} busyLabel={kata ? t.kataRemoving : shared ? t.cuaRemoving : t.tiltUninstalling}
        disabled={disabled} title={title} onClick={() => shared && !status.cleanupPending ? setConfirm(true) : operate("uninstall")}>{remove}</ActionButton>}
  </>;
}
