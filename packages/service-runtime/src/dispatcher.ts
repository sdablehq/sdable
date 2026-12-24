import { basename, isAbsolute, join } from 'node:path';
import { ConfigurationRejection, legacyConfiguration } from './configuration.ts';
import type { ServiceConfig } from './configuration.ts';
import { runComponent } from './run-path.ts';
import { withRunOperation } from './operation.ts';
import type { RunDirectoryAuthorization } from './operation.ts';
import type { ResourceContext } from './resource-types.ts';
import type { BundleRequest, ServiceAdapter, ServiceExecutionRequest } from './request.ts';
export type { BundleRequest, ServiceAdapter, ServiceExecutionRequest } from './request.ts';

export interface RunAuthorization extends RunDirectoryAuthorization {
  readonly runId: string;
  readonly workspace: string;
  readonly resourceContext: ResourceContext;
}

export async function execute<C extends { kind: string } = ServiceConfig>(
  request: BundleRequest<C>,
  adapter?: ServiceAdapter<C>,
  options: { helperPath?: string; authorization?: RunAuthorization } = {},
): Promise<unknown> {
  if (request.protocolVersion !== 1) throw new Error('Unsupported Service Bundle protocol');
  async function main(): Promise<unknown> {
    const definition = adapter?.configuration ?? legacyConfiguration(request.bundleId);
    if (request.bundleId !== definition.bundleId) throw new Error('Configuration does not belong to this Bundle');
    if (request.action === 'templates') {
      return definition.kinds.map(kind => ({ id: kind, name: kind, configuration: definition.template(kind) }));
    }
    if (request.action === 'template') {
      if (!request.kind || !definition.kinds.includes(request.kind)) throw new Error('Template does not belong to this Bundle');
      return definition.template(request.kind);
    }
    if (request.action === 'schema') return definition.schema();
    if (request.action !== 'validate' && !adapter?.supports(request.action, request.bundleId)) {
      throw new Error(`Unsupported Service Bundle action ${request.action}`);
    }
    const metadata = definition.validate(request.configuration, request.action === 'validate' ? request.dependencyIds : undefined);
    if (!request.configuration || !definition.kinds.includes(request.configuration.kind)) {
      throw new ConfigurationRejection('Configuration does not belong to this Bundle');
    }
    if (request.action === 'validate') return metadata;
    if (!request.runDirectory && request.action !== 'integration' && request.action !== 'probe') {
      throw new Error('Preview execution requires an authorized Run directory');
    }
    return adapter!.execute(request as ServiceExecutionRequest<C>);
  }

  const { runtimeRoot, runDirectory, runId, resourceContext, progressPath } = request;
  const { authorization } = options;
  if (runDirectory === undefined && !authorization && !runId && !resourceContext && !progressPath) return main();
  if (!runtimeRoot || !runDirectory || runDirectory === runtimeRoot || !runId?.trim() ||
      (!authorization && basename(runDirectory) !== runComponent(runId)) ||
      (progressPath !== undefined && progressPath !== join(runDirectory, 'phase'))) {
    throw new Error('Invalid Preview Run directory or identity');
  }
  const ticket = resourceContext?.resourceTicket;
  if (resourceContext && (!ticket?.generation?.trim() || ticket.recordPath !== join(runDirectory, 'resource-owner.json'))) {
    throw new Error('Preview resource ticket does not belong to this Run');
  }
  if (authorization && (authorization.runId !== runId || !ticket || !isAbsolute(authorization.workspace) ||
      authorization.workspace !== request.workspace ||
      authorization.resourceContext.resourceHostPath !== resourceContext?.resourceHostPath ||
      authorization.resourceContext.resourceTicket.recordPath !== ticket.recordPath ||
      authorization.resourceContext.resourceTicket.generation !== ticket.generation)) {
    throw new Error('Preview Run authorization does not match its resource ticket');
  }
  return withRunOperation(runDirectory, main, { ...options, runtimeRoot });
}
