import { spawnSync } from 'node:child_process';
import { appendHandlingError } from '@sdable/node-operations/error-diagnostics';

import type { ResourceContext } from './resource-types.ts';

export interface ProcessGroupRecord {
  supervisorPid: number;
  supervisorStartedAt: string;
  resourceContext: ResourceContext;
}

export interface ProcessMember {
  pid: number;
  group: number;
  status: string;
  started: string;
}

export interface OwnerView {
  generation: string;
  phase: 'prepared' | 'spawned' | 'stopped';
  members: ProcessMember[];
}

export function observeResource(context: ResourceContext): OwnerView {
  return call<OwnerView>(context, { action: 'observe' });
}

export function stopResource(context: ResourceContext, force = true): boolean {
  const result = call<{ stopped: boolean }>(context, { action: 'stop', force });
  if (typeof result.stopped !== 'boolean') throw new Error('Invalid Preview resource Host stop result');
  return result.stopped;
}

function call<T>(context: ResourceContext, request: Record<string, unknown>): T {
  if (!context.resourceHostPath || !context.resourceTicket?.recordPath || !context.resourceTicket.generation) {
    throw new Error('Preview resource Host context is missing');
  }
  const result = spawnSync(context.resourceHostPath, ['--sdable-resource-cli'], {
    input: JSON.stringify({ protocolVersion: 1, ticket: context.resourceTicket, ...request }),
    encoding: 'utf8', timeout: request.action === 'stop' ? 30000 : 10000, maxBuffer: 1024 * 1024,
  });
  if (result.error) throw new Error(`Preview resource Host call failed: ${result.error.message}`, { cause: result.error });
  let envelope: { protocolVersion?: unknown; result?: unknown; error?: unknown };
  try { envelope = JSON.parse(result.stdout) as typeof envelope; }
  catch (error) { throw new Error(`Invalid Preview resource Host response: ${result.stderr}`, { cause: error }); }
  if (envelope.protocolVersion !== 1) throw new Error('Preview resource Host protocol mismatch');
  if (envelope.error && typeof envelope.error === 'object' && 'code' in envelope.error &&
      'data' in envelope.error && 'message' in envelope.error) {
    const failure = envelope.error as { code: number; data: Record<string, unknown>; message: string };
    const detail = typeof failure.data.technicalDetail === 'string' ? failure.data.technicalDetail : failure.message;
    throw Object.assign(new Error(detail), {
      code: failure.code, data: failure.data,
      errorId: typeof failure.data.errorId === 'string' ? failure.data.errorId : undefined,
    });
  }
  if (result.status !== 0 || envelope.result === undefined) throw new Error(`Preview resource Host call failed: ${result.stderr}`);
  return envelope.result as T;
}

function context(record: ProcessGroupRecord): ResourceContext {
  if (!record.resourceContext) throw new Error('Preview resource Host ownership is missing');
  return record.resourceContext;
}

export function processIdentity(pid: number): { pid: number; started: string } | null {
  const result = spawnSync('/bin/ps', ['-p', String(pid), '-o', 'pid=,stat=,lstart='], { encoding: 'utf8' });
  if (result.status === 1 && !result.stdout.trim()) return null;
  if (result.error || result.status !== 0) throw new Error(`Could not inspect Preview process: ${result.error?.message ?? result.stderr}`);
  const fields = result.stdout.trim().split(/\s+/);
  if (fields.length < 7 || fields[1]?.startsWith('Z')) return null;
  return { pid: Number(fields[0]), started: fields.slice(2, 7).join(' ') };
}

export function groupMembers(record: ProcessGroupRecord): ProcessMember[] {
  const view = observeResource(context(record));
  if (view.generation !== record.resourceContext.resourceTicket.generation || !Array.isArray(view.members)) {
    throw new Error('Preview resource Host observation identity changed');
  }
  return view.members;
}

export async function stopProcessGroup(
  record: ProcessGroupRecord,
  { force = true }: { termMs?: number; killMs?: number; force?: boolean } = {},
): Promise<boolean> {
  return stopResource(context(record), force);
}

export async function spawnRegistered(
  command: string,
  options: { cwd: string; env: NodeJS.ProcessEnv; logPath: string; resourceContext: ResourceContext },
  register: (record: ProcessGroupRecord) => void,
): Promise<{ record: ProcessGroupRecord }> {
  const identity = call<{ supervisorPid: number; supervisorStartedAt: string }>(
    options.resourceContext,
    { action: 'spawnProcess', command, cwd: options.cwd,
      env: Object.entries(options.env).filter((entry): entry is [string, string] => typeof entry[1] === 'string'),
      logPath: options.logPath },
  );
  const record: ProcessGroupRecord = {
    supervisorPid: identity.supervisorPid,
    supervisorStartedAt: identity.supervisorStartedAt,
    resourceContext: options.resourceContext,
  };
  try { register(record); }
  catch (error) {
    try { await stopProcessGroup(record); }
    catch (cleanup) { throw appendHandlingError(error, cleanup); }
    throw error;
  }
  return { record };
}
