import { useEffect } from "react";
import { getApplicationConfiguration } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";

let errorLabel = "";
const reader = createProjectionRead(getApplicationConfiguration,
  value => applicationStore.setState({ configuration: { value, error: null } }),
  reason => applicationStore.setState(current => ({ configuration: { ...current.configuration, error: toAppResponseError(reason, errorLabel) } })),
);

export function useApplicationConfiguration(fallback: string, enabled = true) {
  errorLabel = fallback;
  const state = useApplicationStore(data => data.configuration);
  useEffect(() => {
    if (enabled && !applicationStore.getState().configuration.value) void reader.ensure();
  }, [enabled]);
  return { configuration: state.value, error: state.error, reload: reader.refresh };
}
