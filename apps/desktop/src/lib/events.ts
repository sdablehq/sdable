import { listen as nativeListen, type EventCallback, type EventName, type Options, type UnlistenFn } from "@tauri-apps/api/event";
import { reportError, reportedOperation } from "./errorReporting.ts";

export function listen<T>(event: EventName, handler: EventCallback<T>, options?: Options): Promise<UnlistenFn> {
  return reportedOperation(() => nativeListen<T>(event, value => {
    try { handler(value); }
    catch (error) { reportError(error); throw error; }
  }, options));
}
