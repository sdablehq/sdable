import { spawnSync } from 'node:child_process';
import { logTail } from '@sdable/service-runtime/runtime-log';
import { writeFileSync, readFileSync, mkdirSync, existsSync } from 'node:fs';
import { dirname, join, isAbsolute } from 'node:path';
import { fileURLToPath } from 'node:url';
import { environment } from '@sdable/service-runtime/configuration';
import type { ServiceConfig } from '@sdable/service-runtime/configuration';
import { quote, executionScript } from '@sdable/service-runtime/shell';
import { spawnRegistered, groupMembers, observeResource, stopResource } from '@sdable/service-runtime/process-group';
import { query, ready } from './native.ts';
import type { ServiceRequest } from './native.ts';
import { upsertObservation, replaceObservation, SERVICE_OBSERVATION } from '@sdable/service-runtime/observation';
import type { ServiceObservation } from '@sdable/service-runtime/observation';
import type { ManagedJson } from '@sdable/service-runtime/managed-json';
import { publishBytes } from '@sdable/node-operations/publication';
import { appendHandlingError, errorMessage, hasErrorCode, isCommitUncertain } from '@sdable/node-operations/error-diagnostics';

const bundleRoot = dirname(dirname(fileURLToPath(import.meta.url)));
const nativeHostProtocolVersion = 1;

interface ContainerRequest extends ServiceRequest {
  action: string;
  runtimeRoot: string;
  configuration: ServiceConfig;
  hostKernel?: import('@sdable/service-runtime/request').BundleRequest['hostKernel'];
}

function validKernel(kernel: ContainerRequest['hostKernel']): kernel is NonNullable<ContainerRequest['hostKernel']> {
  return !!kernel && typeof kernel.path === 'string' && isAbsolute(kernel.path) &&
    typeof kernel.sha256 === 'string' && /^[0-9a-f]{64}$/.test(kernel.sha256) &&
    Number.isSafeInteger(kernel.bytes) && kernel.bytes > 0 && kernel.bytes <= 256 * 1024 * 1024;
}

export function probeKernel(runner: string, root: string | undefined, kernel: ContainerRequest['hostKernel']): string | null {
  if (!validKernel(kernel)) return 'Invalid Host kernel material';
  const unavailable = 'Apple container runtime unavailable';
  const reply = spawnSync(runner, ['probe', root ?? '', JSON.stringify(kernel)], {
    encoding: 'utf8', timeout: 5000, killSignal: 'SIGKILL', maxBuffer: 64 * 1024, stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (reply.error || reply.status !== 0) return unavailable;
  try {
    const result: unknown = JSON.parse(reply.stdout);
    return isRecord(result) && result.protocolVersion === nativeHostProtocolVersion && isRecord(result.result) &&
      result.result.ready === true && result.result.kernelReady === true ? null : unavailable;
  } catch {
    return unavailable;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function protocolEndpoint(line: string): string | null {
  try {
    const value: unknown = JSON.parse(line);
    if (!isRecord(value) || value.protocolVersion !== nativeHostProtocolVersion || !isRecord(value.result)) return null;
    return typeof value.result.endpoint === 'string' ? value.result.endpoint : null;
  } catch { return null; }
}

export async function execute(request: ContainerRequest) {
  if (request.action === 'query' || request.action === 'refresh') return query(request);
  if (request.action !== 'start') throw new Error('Unsupported container action');
  mkdirSync(request.runDirectory, { recursive: true });
  const resource = observeResource(request.resourceContext);
  if (resource.phase === 'spawned') {
    const previous = query(request);
    if (previous.state === 'ready') return previous;
    throw new Error('Previous container start is unresolved; query or stop this run before retrying');
  }
  if (resource.phase !== 'prepared') throw new Error('Container resource generation is not prepared');
  const runner = join(bundleRoot, 'preview-host', 'sdable-preview-host');
  if (!existsSync(runner)) throw new Error('Web Preview container runner is unavailable in the installed Bundle');
  const c = request.configuration;
  if (!c.execution.workspaceTarget || !c.execution.imageReference || !c.readiness || c.port === undefined) {
    throw new Error('Container configuration is incomplete');
  }
  const kernel = request.hostKernel;
  if (!validKernel(kernel)) throw new Error('Invalid Host kernel material');
  const spec = {
    kernel,
    protocolVersion: nativeHostProtocolVersion,
    runtimeRoot: request.runtimeRoot, runtimeDirectory: request.runDirectory,
    worktreePath: request.workspace,
    workspaceTarget: c.execution.workspaceTarget,
    workingDirectory: join(c.execution.workspaceTarget, c.workingDirectory), image: c.execution.imageReference,
    command: executionScript({ setup: c.setup, start: c.start,
      directory: join(c.execution.workspaceTarget, c.workingDirectory), phaseFile: '/sdable-runtime/phase',
      environment: { SDABLE_ATTEMPT_DATA_DIR: '/sdable-runtime/data' } }),
    environment: environment(c, request.dependencies ?? []), containerPort: c.port,
    cpus: 2, memoryMiB: 2048, rootfsMiB: 4096, logPath: join(request.runDirectory, 'runtime.log'),
  };
  mkdirSync(join(request.runDirectory, 'data'), { recursive: true });
  writeFileSync(join(request.runDirectory, 'phase'), 'prepare');
  const specPath = join(request.runDirectory, 'container.json');
  publishBytes(specPath, JSON.stringify(spec), { mode: existsSync(specPath) ? 'replace' : 'createNew' });
  const protocolPath = join(request.runDirectory, 'container-protocol.log');
  writeFileSync(protocolPath, '');
  let record: ServiceObservation | undefined;
  let owner: ManagedJson<ServiceObservation> | undefined;
  const command = `exec ${quote(runner)} run ${quote(specPath)}`;
  try {
    await spawnRegistered(command, { cwd: request.workspace, logPath: protocolPath, env: process.env,
      resourceContext: request.resourceContext }, value => {
      record = { ...value, runId: request.runId, ready: false, endpoint: null, shell: '/bin/sh' };
      owner = upsertObservation(join(request.runDirectory, 'observation.json'), SERVICE_OBSERVATION, request.runId, record);
    });
    if (!record || !owner) throw new Error('Container process registration is missing');
    const deadline = Date.now() + c.timeoutSeconds * 1000;
    while (Date.now() < deadline) {
      if (!groupMembers(record).length) throw new Error('Container exited before readiness');
      let endpoint;
      try { endpoint = readFileSync(protocolPath, 'utf8').split('\n').filter(Boolean).map(protocolEndpoint).find(Boolean); }
      catch (error) { if (!hasErrorCode(error, 'ENOENT')) throw error; }
      if (endpoint && await ready(endpoint, c.readiness)) {
        writeFileSync(join(request.runDirectory, 'phase'), 'readiness');
        replaceObservation(owner, { ...record, endpoint, ready: true });
        return { state: 'ready', endpoint, observations: [{ service: request.serviceId, state: 'running' }] };
      }
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error('Container readiness timed out');
  } catch (error) {
    let cleanup;
    try { stopResource(request.resourceContext); } catch (failure) { cleanup = failure; }
    const reported = new Error(`SDABLE_SERVICE_PHASE:${readFileSync(join(request.runDirectory, 'phase'), 'utf8')}\n${errorMessage(error)}\n${logTail(spec.logPath)}\n${logTail(protocolPath)}`, { cause: error });
    if (cleanup) appendHandlingError(reported, cleanup);
    if (isCommitUncertain(error)) Object.assign(reported, { commitUncertain: true });
    throw reported;
  }
}
