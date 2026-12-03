import type { ResourceContext } from './resource-types.ts';
import type { ServiceConfig, ServiceDependency } from './configuration.ts';

export interface BundleRequest {
  protocolVersion?: number;
  resourceContext?: ResourceContext;
  action: string;
  bundleId?: string;
  kind?: ServiceConfig['kind'];
  configuration?: ServiceConfig;
  arguments?: Record<string, unknown>;
  progressPath?: string;
  runtimeRoot?: string;
  runId?: string;
  workspace?: string;
  runDirectory?: string;
  serviceId?: string;
  dependencies?: ServiceDependency[];
  dependencyIds?: string[];
}

export type ServiceExecutionRequest = BundleRequest & {
  resourceContext: ResourceContext;
  runtimeRoot: string;
  configuration: ServiceConfig;
  runDirectory: string;
  runId: string;
  workspace: string;
  serviceId: string;
};

export interface ServiceAdapter {
  supports(action: string, bundleId: string | undefined): boolean;
  execute(request: ServiceExecutionRequest): Promise<unknown>;
}
