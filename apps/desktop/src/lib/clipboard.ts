import { isTauri } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { reportedOperation, type ErrorReportOptions } from "./errorReporting.ts";

export function copyText(text: string, options?: ErrorReportOptions): Promise<void> {
  return reportedOperation(() => isTauri() ? writeText(text) : navigator.clipboard.writeText(text), options);
}
