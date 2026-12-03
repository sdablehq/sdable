import { isGitMaterialChange, isNotAdmitted } from "./lifecycleResult.ts";
import { invoke as nativeInvoke, type InvokeArgs } from "@tauri-apps/api/core";
import { AppResponseError, isAppResponse, toAppResponseError, type AppResponse } from "./errors.ts";
import { errorLocale, reportError } from "./errorReporting.ts";
import { applicationErrorResults } from "./applicationErrorResults.ts";
import { locales } from "../i18n/locales.ts";
import { commandFailureSeverity } from "./failureSeverity.ts";

let commandRequest = 0;
export async function invoke<T>(command: string, args?: InvokeArgs, options: { reportFailure?: boolean } = {}): Promise<T> {
  const commandSequence = ++commandRequest;
  const observationKey = `command:${commandSequence}`;
  const updateSnapshot = { basis: applicationErrorResults.updateSnapshotBasis(), commandSequence };
  let result: T | AppResponse<T>;
  try {
    result = await nativeInvoke<T | AppResponse<T>>(command, args);
  } catch (reason: unknown) {
    if (isNotAdmitted(reason) || isGitMaterialChange(reason)) throw reason;
    const error = toAppResponseError(reason, locales[errorLocale()].desktopCommandFailed, { command });
    if (options.reportFailure !== false) reportError(error, { observationKey, severity: commandFailureSeverity(command) });
    throw error;
  }
  if (isNotAdmitted(result) || isGitMaterialChange(result)) throw result;
  if (isAppResponse<T>(result) && result.code !== 0) {
    const error = new AppResponseError(result);
    if (options.reportFailure !== false) reportError(error, { observationKey, severity: commandFailureSeverity(command) });
    throw error;
  }
  const value = isAppResponse<T>(result) ? result.data as T : result;
  try { applicationErrorResults.observeCommand(command, args, value, observationKey, updateSnapshot); }
  catch (error) { reportError(error); throw error; }
  return value;
}
