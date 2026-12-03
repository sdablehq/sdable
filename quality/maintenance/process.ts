import { setInterval as interval } from "node:timers/promises";
import { spawnSync } from 'node:child_process';
import { failureProperty } from '../contracts/value.ts';

export interface MaintenanceProcess { supervisorPid: number; supervisorStartedAt: string }

function processes() {
  const result = spawnSync('/bin/ps', ['-axo', 'pid=,pgid=,stat=,lstart='], { encoding: 'utf8' });
  if (result.error || result.status !== 0) throw new Error(`Cannot inspect maintenance processes: ${result.error?.message ?? result.stderr}`);
  return result.stdout.split('\n').map(line => line.trim().split(/\s+/)).filter(parts => parts.length >= 8);
}

export function processIdentity(pid: number): { pid: number; started: string } | null {
  const entry = processes().find(parts => Number(parts[0]) === pid);
  return entry && !entry[2]?.startsWith('Z') ? { pid, started: entry.slice(3, 8).join(' ') } : null;
}

function members(identity: MaintenanceProcess): number[] {
  const all = processes();
  if (all.some(parts => Number(parts[0]) === identity.supervisorPid && parts.slice(3, 8).join(' ') !== identity.supervisorStartedAt)) {
    throw new Error('Maintenance process PID was reused');
  }
  return all.filter(parts => Number(parts[1]) === identity.supervisorPid && !parts[2]?.startsWith('Z')).map(parts => Number(parts[0]));
}

export async function stopMaintenanceGroup(identity: MaintenanceProcess): Promise<void> {
  for (const [signal, timeout] of [['SIGTERM', 3000], ['SIGKILL', 5000]] as const) {
    if (!members(identity).length) return;
    try { process.kill(-identity.supervisorPid, signal); }
    catch (error) { if (failureProperty(error, 'code') !== 'ESRCH') throw error; }
    if (!members(identity).length) return;
    const waitSignal = AbortSignal.timeout(timeout);
    try {
      for await (const _tick of interval(50, undefined, { signal: waitSignal })) {
        if (!members(identity).length) return;
      }
    } catch (error) {
      if (!(error instanceof Error && error.name === "AbortError" && waitSignal.aborted && error.cause === waitSignal.reason)) throw error;
    }
  }
  if (members(identity).length) throw new Error('Maintenance process group remains live');
}
