import type { StartupDiagnostic } from "../types/startup";

export type FailureSeverity = "error" | "warning";

const optionalCommands = new Set([
  "start_workspace_agent_discovery", "refresh_agent_models",
  "get_agent_catalog", "get_agent_configuration", "get_agent_intents",
  "get_node_runtime_status", "get_agent_permission_attention", "check_agent_runtime",
  "discover_agent_connection_sources",
  "check_app_update", "get_app_update", "get_agent_connector_updates", "check_agent_connector_updates",
  "check_preview_bundles", "list_preview_bundles", "check_tilt", "list_tilt",
  "get_preview_activity", "read_attempt_service_logs", "read_host_diagnostics", "list_agent_events",
]);

export function commandFailureSeverity(command: string): FailureSeverity {
  return optionalCommands.has(command) ? "warning" : "error";
}

const optionalStartupComponents = new Set([
  "agentModelDiscovery", "agentMetadata", "agents", "agentIntents", "agentConnectionFirstDiscovery",
  "agentAvailability", "nodeRuntime", "preferences", "preview-bundles",
]);

const supervisionFailures = new Set(["startup.panic", "hostTaskPanicked", "hostTaskSupervisionFailed"]);

export function failureNeedsError(scenario: string | null, hasHandlingFailure: boolean): boolean {
  return hasHandlingFailure || (scenario !== null && supervisionFailures.has(scenario));
}

export function startupFailureSeverity(diagnostic: StartupDiagnostic): FailureSeverity {
  if (failureNeedsError(diagnostic.scenario, false)) return "error";
  return optionalStartupComponents.has(diagnostic.component) ? "warning" : "error";
}
