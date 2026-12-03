import type { AgentPermissionMode } from "../../types/session";

export function resolveAgentPermissionSelection(
  supportedModes: readonly AgentPermissionMode[],
  preferredMode: AgentPermissionMode,
): AgentPermissionMode | null {
  if (supportedModes.includes(preferredMode)) return preferredMode;
  return supportedModes.includes("requestApproval") ? "requestApproval" : null;
}
