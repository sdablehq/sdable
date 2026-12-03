import assert from 'node:assert/strict';
import { test, beforeAll } from 'vitest';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { cpSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { stagePreviewTauriRuntime } from '../../../../previews/tauri/scripts/stage-preview-tauri.ts';

beforeAll(() => {
  if (!process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK) {
    const build = spawnSync('cargo', ['build', '-p', 'sdable-core', '--bin', 'bundle-writer-lock'], { encoding: 'utf8' });
    assert.equal(build.status, 0, build.stderr);
  }
}, 120_000);
const helper = process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK ?? join(resolve(process.env.CARGO_TARGET_DIR ?? 'target'), 'debug/bundle-writer-lock');

test('direct Provider presentation waits for the same runtime owner across instance keys', { timeout: 5000 }, async t => {
  const root = mkdtempSync(join(tmpdir(), 'sdable-provider-owner-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const bundle = join(root, 'bundle');
  mkdirSync(join(bundle, 'preview-tauri'), { recursive: true });
  await stagePreviewTauriRuntime(bundle, { sourceRoot: resolve('.') });
  cpSync(helper, join(bundle, 'service-bundle/bundle-writer-lock'));
  const runtimeRoot = join(root, 'runtime');
  mkdirSync(runtimeRoot);
  const holder = spawn(helper, [join(runtimeRoot, '.run-operation'), '1000'], { stdio: ['pipe', 'pipe', 'pipe'] });
  t.onTestFinished(() => { if (holder.exitCode === null) holder.kill('SIGKILL'); });
  assert.equal((await once(holder.stdout, 'data')).toString(), 'READY\n');
  const provider = spawn(process.execPath, [join(bundle, 'preview-tauri/provider.mjs'), 'releaseComputer'], { stdio: ['pipe', 'pipe', 'pipe'] });
  let stdout = '';
  let stderr = '';
  provider.stdout.on('data', chunk => { stdout += chunk.toString(); });
  provider.stderr.on('data', chunk => { stderr += chunk.toString(); });
  t.onTestFinished(() => { if (provider.exitCode === null) provider.kill('SIGKILL'); });
  provider.stdin.end(JSON.stringify({ runtimeRoot, instanceKey: 'second::tauri' }));
  let finished = false;
  const result = once(provider, 'exit').then(([code]) => { finished = true; return code; });
  await new Promise(resolveDelay => setTimeout(resolveDelay, 150));
  assert.equal(finished, false, 'a second instance cannot enter while the root lease is held');
  holder.stdin.end();
  assert.equal((await once(holder, 'exit'))[0], 0);
  assert.equal(await result, 0, stderr);
  assert.deepEqual(JSON.parse(stdout), { protocolVersion: 1, result: {} });
});
