import type { ChangeRuntimeSummary } from "../../types/projection";

export function changeActivityPresentation(runtime: Pick<ChangeRuntimeSummary, "integrity" | "state"> | null | undefined): "running" | "attention" | null {
  if (!runtime || runtime.integrity.status !== "healthy" || runtime.state.stage !== "running") return null;
  return runtime.state.notices[0] ?? null;
}
