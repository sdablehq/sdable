import type { ResourceContext } from './resource-types.ts';
import type { ServiceConfig, ServiceDependency } from './configuration.ts';

export interface BundleRequest<C extends { kind: string } = ServiceConfig> {
  protocolVersion?: number;
  resourceContext?: ResourceContext;
  hostKernel?: { path: string; sha256: string; bytes: number };
  action: string;
  bundleId?: string;
  kind?: C['kind'];
  configuration?: C;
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

export type ServiceExecutionRequest<C extends { kind: string } = ServiceConfig> = BundleRequest<C> & {
  resourceContext: ResourceContext;
  runtimeRoot: string;
  configuration: C;
  runDirectory: string;
  runId: string;
  workspace: string;
  serviceId: string;
};

export interface BundleConfiguration {
  readonly bundleId: string;
  readonly kinds: readonly string[];
  template(kind: string): unknown;
  schema(): unknown;
  validate(configuration: unknown, dependencyIds?: readonly string[]): unknown;
}

export interface ServiceAdapter<C extends { kind: string } = ServiceConfig> {
  configuration?: BundleConfiguration;
  supports(action: string, bundleId: string | undefined): boolean;
  execute(request: ServiceExecutionRequest<C>): Promise<unknown>;
}
