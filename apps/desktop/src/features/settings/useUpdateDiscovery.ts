import { useEffect } from "react";
import { invoke } from "../../lib/desktop";
import { applicationStore, type UpdateStatus } from "../../state/application/applicationStore";
import { useApplicationConfiguration } from "./useApplicationConfiguration";
import { automaticChecks, preferenceChanged } from "./updatePreferences";

const day = 24 * 60 * 60 * 1000;

export function useUpdateDiscovery(ready: boolean) {
  const { configuration } = useApplicationConfiguration("Application configuration", ready);
  const enabled = ready && configuration?.environment === "production" && configuration.updater.enabled;
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    let timer: number | undefined;
    let next = 0;
    async function check() {
      window.clearTimeout(timer);
      if (!active || !automaticChecks()) return;
      const now = Date.now();
      if (now < next) {
        timer = window.setTimeout(check, next - now);
        return;
      }
      const { update } = applicationStore.getState();
      if (update.pending || update.checkPending || update.status.check.phase === "checking" ||
          !["", "idle", "failed"].includes(update.status.phase)) {
        timer = window.setTimeout(check, 60_000);
        return;
      }
      next = now + day;
      timer = window.setTimeout(check, day);
      try {
        const status = await invoke<UpdateStatus>("check_app_update", undefined, { reportFailure: false });
        // A manual action or a fresher Host event takes precedence over this read.
        if (active && automaticChecks() && applicationStore.getState().update === update) {
          applicationStore.setState({ update: { ...update, status, loaded: true, error: null } });
        }
      } catch { /* A manual check reports failures in About. */ }
    }
    const wake = () => { if (document.visibilityState === "visible") void check(); };
    timer = window.setTimeout(check, 3000);
    document.addEventListener("visibilitychange", wake);
    window.addEventListener(preferenceChanged, check);
    return () => {
      active = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
      window.removeEventListener(preferenceChanged, check);
    };
  }, [enabled]);
}
