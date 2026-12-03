import { isAppResponse } from "./appResponse.ts";

type AccessProjection = { sessionAccessBlocked?: { reason?: unknown }; reportable?: boolean };

function hostProjection(error: unknown): AccessProjection | null {
  return isAppResponse(error) && error.data && typeof error.data === "object" ? error.data as AccessProjection : null;
}

export function sessionAccessInUse(error: unknown): boolean {
  return hostProjection(error)?.sessionAccessBlocked?.reason === "inUse";
}

export function errorIsReportable(error: unknown): boolean {
  return hostProjection(error)?.reportable !== false;
}
