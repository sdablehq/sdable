import assert from 'node:assert/strict';
import { test } from 'vitest';
import { mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { appendBytes, publishBytes } from '@sdable/node-operations/publication';

test('create-new cannot replace an existing result, and append only extends its log', { timeout: 60_000 }, t => {
  const directory = mkdtempSync(join(tmpdir(), 'sdable-publisher-'));
  t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  const path = join(directory, 'results.ndjson');
  publishBytes(path, '{"id":1}\n', { mode: 'createNew' });
  assert.throws(() => publishBytes(path, '{"id":2}\n', { mode: 'createNew' }), /already exists/);
  appendBytes(path, '{"id":2}\n');
  assert.equal(readFileSync(path, 'utf8'), '{"id":1}\n{"id":2}\n');
  assert.deepEqual(readdirSync(directory), ['results.ndjson']);
});

test('replace refuses a symlink and does not alter its destination', { timeout: 60_000 }, t => {
  const directory = mkdtempSync(join(tmpdir(), 'sdable-publisher-'));
  t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  const target = join(directory, 'target.json');
  const link = join(directory, 'link.json');
  publishBytes(target, 'original', { mode: 'createNew' });
  symlinkSync(target, link);
  assert.throws(() => publishBytes(link, 'changed'), /not a regular file/);
  assert.equal(readFileSync(target, 'utf8'), 'original');
  publishBytes(target, 'updated');
  assert.equal(readFileSync(target, 'utf8'), 'updated');
});
