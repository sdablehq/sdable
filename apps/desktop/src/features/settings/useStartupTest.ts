import { useEffect, useRef, useState } from "react";
import { cancelProjectStartupTest, getProjectStartupTest, testProjectStartup } from "../../lib/desktop";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { StartupTestView } from "../../types/runtime";

export function useStartupTest(projectId: string, targetRef: string, revision: string, unknownError: string, onChange: () => Promise<void>) {
  const identity = JSON.stringify([projectId, targetRef]);
  const currentIdentity = useRef(identity);
  currentIdentity.current = identity;
  const [observation, setObservation] = useState<{ identity: string; view: StartupTestView | null; error: ApplicationCommandError | null } | null>(null);
  const [pendingIdentity, setPendingIdentity] = useState<string | null>(null);
  const [cancellingRun, setCancellingRun] = useState<string | null>(null);
  const [refresh, setRefresh] = useState(0);
  const epoch = useRef(0);
  const pending = pendingIdentity === identity;
  const view = observation?.identity === identity ? observation.view : null;
  const readError = observation?.identity === identity ? observation.error : null;
  useEffect(() => { epoch.current++; setPendingIdentity(null); setCancellingRun(null); return () => { epoch.current++; }; }, [projectId]);
  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const value = await getProjectStartupTest(projectId, targetRef);
        if (active) setObservation({ identity, view: value, error: null });
        if (active && (pending || value.running)) timer = setTimeout(() => void poll(), 500);
      } catch (failure) {
        if (active) {
          setObservation(previous => ({ identity, view: previous?.identity === identity ? previous.view : null, error: toAppResponseError(failure, unknownError) }));
          if (pending) timer = setTimeout(() => void poll(), 750);
        }
      }
    }
    void poll();
    return () => { active = false; clearTimeout(timer); };
  }, [projectId, targetRef, identity, revision, refresh, pending, unknownError]);
  async function start(target = targetRef) {
    const current = epoch.current;
    const requestIdentity = JSON.stringify([projectId, target]);
    setPendingIdentity(requestIdentity); setCancellingRun(null);
    try {
      await testProjectStartup(projectId, target);
      if (current === epoch.current && currentIdentity.current === requestIdentity) await onChange();
    } catch {  }
    finally {
      if (current === epoch.current) {
        setPendingIdentity(value => value === requestIdentity ? null : value);
        if (currentIdentity.current === requestIdentity) { setCancellingRun(null); setRefresh(value => value + 1); }
      }
    }
  }
  async function cancel() {
    if (!view?.run) return;
    const current = epoch.current;
    const runId = view.run.id;
    setCancellingRun(runId);
    try { await cancelProjectStartupTest(projectId, runId); }
    catch { if (current === epoch.current) setCancellingRun(value => value === runId ? null : value); }
  }
  const running = pending || Boolean(view?.running);
  return { view, error: readError, running, cancelling: (Boolean(view?.run && cancellingRun === view.run.id) || Boolean(view?.cancelling)) && running, start, cancel };
}
