import { applicationStore, publishApplicationRuntime, publishRuntimeFeedback } from "../../state/application/applicationStore";
import { useEffect, type RefObject } from "react";
import { startupRuntime } from "../../lib/startupRuntime";
import { toAppResponseError } from "../../lib/errors";
import { nodeRuntimeWasRequested } from "../../state/application/nodeRuntime";

type StartupRuntimeProjection = {
  desktop: boolean;
  runtimeRequestRevision: RefObject<number>;
  unknownError: string;
};

export function useStartupRuntime({ desktop, runtimeRequestRevision, unknownError }: StartupRuntimeProjection) {
  useEffect(() => {
    if (!desktop || runtimeRequestRevision.current !== 0 || nodeRuntimeWasRequested() || applicationStore.getState().runtime !== null) return;
    let active = true;
    const unsubscribe = startupRuntime.subscribe(pending => {
      if (!active || runtimeRequestRevision.current !== 0 || nodeRuntimeWasRequested()) return;
      publishRuntimeFeedback({ refreshing: true });
      void pending.then(result => {
        if (!active || runtimeRequestRevision.current !== 0 || nodeRuntimeWasRequested()) return;
        if (result.runtime) publishApplicationRuntime(current => current ?? result.runtime);
        else publishRuntimeFeedback({ historical: true, error: toAppResponseError(result.error, unknownError) });
        publishRuntimeFeedback({ refreshing: false });
      });
    });
    return () => { active = false; unsubscribe(); };
  }, [desktop, unknownError]);

}
