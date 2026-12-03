import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync, writeFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'vitest';
import { tiltUpstreamFixture } from '../../../quality/fixtures/native/tilt-upstream.ts';
import { browserPreparationCommand } from '../../../quality/material-inputs/browser-chromium.ts';
import { withTiltUpstream, type TiltUpstreamCommand } from './tilt-upstream.ts';
const command: TiltUpstreamCommand = async (file, args, { signal }) => ({ stdout: await browserPreparationCommand(file, args, process.cwd(), process.env, signal), status: 0 });

test('upstream owner supplies exact bytes, reuses verified cache and cleans failure before retry', async t => {
  const f = tiltUpstreamFixture(t);
  const options = { ...f.options, root: f.product, command };
  let temporary = '';
  await withTiltUpstream(options, async material => {
    temporary = material.directory;
    assert.deepEqual(readFileSync(material.archive), f.archive);
    assert.ok(readFileSync(material.binary, 'utf8').includes('v0.37.7'));
  });
  assert.equal(existsSync(temporary), false);
  await withTiltUpstream({ ...options, fetchArchive: async () => { throw Error('must reuse cache'); } }, async () => {});
  const cache = join(f.options.cacheRoot, `${f.declaration.archiveSha256}.tar.gz`);
  writeFileSync(cache, 'corrupt');
  await assert.rejects(withTiltUpstream({ ...options, fetchArchive: async () => new Response('bad') }, async () => {}), /archive checksum/);
  assert.deepEqual(readdirSync(f.options.cacheRoot), [`${f.declaration.archiveSha256}.tar.gz`]);
  await withTiltUpstream(options, async () => {});
  writeFileSync(join(f.product, 'distribution.json'), JSON.stringify({ ...f.declaration, binarySha256: '0'.repeat(64) }));
  await assert.rejects(withTiltUpstream(options, async () => {}), /binary checksum/);
  assert.deepEqual(readdirSync(f.options.cacheRoot), [`${f.declaration.archiveSha256}.tar.gz`]);
});

test('cancelled download cleans unpublished bytes and supports retry', async t => {
  const f = tiltUpstreamFixture(t), controller = new AbortController();
  const preparation = withTiltUpstream({ root: f.product, command, ...f.options, signal: controller.signal, fetchArchive: async (_url, init) => {
    controller.abort();
    init?.signal?.throwIfAborted();
    return new Response(f.archive);
  } }, async () => {});
  await assert.rejects(preparation, { name: 'AbortError' });
  assert.deepEqual(readdirSync(f.options.cacheRoot), []);
  await withTiltUpstream({ root: f.product, command, ...f.options }, async () => {});
});

test('unconfirmed command cleanup retains extraction and primary diagnostics', async t => {
  const f = tiltUpstreamFixture(t);
  const primary = Object.assign(new Error('command cleanup uncertain'), { code: 'material_preparation_cleanup_unconfirmed' });
  await assert.rejects(withTiltUpstream({ root: f.product, ...f.options, command: async () => { throw primary; } }, async () => {}), error => error === primary);
  const temporary = readdirSync(f.options.cacheRoot).find(name => name.startsWith('.prepare-'));
  assert.ok(temporary);
  rmSync(join(f.options.cacheRoot, temporary), { recursive: true });
});
