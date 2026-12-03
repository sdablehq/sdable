import { randomUUID } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { ResourceContext, ResourceTicket } from '@sdable/service-runtime/resource-types';

export function prepareResourceFromHost({
  runtimeRoot, workspace, attemptId, serviceId, resourceHostPath,
  runtimeRevision = 1, runGeneration = `test-${randomUUID()}`,
}: {
  runtimeRoot: string; workspace: string; attemptId: string; serviceId: string;
  resourceHostPath: string; runtimeRevision?: number; runGeneration?: string;
}): { runDirectory: string; context: ResourceContext } {
  if (!existsSync(resourceHostPath)) throw new Error(`Built Preview resource Host is required: ${resourceHostPath}`);
  const runDirectory = join(runtimeRoot, 'attempts', `${attemptId}::${serviceId}`);
  const scope = {
    recordPath: join(runDirectory, 'resource-owner.json'), runDirectory, workspace,
    projectId: 'test-project', attemptId, serviceId, runtimeRevision,
    orchestrationDirectory: null, runGeneration,
  };
  const result = spawnSync(resourceHostPath, ['--sdable-resource-cli'], {
    input: JSON.stringify({ protocolVersion: 1, action: 'prepare', scope }),
    encoding: 'utf8', timeout: 10_000,
  });
  if (result.error || result.status !== 0) {
    throw new Error(`Host resource prepare failed: ${result.error?.message ?? result.stdout ?? result.stderr}`);
  }
  const envelope = JSON.parse(result.stdout) as { protocolVersion?: unknown; result?: ResourceTicket };
  if (envelope.protocolVersion !== 1 || envelope.result?.recordPath !== scope.recordPath || !envelope.result.generation) {
    throw new Error('Host resource prepare returned a mismatched ticket');
  }
  return { runDirectory, context: { resourceHostPath, resourceTicket: envelope.result } };
}
