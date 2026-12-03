import assert from 'node:assert/strict';
import { closeSync, fsyncSync, openSync, readFileSync, realpathSync, renameSync, unlinkSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join } from 'node:path';
import { processIdentity } from '../maintenance/process.ts';
import { observeResource } from '@sdable/service-runtime/process-group';
import type { ResourceContext } from '@sdable/service-runtime/resource-types';
import type { NativeResourceReceipt } from '../runner/types.ts';

function receiptFile(): string {
  const resourceDirectory = process.env.SDABLE_TEST_RESOURCE_DIR;
  assert.ok(resourceDirectory && isAbsolute(resourceDirectory), 'Run resource directory is required for native acceptance');
  return join(realpathSync(resourceDirectory), 'native.json');
}

export function verifyNativeNode(): NativeResourceReceipt {
  const receipt = JSON.parse(readFileSync(receiptFile(), 'utf8')) as NativeResourceReceipt;
  assert.equal(receipt.schemaVersion, 1);
  assert.deepEqual(receipt.groups.map(group => group.role), ['cua', 'node']);
  const identity = processIdentity(process.pid);
  assert.ok(identity, 'Native Node process identity is unavailable');
  assert.equal(receipt.groups[1]!.supervisorPid, identity.pid);
  assert.equal(receipt.groups[1]!.supervisorStartedAt, identity.started);
  return receipt;
}

export function registerNativePreview({
  runtimeRoot, instanceKey, resourceContext,
}: { runtimeRoot: string; instanceKey: string; resourceContext: ResourceContext }): void {
  const prior = verifyNativeNode();
  assert.ok(isAbsolute(runtimeRoot));
  assert.match(instanceKey, /^[A-Za-z0-9._:-]+$/);
  assert.equal(resourceContext.resourceTicket.recordPath,
    join(runtimeRoot, 'attempts', instanceKey, 'resource-owner.json'));
  const owner = observeResource(resourceContext);
  assert.equal(owner.generation, resourceContext.resourceTicket.generation);
  assert.equal(owner.phase, 'prepared');
  const file = receiptFile();
  const next: NativeResourceReceipt = {
    schemaVersion: 1, runtimeRoot, instanceKey, resourceContext, groups: prior.groups,
  };
  const temporary = join(dirname(file), `.native-${process.pid}.tmp`);
  let descriptor;
  try {
    descriptor = openSync(temporary, 'wx', 0o600);
    writeFileSync(descriptor, `${JSON.stringify(next)}\n`);
    fsyncSync(descriptor);
    closeSync(descriptor);
    descriptor = undefined;
    renameSync(temporary, file);
    const parent = openSync(dirname(file), 'r');
    try { fsyncSync(parent); } finally { closeSync(parent); }
  } catch (error) {
    if (descriptor !== undefined) closeSync(descriptor);
    try { unlinkSync(temporary); } catch {  }
    throw error;
  }
}
