import type { PreviewRuntimeStatus } from "../../lib/desktop";

export type RuntimeTarget = { changeId: string; attemptId: string | null; basisDigest: string | null };
export type PreviewStatusData = Omit<PreviewRuntimeStatus, "services" | "execution"> & { executionId: string | null };
export type RuntimeRead<T> = { value: T | null; loading: boolean; loaded: boolean; error: unknown };
export type ProjectRuntimeData = {
  previews: Record<string, RuntimeRead<PreviewStatusData>>;
  serviceCatalog: { loading: boolean; loaded: boolean; error: unknown };
};
export const emptyRuntimeRead: RuntimeRead<never> = { value: null, loading: false, loaded: false, error: null };
export function createProjectRuntimeData(): ProjectRuntimeData {
  return { previews: {}, serviceCatalog: { loading: false, loaded: false, error: null } };
}
export function previewRuntimeIdentity(target: RuntimeTarget, executionId?: string) {
  return JSON.stringify([target.changeId, target.attemptId, target.basisDigest, executionId ?? null]);
}
export function previewActionIdentity(target: RuntimeTarget, action: "start" | "stop") {
  return JSON.stringify(["previewAction", target.changeId, target.attemptId, target.basisDigest, action]);
}
