import { isGitMaterialChange, isNotAdmitted } from "./lifecycleResult.ts";
import { invoke as nativeInvoke, type InvokeArgs } from "@tauri-apps/api/core";
import { AppResponseError, isAppResponse, toAppResponseError, type AppResponse } from "./errors.ts";
import { errorLocale, isAgentConnectionFailure, reportError } from "./errorReporting.ts";
import { applicationErrorResults } from "./applicationErrorResults.ts";
import { locales } from "../i18n/locales.ts";
import { commandFailureSeverity } from "./failureSeverity.ts";

import { startOperation } from "./operationTrace.ts";

let commandRequest = 0;
export async function invoke<T>(command: string, args?: InvokeArgs, options: { reportFailure?: boolean } = {}): Promise<T> {
  const commandSequence = ++commandRequest;
  const observationKey = `command:${commandSequence}`;
  const updateSnapshot = { basis: applicationErrorResults.updateSnapshotBasis(), commandSequence };
  function fail(error: AppResponseError): never {
    const local = isAgentConnectionFailure(error.data);
    if (!local && options.reportFailure !== false) reportError(error, { observationKey, severity: commandFailureSeverity(command) });
    throw error;
  }
  const operation = startOperation(command);
  let result: T | AppResponse<T>;
  try {
    result = await nativeInvoke<T | AppResponse<T>>(command, args, operation ? { headers: operation.headers } : undefined);
  } catch (reason: unknown) {
    operation?.finish(isNotAdmitted(reason) || isGitMaterialChange(reason) ? "refused" : isAppResponse(reason) ? "rejected" : "unconfirmed");
    if (isNotAdmitted(reason) || isGitMaterialChange(reason)) throw reason;
    const error = toAppResponseError(reason, locales[errorLocale()].desktopCommandFailed, { command });
    if (isNotAdmitted(error)) throw error;
    return fail(error);
  }
  operation?.finish(isNotAdmitted(result) || isGitMaterialChange(result) ? "refused" : isAppResponse(result) && result.code !== 0 ? "rejected" : "received");
  if (isNotAdmitted(result) || isGitMaterialChange(result)) throw result;
  if (isAppResponse<T>(result) && result.code !== 0) {
    return fail(new AppResponseError(result));
  }
  const value = isAppResponse<T>(result) ? result.data as T : result;
  try { applicationErrorResults.observeCommand(command, args, value, observationKey, updateSnapshot); }
  catch (error) { reportError(error); throw error; }
  return value;
}
