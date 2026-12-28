import { lstatSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import { execute as dispatch, type RunAuthorization } from '@sdable/service-runtime/dispatcher';
import { observeResource } from '@sdable/service-runtime/process-group';
import type { BundleRequest, ServiceAdapter } from '@sdable/service-runtime/request';
import type { OfflineProject } from './isolated-project.ts';
import type { isolatedService } from './isolated-service.ts';

type Configuration = { kind: 'web'; execution: { kind: 'windowsIsolated' } };
type Service = ReturnType<typeof isolatedService>;

export function readIsolatedGeneration(directory: string, ticket: string, workspace: string, runId: string) {
  const record = join(directory, 'offline-node.json');
  const file = lstatSync(record, { throwIfNoEntry: false });
  if (!file) return null;
  if (!file.isFile() || file.nlink !== 1 || file.size > 8192)
    throw new Error('Invalid isolated service record');
  const saved = JSON.parse(readFileSync(record, 'utf8'));
  if (
    saved.ticket !== ticket ||
    saved.workspace !== workspace ||
    saved.runId !== runId ||
    typeof saved.generation !== 'string' ||
    !/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(saved.generation)
  )
    throw new Error('Mismatched isolated service owner');
  // A published service can never be reconciled by a pending or missing snapshot.
  const instance = join(directory, 'ledger', 'instance-' + saved.generation);
  if (!lstatSync(instance).isDirectory()) throw new Error('Invalid published isolation directory');
  const receipt = join(instance, 'isolation-bound.json');
  const meta = lstatSync(receipt);
  if (!meta.isFile() || meta.nlink !== 1 || meta.size > 65536 ||
      JSON.parse(readFileSync(receipt, 'utf8')).generation !== saved.generation)
    throw new Error('Invalid published isolation receipt');
  return saved.generation as string;
}

// Only a provisioned Host worker may construct this adapter. The service,
// dependency store and file selection never come from Bundle request JSON.
// Browser transport stays inside this worker and is never serialized.
export function isolatedAdapter(
  service: Service,
  project: OfflineProject,
  authorization: RunAuthorization,
  helperPath: string,
  ownerDirectory: string,
) {
  const { resourceContext, workspace, runId } = authorization;
  const ticket = resourceContext.resourceTicket.generation;
  const record = join(ownerDirectory, 'offline-node.json');
  function verifyOwner() {
    const owner = observeResource(resourceContext);
    if (
      process.platform !== 'win32' ||
      project.root !== workspace ||
      owner.phase !== 'spawned' ||
      owner.generation !== ticket ||
      !owner.members.some((member) => member.pid === process.pid)
    )
      throw new Error('Inactive isolated service owner');
  }
  const current = () => readIsolatedGeneration(ownerDirectory, ticket, workspace, runId);
  const adapter: ServiceAdapter<Configuration> = {
    configuration: {
      bundleId: 'web',
      kinds: ['web'],
      template() {
        throw new Error('Host-only service');
      },
      schema() {
        throw new Error('Host-only service');
      },
      validate(value) {
        const config = value as Configuration;
        if (
          config?.kind !== 'web' ||
          config.execution?.kind !== 'windowsIsolated' ||
          Object.keys(config).length !== 2 ||
          Object.keys(config.execution).length !== 1
        )
          throw new Error('Unsupported isolated configuration');
        return {};
      },
    },
    supports: (action) => ['start', 'query', 'refresh', 'stop'].includes(action),
    async execute(request) {
      verifyOwner();
      const generation = current();
      if (request.action === 'start') {
        if (generation) throw new Error('This isolated resource generation has already started');
        const created = await service.start(project);
        try {
          verifyOwner();
          publishBytes(record, JSON.stringify({ ticket, workspace, runId, generation: created }), {
            mode: 'createNew',
          });
          return { status: 'running' };
        } catch (error) {
          try {
            await service.stop(created);
          } catch (cleanup) {
            throw new AggregateError([error, cleanup], 'Preserved failed isolated service');
          }
          throw error;
        }
      }
      if (!generation) return { status: 'stopped' };
      if (request.action === 'stop') {
        await service.stop(generation);
        return { status: 'stopped' };
      }
      const target = await service.query(generation);
      verifyOwner();
      return { status: target ? 'running' : 'stopped' };
    },
  };
  return {
    execute(request: BundleRequest<Configuration>) {
      if (!adapter.supports(request.action, request.bundleId)) throw new Error('Unsupported isolated action');
      return dispatch(request, adapter, { authorization, helperPath });
    },
    async browserTarget() {
      verifyOwner();
      const generation = current();
      if (!generation) throw new Error('No isolated target');
      const target = await service.query(generation);
      verifyOwner();
      if (!target) throw new Error('Isolated service stopped');
      return target;
    },
  };
}
