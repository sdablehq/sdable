import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';
import { spawnSync } from 'node:child_process';
import { prepareOfflineFixture } from '../fixtures/native/offline-project.mjs';
import { existsSync, mkdirSync, readdirSync, readFileSync, unlinkSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { windowsRootless } from '../../previews/web/src/windows-rootless.ts';
import { isolatedService } from '../../previews/web/src/isolated-service.ts';

const backend = windowsRootless(process.env.SDABLE_TEST_WSL_DISTRO);
const helper = resolve('target/debug/bundle-writer-lock.exe');
const phase = process.argv[2];
const base = phase ? process.argv[3] : realpathSync(mkdtempSync(join(tmpdir(), 'sdable-offline-')));
const root = join(base, 'source'),
  archives = join(base, 'cache'),
  ledger = join(base, 'ledger');
const project = { root, archives, files: ['package.json', 'package-lock.json', 'server.mjs', 'input'] };
const service = isolatedService(backend, ledger, helper);

if (phase === 'recover') {
  const recovered = await service.recoverAfterExit();
  assert.equal(recovered.length, Number(process.argv[4]));
  process.exit(0);
}
if (phase) {
  let checks = 0;
  const engine = (args, input) => {
    if (phase === 'pending' && args[0] === 'info' && ++checks === 2) process.exit(37);
    if (phase === 'staging' && args[0] === 'info') process.exit(37);
    if (phase === 'created' && args[0] === 'start') process.exit(37);
    const result = backend.engine(args, input);
    if (phase === 'stopping' && args.includes('sdable-stop')) process.exit(37);
    if (phase === 'before-cid' && args[0] === 'create') {
      // Simulate the engine commit without the CLI's file or stdout reaching the Host.
      const match = readdirSync(ledger).find(name => {
        const path = join(ledger, name, 'engine.cid');
        return existsSync(path) && readFileSync(path, 'utf8') === result.toString().trim();
      });
      assert.ok(match);
      unlinkSync(join(ledger, match, 'engine.cid'));
      process.exit(37);
    }
    if (phase === 'cid' && args[0] === 'create') process.exit(37);
    if (phase === 'unbound' && args[0] === 'start') process.exit(37);
    return result;
  };
  const id = await isolatedService({ ...backend, engine }, ledger, helper).start(project);
  if (phase === 'stopping') await isolatedService({ ...backend, engine }, ledger, helper).stop(id);
  if (phase === 'running' && (await service.query(id))) process.exit(37);
  throw new Error('Expected injected process exit');
}

function child(phase, count = 0) {
  const result = spawnSync(process.execPath, [import.meta.filename, phase, base, String(count)], {
    timeout: 60000,
    windowsHide: true,
    encoding: 'utf8',
  });
  assert.equal(result.status, phase === 'recover' ? 0 : 37, result.stderr || String(result.error));
}
try {
  mkdirSync(ledger);
  const { marker } = prepareOfflineFixture(base);
  const id = await service.start(project);
  const target = await isolatedService(backend, ledger, helper).query(id);
  assert.ok(target);
  assert.ok(target.instance.probe().toString().includes(marker));
  assert.equal(existsSync(join(root, 'node_modules')), false);
  await service.stop(id);
  assert.equal(await service.query(id), null);
  await service.stop(id);
  console.log('Offline npm ci, new controller, HTTP, idempotent stop passed');
  const loaded = await service.start(project);
  const active = await service.query(loaded);
  // Bound the workload even if the watchdog fails. Never change the PID limit.
  const cid = active.receipt.id;
  try {
    backend.engine([
      'exec',
      cid,
      '/bin/busybox',
      'sh',
      '-c',
      'for i in $(seq 1 24); do /bin/busybox sleep 6 & done; wait',
    ]);
  } catch {
    /* the supervisor terminates this exec as well */
  }
  const deadline = Date.now() + 5000;
  while (
    backend
      .engine(['ps', '-aq', '--filter', 'id=' + cid])
      .toString()
      .trim()
  ) {
    if (Date.now() > deadline) throw new Error('PID watchdog did not terminate saturated service');
    await delay(150);
  }
  // Reproduce a stale listing while the original ID has already disappeared.
  let stale = 3;
  const race = isolatedService({
    ...backend,
    engine(args, input) {
      if (args[0] === 'ps' && stale) {
        stale--;
        return Buffer.from(cid);
      }
      return backend.engine(args, input);
    },
  }, ledger, helper);
  await race.stop(loaded);
  assert.equal(stale, 0);
  await service.stop(loaded);
  console.log('PID pressure caused supervisor exit without a second exec');
  let count = 2;
  child('staging');
  child('recover', count);
  console.log('Unpublished snapshot did not block recovery');
  for (const fault of ['pending', 'before-cid', 'cid', 'created', 'unbound', 'running', 'stopping']) {
    child(fault);
    child('recover', ++count);
    console.log('Fresh controller recovered after ' + fault);
  }
} finally {
  await service.recoverAfterExit();
  rmSync(base, { recursive: true, force: true, maxRetries: 4 });
}
