import { useEffect, useState } from "react";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { readChatReadyBasis, type ChatReadyBasis } from "../../lib/changeOperationReads";
import { reportError } from "../../lib/errorReporting";
import { isNotAdmitted } from "../../lib/errors";
import { createProjectionRead } from "../../state/projectionRead";

export function useChatReadyBasis(projectId: string | undefined, changeId: string | null, enabled: boolean, minimumRevision: number | undefined) {
  const [ready, setReady] = useState<ChatReadyBasis | null>(null);
  useEffect(() => {
    if (!projectId || !changeId || !enabled) return;
    let active = true;
    const wanted = () => active;
    const reader = createProjectionRead(
      () => readChatReadyBasis(projectId, changeId),
      value => { if (active) setReady(value); },
      error => {
        if (isNotAdmitted(error)) return;
        if (active) setReady(null);
        reportError(error);
      },
      undefined,
      () => !ordinaryProjectionReadsPaused(),
      isNotAdmitted,
    );
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.coordinatorOnly
        || signal.projectId && signal.projectId !== projectId
        || signal.domain && signal.domain !== "change"
        || signal.resourceId && signal.resourceId !== changeId) return;
      void reader.refresh(wanted);
    });
    const stopAdmission = subscribeReadAdmission(() => { void reader.resume(wanted); });
    void reader.refresh(wanted);
    return () => { active = false; stopSignals(); stopAdmission(); };
  }, [projectId, changeId, enabled]);
  return enabled && ready?.projectId === projectId && ready?.changeId === changeId
    && ready.revision >= (minimumRevision ?? 0) ? ready : null;
}
