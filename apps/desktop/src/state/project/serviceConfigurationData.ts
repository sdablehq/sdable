import type { ChangeRuntimeSelection, ProjectServiceDefinition, ProjectServiceReadiness, TauriPreviewIntegrationPlan } from "../../types/runtime";
import type { WorkspacePreparationSettings } from "../../types/workspacePreparation";

export type ConfigurationRead<T> = { value: T | null; loaded: boolean; loading: boolean; error: unknown };
export type ConfigurationOperation = { pending: boolean; error: unknown; uncertain: boolean };
export type ServiceConfigurationData = {
  services: ConfigurationRead<ProjectServiceDefinition[]>;
  targets: ConfigurationRead<string[]>;
  workspace: ConfigurationRead<WorkspacePreparationSettings>;
  selections: Record<string, ConfigurationRead<ChangeRuntimeSelection>>;
  readiness: ConfigurationRead<ProjectServiceReadiness[]>;
  integrations: Record<string, ConfigurationRead<TauriPreviewIntegrationPlan>>;
  operations: Record<string, ConfigurationOperation>;
};
export const emptyConfigurationRead: ConfigurationRead<never> = { value: null, loaded: false, loading: false, error: null };
export const idleConfigurationOperation: ConfigurationOperation = { pending: false, error: null, uncertain: false };
export function createServiceConfigurationData(): ServiceConfigurationData {
  return { services: { ...emptyConfigurationRead }, targets: { ...emptyConfigurationRead }, workspace: { ...emptyConfigurationRead }, selections: {}, readiness: { ...emptyConfigurationRead }, integrations: {}, operations: {} };
}
