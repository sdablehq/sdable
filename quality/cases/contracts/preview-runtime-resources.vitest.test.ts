import assert from 'node:assert/strict';
import { test } from 'vitest';
import { mkdtempSync, readFileSync, statSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { boundedWriter, logTail, LOG_LIMIT } from '@sdable/service-runtime/runtime-log';

test('long-running output rotates at the write boundary and bounded tail retains recent errors', () => {
  const directory = mkdtempSync(join(tmpdir(), 'preview-log-test-'));
  try {
    const path = join(directory, 'runtime.log');
    const writer = boundedWriter(path);
    writer.write(Buffer.alloc(LOG_LIMIT * 4 + 100, 97));
    writer.write(Buffer.from('\nlatest failure\n'));
    writer.close();
    assert.ok(statSync(path).size <= LOG_LIMIT);
    assert.ok(statSync(`${path}.1`).size <= LOG_LIMIT);
    assert.equal(logTail(path, 2), 'latest failure\n');
    assert.ok(logTail(path, 5000).length <= 256 * 1024);
  } finally { rmSync(directory, { recursive: true, force: true }); }
});

test('log supervisor drains stdout and stderr and returns service failure', () => {
  const directory = mkdtempSync(join(tmpdir(), 'preview-log-supervisor-'));
  try {
    const path = join(directory, 'runtime.log');
    const result = spawnSync(process.execPath, ['packages/service-runtime/src/runtime-log.ts', path, '/bin/sh', '-c',
      'echo service-output; echo service-error >&2; exit 7'], { timeout: 5000 });
    assert.equal(result.status, 7);
    const content = readFileSync(path, 'utf8');
    assert.match(content, /service-output/);
    assert.match(content, /service-error/);
  } finally { rmSync(directory, { recursive: true, force: true }); }
});
