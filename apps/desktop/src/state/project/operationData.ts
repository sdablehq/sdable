import type { ChangeLifecycleOperationMap } from "../../features/projects/changeLifecycle";
import type { PreviewActivity } from "../../types/runtime";
import type { Change } from "../../types/change";
import type { PrincipleRecord } from "../../types/semantics";
import type { StartupCheckPresentation } from "../../features/projects/startupChecks";

export type ProjectOperations = {
  changes: ChangeLifecycleOperationMap;
  tasks: Record<string, { pending: boolean; error: unknown }>;
  activities: Record<string, PreviewActivity>;
  startupChecks: Record<string, { revision: number; value: StartupCheckPresentation | null }>;
  receipts: Record<string, { kind: "change"; value: Change } | { kind: "principle"; value: PrincipleRecord } | { kind: "deleted" }>;
};
export function createProjectOperations(): ProjectOperations {
  return { changes: {}, tasks: {}, activities: {}, startupChecks: {}, receipts: {} };
}
