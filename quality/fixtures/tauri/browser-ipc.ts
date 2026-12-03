import type { InvokeArgs } from "@tauri-apps/api/core";
import { isRecord } from "../../contracts/value.ts";

export function ipcArguments(value: InvokeArgs | undefined): Record<string, unknown> {
  if (value === undefined) return {};
  if (!isRecord(value)) throw new Error("Fixture IPC requires object arguments");
  return value;
}

export function stringArgument(args: Record<string, unknown>, key: string): string {
  const value = args[key];
  if (typeof value !== "string") throw new Error("Fixture IPC requires string " + key);
  return value;
}

export function numberArgument(args: Record<string, unknown>, key: string): number {
  const value = args[key];
  if (typeof value !== "number") throw new Error("Fixture IPC requires number " + key);
  return value;
}

export function booleanArgument(args: Record<string, unknown>, key: string): boolean {
  const value = args[key];
  if (typeof value !== "boolean") throw new Error("Fixture IPC requires boolean " + key);
  return value;
}
