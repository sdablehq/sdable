import type { AppResponse } from "../types/errors.ts";

export function isAppResponse<T = unknown>(value: unknown): value is AppResponse<T> {
  if (!value || typeof value !== "object") return false;
  const record = value as Record<string, unknown>;
  return typeof record.code === "number"
    && "data" in record
    && typeof record.message === "string";
}
