import { useCallback, useEffect } from "react";
import { getAgentIntents, saveAgentIntents } from "../../lib/agentIntents";
import { AppResponseError, retainHandlingError, toAppResponseError } from "../../lib/errors";
import type { IntentConfigurationInput } from "../../types/agentIntent";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";

let errorLabel = "";
let saving: Promise<Awaited<ReturnType<typeof saveAgentIntents>> | null> | null = null;
let afterSaveRead: Promise<void> | null = null;
let catalogBasis: unknown;
const reader = createProjectionRead(getAgentIntents,
  projection => applicationStore.setState(current => ({ intents: { ...current.intents, projection, readError: null } })),
  reason => {
    const readError = toAppResponseError(reason, errorLabel);
    applicationStore.setState(current => {
      const primary = current.intents.error;
      if (primary instanceof AppResponseError && readError instanceof AppResponseError) retainHandlingError(primary, readError);
      return { intents: { ...current.intents, readError } };
    });
  },
);

export function readConfiguredAgentIntents(refresh = false): Promise<void> {
  if (saving) {
    if (!afterSaveRead) afterSaveRead = saving.then(() => {
      afterSaveRead = null;
      return readConfiguredAgentIntents(true);
    });
    return afterSaveRead;
  }
  return refresh ? reader.refresh() : reader.ensure();
}
export function selectSavedAgentIntents(data: ReturnType<typeof applicationStore.getState>) { return data.intents; }

export function saveConfiguredAgentIntents(revision: string, configuration: IntentConfigurationInput) {
  if (saving) return Promise.resolve(null);
  reader.supersede();
  applicationStore.setState(current => ({ intents: { ...current.intents, saving: true, error: null } }));
  saving = Promise.resolve().then(async () => {
    try {
      const projection = await saveAgentIntents(revision, configuration);
      reader.supersede();
      applicationStore.setState(current => ({ intents: { ...current.intents, projection, error: null, readError: null } }));
      return projection;
    } catch (reason) {
      applicationStore.setState(current => ({ intents: { ...current.intents, error: toAppResponseError(reason, errorLabel) } }));
      return null;
    } finally {
      saving = null;
      applicationStore.setState(current => ({ intents: { ...current.intents, saving: false } }));
    }
  });
  return saving;
}


export function useAgentIntents(desktop: boolean, catalog: unknown, fallback: string) {
  errorLabel = fallback;
  const state = useApplicationStore(selectSavedAgentIntents);
  const refresh = useCallback(async () => {
    if (desktop) await readConfiguredAgentIntents(true);
  }, [desktop]);
  useEffect(() => {
    if (!desktop) return;
    if (catalogBasis !== catalog) { catalogBasis = catalog; void readConfiguredAgentIntents(true); }
    else if (!applicationStore.getState().intents.projection) void readConfiguredAgentIntents();
  }, [desktop, catalog]);

  return { projection: state.projection, saving: state.saving, error: state.error ?? state.readError, saveError: state.error, readError: state.readError, refresh, save: saveConfiguredAgentIntents };
}
