import assert from 'node:assert/strict';
import { test, beforeAll } from 'vitest';
import { mkdtempSync, rmSync, existsSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import type { TestContext } from 'vitest';
import { pathToFileURL } from 'node:url';
import { withRunOperation } from '@sdable/service-runtime/operation';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import { stageWebService } from '../../../../previews/web/scripts/composition.ts';

const rootPath = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
beforeAll(() => {
  if (!process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK) {
    execFileSync('cargo', ['build', '-p', 'sdable-core', '--bin', 'bundle-writer-lock'], { cwd: rootPath, stdio: 'pipe' });
  }
}, 120_000);
const helperPath = process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK ?? join(process.env.CARGO_TARGET_DIR ?? join(rootPath, 'target'), 'debug/bundle-writer-lock');
const options = { helperPath };

function fixture(t: TestContext): string {
  const root = mkdtempSync(join(tmpdir(), 'sdable-operation-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  return root;
}
test('query and present serialize without replay while other instances remain independent', { timeout: 60_000 }, async t => {
  const root = fixture(t);
  const calls: string[] = [];
  let finish: () => void = () => assert.fail('query completion resolver was not installed');
  let started: () => void = () => assert.fail('query acquisition resolver was not installed');
  const acquired = new Promise<void>(resolve => { started = resolve; });
  const first = withRunOperation(root, async () => {
    calls.push('query');
    started();
    await new Promise<void>(resolve => { finish = resolve; });
    calls.push('queried');
  }, options);
  await acquired;
  const second = withRunOperation(root, async () => { calls.push('present'); return 'shown'; }, options);
  await withRunOperation(join(root, 'other'), async () => calls.push('other'), options);
  assert.deepEqual(calls, ['query', 'other']);
  finish();
  await first;
  assert.equal(await second, 'shown');
  assert.deepEqual(calls, ['query', 'other', 'queried', 'present']);
  assert.equal(existsSync(join(root, '.run-operation.lock')), true);
  assert.equal(existsSync(join(root, 'operation.json')), false);
});
test('body failure releases ownership and waiting timeout never runs or unlinks owner', { timeout: 60_000 }, async t => {
  const root = fixture(t);
  await assert.rejects(withRunOperation(root, async () => { throw new Error('failed operation'); }, options), /failed operation/);
  let finish: () => void = () => assert.fail('owner completion resolver was not installed');
  let started: () => void = () => assert.fail('owner acquisition resolver was not installed');
  const acquired = new Promise<void>(resolve => { started = resolve; });
  const owner = withRunOperation(root, () => {
    started();
    return new Promise<void>(resolve => { finish = resolve; });
  }, options);
  await acquired;
  let ran = false;
  await assert.rejects(withRunOperation(root, () => { ran = true; }, { ...options, waitMs: 60 }), /Timed out waiting/);
  assert.equal(ran, false);
  assert.equal(existsSync(join(root, '.run-operation.lock')), true);
  finish(); await owner;
  assert.equal(await withRunOperation(root, async () => 'recovered', options), 'recovered');
});
test('retired PID receipt is not silently adopted or removed', { timeout: 60_000 }, async t => {
  const root = fixture(t);
  writeFileSync(join(root, 'operation.json'), JSON.stringify({ pid: 2147483647, started: 'dead' }));
  await assert.rejects(withRunOperation(root, async () => 'recovered', options), /Retired Service operation receipt/);
  writeFileSync(join(root, 'operation.json'), '{invalid');
  await assert.rejects(withRunOperation(root, async () => assert.fail('must not run'), options), /Retired Service operation receipt/);
  assert.equal(existsSync(join(root, 'operation.json')), true);
});

test('generic writer lease serializes a second file owner without Service receipts', { timeout: 60_000 }, async t => {
  const root = fixture(t);
  const target = join(root, 'report-status.json');
  let finish: () => void = () => assert.fail('writer completion resolver was not installed');
  let entered: () => void = () => assert.fail('writer acquisition resolver was not installed');
  const acquired = new Promise<void>(resolve => { entered = resolve; });
  const first = withWriterLease(target, () => { entered(); return new Promise<void>(resolve => { finish = resolve; }); }, options);
  await acquired;
  let secondRan = false;
  const second = withWriterLease(target, () => { secondRan = true; }, options);
  assert.equal(secondRan, false);
  finish();
  await Promise.all([first, second]);
  assert.equal(secondRan, true);
  assert.equal(existsSync(`${target}.lock`), true);
});

test('independent Bundle process releases its lock before presentation runs', { timeout: 5000 }, async t => {
  const root = fixture(t);
  await stageWebService(root, { sourceRoot: rootPath });
  const bundle = join(root, 'service-bundle');
  const operationUrl = pathToFileURL(join(bundle, 'operation.mjs')).href;
  const child = spawn(process.execPath, ['--input-type=module', '-e', `
    import {withRunOperation} from ${JSON.stringify(operationUrl)};
    import {once} from 'node:events';
    await withRunOperation(process.argv[1], async () => {
      process.stdout.write('locked');
      await once(process.stdin, 'data');
    }, { helperPath: ${JSON.stringify(helperPath)} });
    process.stdin.destroy();
  `, root], { stdio: ['pipe', 'pipe', 'pipe'] });
  t.onTestFinished(() => { if (child.exitCode === null) child.kill('SIGKILL'); });
  const exited = once(child, 'exit');
  await once(child.stdout, 'data');
  let presented = false;
  const result = withRunOperation(root, () => { presented = true; return 'shown'; }, options);
  assert.equal(presented, false);
  child.stdin.end('finish');
  assert.equal(await result, 'shown');
  assert.equal((await exited)[0], 0);
});
