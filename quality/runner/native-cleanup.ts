import { setInterval as interval } from "node:timers/promises";
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, readFileSync, realpathSync } from "node:fs";
import path from "node:path";

import type { NativeCleanupResult, NativeResourceReceipt, NativeResourceGroup } from "./types.ts";
import { failureMessage, failureProperty } from "../contracts/value.ts";
import { observeResource, stopResource } from '@sdable/service-runtime/process-group';

function groupMembers(group: NativeResourceGroup): number[] {
  const observed = spawnSync('/bin/ps', ['-axo', 'pid=,pgid=,stat=,lstart='], { encoding: 'utf8' });
  if (observed.error || observed.status !== 0) throw new Error('Cannot inspect native test process group');
  const members = observed.stdout.split('\n').map(line => line.trim().split(/\s+/)).filter(parts => parts.length >= 8);
  const recordedStart = group.supervisorStartedAt.trim().split(/\s+/).join(' ');
  if (members.some(parts => Number(parts[0]) === group.supervisorPid && parts.slice(3, 8).join(' ') !== recordedStart)) {
    throw new Error('Native test process PID was reused');
  }
  return members.filter(parts => Number(parts[1]) === group.supervisorPid && !parts[2]?.startsWith('Z')).map(parts => Number(parts[0]));
}

async function stopTestGroup(group: NativeResourceGroup): Promise<void> {
  for (const [signal, timeout] of [['SIGTERM', 3000], ['SIGKILL', 5000]] as const) {
    if (!groupMembers(group).length) return;
    try { process.kill(-group.supervisorPid, signal); }
    catch (error) { if (failureProperty(error, 'code') !== 'ESRCH') throw error; }
    if (!groupMembers(group).length) return;
    const waitSignal = AbortSignal.timeout(timeout);
    try {
      for await (const _tick of interval(50, undefined, { signal: waitSignal })) {
        if (!groupMembers(group).length) return;
      }
    } catch (error) {
      if (!(error instanceof Error && error.name === "AbortError" && waitSignal.aborted && error.cause === waitSignal.reason)) throw error;
    }
  }
  if (groupMembers(group).length) throw new Error('Native test process group remains live');
}

function receiptAt(directory: string, temporaryRoot: string) {
  const file = path.join(directory, "native.json");
  if (!existsSync(file)) return null;
  if (!lstatSync(file).isFile()) throw new Error("Native resource receipt is not a regular file");
  const receipt = JSON.parse(readFileSync(file, "utf8")) as NativeResourceReceipt;
  if (receipt.schemaVersion !== 1 || !Array.isArray(receipt.groups) || !receipt.groups.length) throw new Error("Native resource receipt is incomplete");
  const roles = new Set();
  for (const group of receipt.groups) {
    if (!["node", "cua", "driver"].includes(group.role) || roles.has(group.role) ||
        !Number.isSafeInteger(group.supervisorPid) || group.supervisorPid <= 1 ||
        typeof group.supervisorStartedAt !== "string" || !group.supervisorStartedAt) throw new Error("Native resource group identity is invalid");
    roles.add(group.role);
  }
  if ((receipt.runtimeRoot === undefined) !== (receipt.instanceKey === undefined)) throw new Error("Native Preview identity is partial");
  if (receipt.runtimeRoot !== undefined) {
    if (typeof receipt.runtimeRoot !== "string" || !path.isAbsolute(receipt.runtimeRoot)) throw new Error("Native Preview runtimeRoot is invalid");
    const relative = path.relative(realpathSync(temporaryRoot), realpathSync(receipt.runtimeRoot));
    if (relative === "" || relative.startsWith(`..${path.sep}`) || relative === ".." || path.isAbsolute(relative)) throw new Error("Native Preview runtimeRoot is outside execution temporary storage");
    if (typeof receipt.instanceKey !== "string" || !/^[A-Za-z0-9._:-]+$/.test(receipt.instanceKey)) throw new Error("Native Preview instanceKey is invalid");
    const context = receipt.resourceContext;
    if (context && (typeof context.resourceHostPath !== 'string' || !path.isAbsolute(context.resourceHostPath) ||
        context.resourceTicket?.recordPath !== path.join(receipt.runtimeRoot, 'attempts', receipt.instanceKey, 'resource-owner.json') ||
        typeof context.resourceTicket.generation !== 'string' || !context.resourceTicket.generation)) {
      throw new Error('Native Preview Host resource ticket is missing or mismatched');
    }
  }
  return receipt;
}

async function hostStop(receipt: NativeResourceReceipt & { runtimeRoot: string; instanceKey: string }) {
  const context = receipt.resourceContext;
  if (!context) throw new Error('Native Preview Host resource ticket is missing');
  if (!stopResource(context)) throw new Error('Native Preview Host resource stop remains pending');
  if (observeResource(context).phase !== 'stopped') throw new Error('Native Preview Host resource is not settled');
}

export async function cleanupNativeResources(directory: string, { temporaryRoot, required = false }: { temporaryRoot: string; required?: boolean }): Promise<NativeCleanupResult> {
  let receipt;
  try { receipt = receiptAt(directory, temporaryRoot); }
  catch (error) { return { present: true, complete: false, errors: [failureMessage(error)] }; }
  if (!receipt) return { present: false, complete: !required, errors: required ? ["Native resource receipt missing"] : [] };
  const errors: string[] = [];
  const stop = async (group: NativeResourceGroup) => {
    try { await stopTestGroup(group); }
    catch (error) { errors.push(`${group.role} group cleanup: ${failureMessage(error)}`); }
  };
  for (const group of receipt.groups.filter(item => item.role === "node")) await stop(group);
  if (receipt.runtimeRoot) {
    try { await hostStop({ ...receipt, runtimeRoot: receipt.runtimeRoot!, instanceKey: receipt.instanceKey! }); }
    catch (error) { errors.push(failureMessage(error)); }
  }
  for (const group of receipt.groups.filter(item => item.role !== "node")) await stop(group);
  if (receipt.runtimeRoot && !receipt.groups.some(item => item.role === "node")) errors.push("Native Preview identity lacks Node group registration");
  return { present: true, complete: errors.length === 0, errors, registeredRoles: receipt.groups.map(item => item.role), identityComplete: Boolean(receipt.runtimeRoot && receipt.resourceContext && receipt.groups.some(item => item.role === "cua") && receipt.groups.some(item => item.role === "node")) };
}
