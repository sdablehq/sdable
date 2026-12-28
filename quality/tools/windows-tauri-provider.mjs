// Exercise real Service Bundle dispatch, with an independent Host Job ticket.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { runComponent } from '@sdable/service-runtime/run-path';
import { template } from '@sdable/service-runtime/configuration';
import { observeResource, stopResource } from '@sdable/service-runtime/process-group';
import { pathToFileURL } from 'node:url';

assert.equal(process.platform, 'win32');
const host = resolve('target/debug/sdable-desktop.exe');
const probe = resolve('target/debug/examples/windows-preview-probe.exe');
const helperPath = resolve('target/debug/bundle-writer-lock.exe');
const caller = process.argv[2] ? JSON.parse(process.argv[2]) : null;
const { execute } = caller
  ? await import(pathToFileURL(join(process.env.SDABLE_TEST_CUA_ROOT, 'service-bundle', 'entry.mjs')).href)
  : await import('../../previews/tauri/src/service-entry.ts');
const base = caller?.base ?? realpathSync(mkdtempSync(join(tmpdir(), 'sdable-provider-')));
const runtimeRoot = join(base, 'runtime');
const workspace = caller?.workspace ?? join(base, 'workspace');
if (!caller) mkdirSync(workspace);
const runId = caller?.runId ?? 'attempt::tauri';
const runDirectory = join(runtimeRoot, 'attempts', runComponent(runId));
const configuration = template('tauri');
configuration.setup = ':';
const quote = (p) => "'" + p.replaceAll('\\', '/').replaceAll("'", "'\\''") + "'";
configuration.start =
  'export WEBVIEW2_USER_DATA_FOLDER=' + quote(join(base, 'probe-webview')) + '; exec ' + quote(probe);
configuration.timeoutSeconds = 30;
const scope = {
  projectId: 'fixture',
  serviceId: 'tauri',
  attemptId: 'attempt',
  runtimeRevision: 1,
  runGeneration: randomUUID(),
  workspace,
  runDirectory,
  recordPath: join(runDirectory, 'resource-owner.json'),
};
const ticket =
  caller?.ticket ??
  JSON.parse(
    execFileSync(host, ['--sdable-resource-cli'], {
      input: JSON.stringify({ protocolVersion: 1, action: 'prepare', scope }),
      timeout: 15000,
      windowsHide: true,
    }),
  ).result;
const resourceContext = { resourceHostPath: host, resourceTicket: ticket };
const request = {
  protocolVersion: 1,
  bundleId: 'tauri',
  configuration,
  runId,
  workspace,
  runtimeRoot,
  runDirectory,
  resourceContext,
  serviceId: 'tauri',
};
const call = async (action, extra = {}) => {
  if (!caller) return execute({ ...request, action, ...extra }, undefined, { helperPath });
  const reply = spawnSync(
    host,
    [
      '--sdable-web-contract',
      process.execPath,
      join(process.env.SDABLE_TEST_CUA_ROOT, 'service-bundle', 'entry.mjs'),
    ],
    {
      input: JSON.stringify({ ...request, action, ...extra }),
      timeout: 42000,
      encoding: 'utf8',
      windowsHide: true,
    },
  );
  if (!reply.stdout) throw new Error(reply.stderr || String(reply.error));
  const result = JSON.parse(reply.stdout);
  if (reply.status !== 0 || result.error) throw new Error(JSON.stringify(result.error));
  return result.result;
};
try {
  assert.equal((await call('probe')).ready, true);
  const start = await call('start');
  assert.equal(start.state, 'ready');
  assert.equal((await call('query')).endpoint, start.endpoint);
  assert.equal((await call('start')).nativeSurfaceRef, start.nativeSurfaceRef);
  const identity = await call('nativeScope');
  assert.equal(realpathSync(identity.executablePath), realpathSync(probe));
  assert.equal('pid:' + identity.pid, start.nativeSurfaceRef);
  assert.equal((await call('present')).nativeSurfaceRef, start.nativeSurfaceRef);
  await assert.rejects(
    call('nativeScope', {
      resourceContext: { ...resourceContext, resourceTicket: { ...ticket, generation: '1:' + randomUUID() } },
    }),
    /generation changed/,
  );
  for (const action of ['capture', 'nativeTool', 'computer'])
    await assert.rejects(call(action), /private Host/);
  await call('releaseComputer');
  if (caller) console.log(JSON.stringify({ identity, port: Number(new URL(start.endpoint).port) }));
  else
    console.log('Tauri provider started and queried a registered window, refused stale and unleased calls');
} finally {
  if (!caller) {
    assert.ok(stopResource(resourceContext));
    assert.equal(observeResource(resourceContext).members.length, 0);
    rmSync(base, { recursive: true, force: true, maxRetries: 6 });
  }
}
