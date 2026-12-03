import { useCallback, useEffect, useState } from "react";
import { listProjectScenarioGuides } from "../../lib/desktop";
import { getProjectionSignal, subscribeProjectionSignals } from "../../actions/subscriptions";
import type { GuideRecord } from "../../types/guide";

export function useGuideRecords(projectId: string) {
  const [records, setRecords] = useState<GuideRecord[]>([]);
  const [error, setError] = useState<unknown>(null);
  const [loading, setLoading] = useState(true);
  const refresh = useCallback(() => { window.dispatchEvent(new Event("sdable-guide-refresh")); }, []);
  useEffect(() => {
    let active = true;
    let sequence = 0;
    setRecords([]); setLoading(true); setError(null);
    const load = async () => {
      const request = ++sequence;
      try {
        const next = await listProjectScenarioGuides(projectId);
        if (active && request === sequence) { setRecords(next); setError(null); }
      } catch (reason) { if (active && request === sequence) setError(reason); }
      finally { if (active && request === sequence) setLoading(false); }
    };
    void load();
    const stop = subscribeProjectionSignals(() => {
      const signal = getProjectionSignal();
      if (!signal.projectId || signal.projectId === projectId) void load();
    });
    window.addEventListener("sdable-guide-refresh", load);
    return () => { active = false; stop(); window.removeEventListener("sdable-guide-refresh", load); };
  }, [projectId]);
  return { records, error, loading, refresh };
}
