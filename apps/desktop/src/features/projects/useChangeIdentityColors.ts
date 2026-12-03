import { useCallback, useEffect } from "react";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { ChangeSummary } from "../../types/change";
import { readChangeIdentityColors, recordChangeIdentityColors, saveChangeIdentityColors, type ChangeIdentityColors } from "./changeIdentityColors";

export function useChangeIdentityColors(projectId: string | null): ChangeIdentityColors {
  const workspace = useWorkspaceOwner();
  const colors = useWorkspaceValue(projectId, state => state.identityColors);
  useEffect(() => {
    if (projectId) workspace.publishIdentityColors(projectId, readChangeIdentityColors(projectId));
  }, [workspace, projectId]);
  return colors;
}

export function useRecordChangeIdentityColors(projectId: string | null) {
  const workspace = useWorkspaceOwner();
  return useCallback((changes: readonly Pick<ChangeSummary, "id" | "createdAtMs" | "stage">[]) => {
    if (!projectId || !changes.length) return;
    const current = workspace.read(projectId).identityColors;
    const next = recordChangeIdentityColors(current, changes);
    if (Object.keys(next).length === Object.keys(current).length && Object.entries(next).every(([id, color]) => current[id] === color)) return;
    saveChangeIdentityColors(projectId, next);
    workspace.publishIdentityColors(projectId, next);
  }, [workspace, projectId]);
}
