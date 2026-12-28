import { requiresListenerIdentity } from './platform.ts';
import { readFileSync, writeFileSync, mkdirSync, existsSync, realpathSync } from 'node:fs';
import { join, relative, isAbsolute } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer, createConnection } from 'node:net';
import { listenerIdentity, spawnRegistered, groupMembers, observeResource, stopResource } from '@sdable/service-runtime/process-group';
import type { ResourceContext } from '@sdable/service-runtime/resource-types';
import { openObservation, upsertObservation, replaceObservation, SERVICE_OBSERVATION } from '@sdable/service-runtime/observation';
import type { ServiceObservation } from '@sdable/service-runtime/observation';
import { logTail } from '@sdable/service-runtime/runtime-log';
import { userShell, loggedServiceCommand, executionScript } from '@sdable/service-runtime/shell';
import { environment, workspaceDirectory } from '@sdable/service-runtime/configuration';
import { appendHandlingError, errorMessage, hasErrorCode, isCommitUncertain } from '@sdable/node-operations/error-diagnostics';
import type { ServiceConfig, ServiceDependency } from '@sdable/service-runtime/configuration';
import type { ManagedJson } from '@sdable/service-runtime/managed-json';

export interface ServiceRequest {
  runDirectory: string;
  runId: string;
  workspace: string;
  serviceId: string;
  dependencies?: ServiceDependency[];
  progressPath?: string;
  resourceContext: ResourceContext;
}

const loggerPath = fileURLToPath(new URL('../../../packages/service-runtime/src/runtime-log.ts', import.meta.url));
const statePath = (request: ServiceRequest): string => join(request.runDirectory, 'observation.json');
function read(request: ServiceRequest): ManagedJson<ServiceObservation> | null {
  try { return openObservation<ServiceObservation>(statePath(request), SERVICE_OBSERVATION, request.runId); }
  catch (error) { if (hasErrorCode(error, 'ENOENT')) return null; throw error; }
}
async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('Service port allocation failed');
  const port = address.port;
  await new Promise<void>((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  return port;
}
export async function ready(endpoint: string, readiness: NonNullable<ServiceConfig['readiness']>): Promise<boolean> {
  if (readiness.kind === 'http') {
    if (!readiness.path) throw new Error('HTTP readiness path is missing');
    try { return (await fetch(new URL(readiness.path, endpoint), { signal: AbortSignal.timeout(750) })).ok; } catch { return false; }
  }
  return new Promise<boolean>(resolve => {
    const url = new URL(endpoint); const socket = createConnection({ host: url.hostname, port: Number(url.port) });
    const done = (value: boolean) => { socket.destroy(); resolve(value); };
    socket.setTimeout(750, () => done(false)); socket.once('error', () => done(false)); socket.once('connect', () => done(true));
  });
}
function ownedListener(request: ServiceRequest, endpoint: string) {
  if (!requiresListenerIdentity) return true;
  const address = new URL(endpoint);
  if (endpoint !== 'http://127.0.0.1:' + address.port) throw new Error('Invalid local service endpoint');
  return listenerIdentity(request, Number(address.port)) !== null;
}
export function query(request: ServiceRequest) {
  const resource = observeResource(request.resourceContext);
  if (resource.phase === 'stopped') {
    return { state: 'stopped', endpoint: null };
  }
  if (resource.phase === 'spawned' && !resource.members.length) {
    return { state: 'stopping', endpoint: null };
  }
  const state = read(request)?.snapshot().data;
  const current = state?.resourceContext.resourceTicket.generation === request.resourceContext.resourceTicket.generation
    ? state : null;
  if (current && current.runId !== request.runId) throw new Error('Bundle run identity mismatch');
  const ready = resource.phase === 'spawned' && !!current?.ready && !!current.endpoint && ownedListener(request, current.endpoint);
  return { state: ready ? 'ready' : 'starting', endpoint: ready ? current?.endpoint ?? null : null,
    phase: existsSync((request.progressPath ?? join(request.runDirectory, 'phase')))
      ? readFileSync((request.progressPath ?? join(request.runDirectory, 'phase')), 'utf8') : 'prepare' };
}
export async function stop(request: ServiceRequest, { force = true }: { force?: boolean } = {}) {
  const state = read(request)?.snapshot().data;
  if (state && state.runId !== request.runId) throw new Error('Bundle run identity mismatch');
  if (!stopResource(request.resourceContext, force)) return { state: 'stopping', endpoint: state?.endpoint ?? null };
  return { state: 'stopped', endpoint: null };
}
export async function start(request: ServiceRequest, config: ServiceConfig) {
  if (!config.readiness) throw new Error('Service readiness is required');
  mkdirSync(request.runDirectory, { recursive: true });
  const resource = observeResource(request.resourceContext);
  if (resource.phase === 'spawned') {
    const previous = query(request);
    if (previous.state === 'ready') return previous;
    throw new Error('Previous start is unresolved; query or stop this run before retrying');
  }
  if (resource.phase !== 'prepared') throw new Error('Preview resource generation is not prepared');
  const workspace = realpathSync(request.workspace);
  const directory = realpathSync(workspaceDirectory(workspace, config.workingDirectory));
  if (relative(workspace, directory).startsWith('..') || isAbsolute(relative(workspace, directory))) throw new Error('Service working directory escapes workspace through a symlink');
  const shell = userShell();
  const port = await freePort();
  const endpoint = `http://127.0.0.1:${port}`;
  const variables: Record<string, string> = { ...environment(config, request.dependencies ?? []), PORT: String(port), SDABLE_ATTEMPT_DATA_DIR: join(request.runDirectory, 'data') };
  variables.HOST ??= '127.0.0.1';
  mkdirSync(join(request.runDirectory, 'data'), { recursive: true });
  const script = executionScript({ setup: config.setup, start: config.start, directory, environment: variables, phaseFile: (request.progressPath ?? join(request.runDirectory, 'phase')) });
  writeFileSync((request.progressPath ?? join(request.runDirectory, 'phase')), 'prepare');
  const logPath = join(request.runDirectory, 'runtime.log');
  const command = loggedServiceCommand(loggerPath, logPath, shell, script);
  let record: ServiceObservation | undefined;
  let owner: ManagedJson<ServiceObservation> | undefined;
  try {
    await spawnRegistered(command, { cwd: workspace, logPath, env: { ...process.env, SHELL: shell }, resourceContext: request.resourceContext }, value => {
      record = { ...value, runId: request.runId, endpoint, shell, ready: false };
      owner = upsertObservation(statePath(request), SERVICE_OBSERVATION, request.runId, record);
    });
    if (!record || !owner) throw new Error('Service process registration is missing');
    const deadline = Date.now() + config.timeoutSeconds * 1000;
    while (Date.now() < deadline) {
      if (!groupMembers(record).length) throw new Error(`Service exited during ${readFileSync((request.progressPath ?? join(request.runDirectory, 'phase')), 'utf8')}`);
      if (ownedListener(request, endpoint) && await ready(endpoint, config.readiness) && ownedListener(request, endpoint)) {
        writeFileSync(request.progressPath ?? join(request.runDirectory, 'phase'), 'readiness');
        replaceObservation(owner, { ...record, ready: true });
        return { state: 'ready', endpoint, phase: 'readiness', observations: [{ service: request.serviceId, state: 'running' }] };
      }
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error(`Service timed out during ${readFileSync((request.progressPath ?? join(request.runDirectory, 'phase')), 'utf8')}`);
  } catch (error) {
    let cleanup;
    try { stopResource(request.resourceContext); } catch (failure) { cleanup = failure; }
    const reported = new Error(`SDABLE_SERVICE_PHASE:${readFileSync((request.progressPath ?? join(request.runDirectory, 'phase')), 'utf8')}\n${errorMessage(error)}\n${logTail(logPath)}${cleanup ? `\nCleanup failed: ${errorMessage(cleanup)}` : ''}`, { cause: error });
    if (cleanup) appendHandlingError(reported, cleanup);
    if (isCommitUncertain(error)) Object.assign(reported, { commitUncertain: true });
    throw reported;
  }
}
