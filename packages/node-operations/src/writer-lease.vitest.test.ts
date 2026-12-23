import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'vitest';
import { withWriterLease } from './writer-lease.ts';

function fixture(t: TestContext, body: string) {
  const root = mkdtempSync(join(tmpdir(), 'writer-lease-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const helperPath = join(root, 'helper');
  writeFileSync(helperPath, `#!/bin/sh\n${body}\n`, { mode: 0o700 });
  return { target: join(root, 'target'), helperPath };
}

test.skipIf(process.platform === 'win32')('a malformed handshake prevents the write', async t => {
  const { target, helperPath } = fixture(t, 'echo INVALID; cat >/dev/null');
  await assert.rejects(withWriterLease(target, () => writeFileSync(target, 'unexpected'), { helperPath }), /Invalid Bundle writer lock handshake/);
  assert.equal(existsSync(target), false);
});

test.skipIf(process.platform === 'win32')('a failed unlock rejects a successful operation', async t => {
  const { target, helperPath } = fixture(t, 'echo READY; cat >/dev/null; echo "unlock failed" >&2; exit 23');
  await assert.rejects(withWriterLease(target, () => 'ok', { helperPath }), /unlock failed/);
});

test.skipIf(process.platform === 'win32')('losing the helper aborts an active writer', t => {
  const { target, helperPath } = fixture(t, 'echo READY; while [ ! -f "$1.started" ]; do sleep 0.01; done; exit 9');
  const moduleUrl = new URL('./writer-lease.ts', import.meta.url).href;
  const child = spawnSync(process.execPath, ['--input-type=module', '-e', `
    import { withWriterLease } from ${JSON.stringify(moduleUrl)};
    import { writeFileSync } from 'node:fs';
    const [, target, helperPath] = process.argv;
    await withWriterLease(target, async () => {
      writeFileSync(target + '.started', '');
      await new Promise(resolve => setTimeout(resolve, 1000));
      writeFileSync(target, 'unexpected');
    }, { helperPath });
  `, target, helperPath], { encoding: 'utf8', timeout: 4000 });
  assert.equal(child.status, 1, child.stderr);
  assert.match(child.stderr, /writer lease lost during an operation/);
  assert.equal(existsSync(target), false);
});
