import { parseEnvironment, dependencyReference } from './environment.ts';
import { ConfigurationRejection, validate, template } from './configuration.ts';
import type { ServiceConfig } from './configuration.ts';
import { configurationDescriptor } from './configuration-schema.ts';
import { withRunOperation } from './operation.ts';
import type { BundleRequest, ServiceAdapter, ServiceExecutionRequest } from './request.ts';
export type { BundleRequest, ServiceAdapter, ServiceExecutionRequest } from './request.ts';

export async function execute(request: BundleRequest, adapter?: ServiceAdapter, options: { helperPath?: string } = {}): Promise<unknown> {
  if (request.protocolVersion !== 1) throw new Error('Unsupported Service Bundle protocol');
  async function main(): Promise<unknown> {
    if (request.action === 'templates') {
      if (!['web', 'tauri'].includes(request.bundleId!)) throw new Error(`Unknown Service Bundle ${request.bundleId}`);
      return (request.bundleId === 'tauri' ? ['tauri'] as const : ['backend', 'web'] as const)
        .map(kind => ({ id: kind, name: kind, configuration: template(kind) }));
    }
    if (request.action === 'template') {
      if (!['web', 'tauri'].includes(request.bundleId!)) throw new Error(`Unknown Service Bundle ${request.bundleId}`);
      if ((request.kind === 'tauri') !== (request.bundleId === 'tauri')) throw new Error('Template does not belong to this Bundle');
      return template(request.kind!);
    }
    if (request.action === 'schema') return configurationDescriptor(request.bundleId!);
    if (request.action !== 'validate' && !adapter?.supports(request.action, request.bundleId)) {
      throw new Error(`Unsupported Service Bundle action ${request.action}`);
    }
    const config = request.configuration as ServiceConfig;
    const metadata = validate(config);
    if ((config.kind === 'tauri') !== (request.bundleId === 'tauri')) throw new ConfigurationRejection('Configuration does not belong to this Bundle');
    if (request.action === 'validate') {
      for (const value of Object.values(parseEnvironment(config.environment))) {
        const reference = dependencyReference(value);
        if (reference && request.dependencyIds && !request.dependencyIds.includes(reference.serviceId)) {
          throw new ConfigurationRejection(`Dependency ${reference.serviceId} is not declared`);
        }
      }
      return metadata;
    }
    return adapter!.execute(request as ServiceExecutionRequest);
  }
  return request.runDirectory
    ? withRunOperation(request.runDirectory, main, { runtimeRoot: request.runtimeRoot!, ...options })
    : main();
}
