import { test, beforeAll, afterAll } from 'vitest';
import assert from 'node:assert/strict';
import { mkdtempSync, copyFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { productRoot, repositoryRoot } from '../../../../previews/tauri/scripts/composition.ts';
import type { SpawnSyncOptionsWithStringEncoding, SpawnSyncReturns } from 'node:child_process';

const native = join(productRoot, 'native');
let output: string;
let helper: string;
type RunOptions = Omit<SpawnSyncOptionsWithStringEncoding, 'encoding'>;
const run = (file: string, args: string[] = [], options: RunOptions = {}): SpawnSyncReturns<string> =>
  spawnSync(file, args, { timeout: 30000, ...options, encoding: 'utf8' });
beforeAll(() => {
  output = mkdtempSync(join(tmpdir(), 'sdable-indicator-test-'));
  helper = join(output, 'preview-agent-indicator');
  const buildArgs = ['build', '--package-path', native, '--scratch-path', join(output, 'build'), '--product', 'preview-agent-indicator'];
  const built = run('/usr/bin/swift', buildArgs, { timeout: 120000 });
  assert.equal(built.status, 0, built.stderr || built.error?.message);
  const location = run('/usr/bin/swift', [...buildArgs, '--show-bin-path']);
  assert.equal(location.status, 0, location.stderr || location.error?.message);
  copyFileSync(join(location.stdout.trim(), 'preview-agent-indicator'), helper);
  copyFileSync(join(repositoryRoot, 'assets/brand/icons/128x128.png'), join(output, 'sdable-icon.png'));
}, 180_000);
afterAll(() => { if (output) rmSync(output, { recursive: true, force: true }); });

test('malformed private snapshot fails closed before creating a visible projection', { timeout: 60_000 }, () => {
  const result = run(helper, [], { input: 'not-json\n' });
  assert.equal(result.status, 1, result.stderr);
  const message = JSON.parse(result.stdout.trim());
  assert.equal(message.ready, false);
  assert.equal(message.version, 1);
  assert.equal(typeof message.error, 'string');
});
test('window destruction racing a Host snapshot stays hidden and permits a fresh observation', { timeout: 60_000 }, () => {
  const result = run(helper, [], { input: JSON.stringify({ version: 1, target: { windowId: 4294967295, pid: process.pid }, changeName: 'fixture', watchPids: [process.pid, process.ppid] }) + '\n' });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(result.stdout.trim()).ready, true);
});
test('Host EOF ends the helper even before the first snapshot', { timeout: 60_000 }, () => {
  const result = run(helper, [], { input: '' });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, '');
});
