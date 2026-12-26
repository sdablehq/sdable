import type { TestContext } from "vitest";
import type { BinaryLike } from "node:crypto";
import { test } from 'vitest';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { generateKeyPairSync } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, rmSync, existsSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';
import { localTiltStageOutput, stageTilt } from '../../../third-party/tilt/scripts/stage-tilt.ts';

const hash = (bytes: BinaryLike) => createHash('sha256').update(bytes).digest('hex');
function fixture(t: TestContext, binary = '#!/bin/sh\necho "v0.37.7, fixture"\n') {
  const base = mkdtempSync(join(tmpdir(), 'sdable-tilt-test-'));
  t.onTestFinished(() => rmSync(base, { recursive: true, force: true }));
  const source = join(base, 'source'); mkdirSync(source);
  writeFileSync(join(source, 'tilt'), binary, { mode: 0o755 });
  writeFileSync(join(source, 'LICENSE'), 'fixture license\n');
  writeFileSync(join(source, 'README.md'), 'fixture readme\n');
  execFileSync('tar', ['-czf', join(base, 'archive.tar.gz'), '-C', source, 'tilt', 'LICENSE', 'README.md']);
  const archive = readFileSync(join(base, 'archive.tar.gz'));
  const declaration = { version: '0.37.7', platform: 'darwin-arm64', url: 'https://github.com/tilt-dev/tilt/releases/download/v0.37.7/tilt.0.37.7.mac.arm64.tar.gz', archiveSha256: hash(archive), binarySha256: hash(binary) };
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const signingKey = join(base, 'signing.pem');
  writeFileSync(signingKey, privateKey.export({ type: 'pkcs8', format: 'pem' }));
  const publicDer = publicKey.export({ type: 'spki', format: 'der' });
  const trustedPublicKeyContent = publicDer.subarray(-32).toString('base64');
  const root = (name: string) => {
    const directory = join(base, name, 'third-party/tilt'); mkdirSync(directory, { recursive: true });
    writeFileSync(join(directory, 'distribution.json'), JSON.stringify(declaration));
    const buildInfo = 'fixture build info\n';
    const vendorModules = 'fixture vendor modules\n';
    const noticeText = 'fixture dependency license\n';
    writeFileSync(join(directory, 'buildinfo.txt'), buildInfo);
    writeFileSync(join(directory, 'vendor-modules.txt'), vendorModules);
    mkdirSync(join(directory, 'texts'), { recursive: true });
    writeFileSync(join(directory, 'texts/license.txt'), noticeText);
    writeFileSync(join(directory, 'manifest.json'), JSON.stringify({
      binarySha256: hash(binary), buildInfoSha256: hash(buildInfo), vendorModulesSha256: hash(vendorModules),
      packages: [{ path: 'example.org/dependency', version: 'v1.0.0', texts: [{ file: 'texts/license.txt', sha256: hash(noticeText), url: 'https://example.org/LICENSE', originalPath: 'LICENSE' }] }],
    }));
    return directory;
  };
  let downloads = 0;
  const options = { cacheRoot: join(base, 'cache'), platform: 'darwin-arm64', signingKey, trustedPublicKeyContent, artifactBaseUrl: pathToFileURL(join(base, 'tilt-assets')).href, fetchArchive: async () => { downloads++; return new Response(archive); } };
  return { root, options, archive, declaration, downloads: () => downloads };
}

test('cold preparation, independent workspaces and repair reuse one verified download', { timeout: 30_000 }, async t => {
  const f = fixture(t), first = f.root('first'), second = f.root('second');
  await stageTilt({ ...f.options, root: first });
  await stageTilt({ ...f.options, root: second });
  assert.equal(f.downloads(), 1);
  const stagedArchive = join(second, '.runtime/dist', `${f.declaration.archiveSha256}.tar.gz`);
  writeFileSync(stagedArchive, 'corrupt');
  await stageTilt({ ...f.options, root: second });
  assert.equal(f.downloads(), 1);
  assert.equal(hash(readFileSync(stagedArchive)), f.declaration.archiveSha256);
  rmSync(f.options.cacheRoot, { recursive: true });
  await assert.rejects(stageTilt({ ...f.options, root: second, fetchArchive: async () => { throw Error('offline'); } }), /offline/);
  assert.deepEqual(readdirSync(f.options.cacheRoot), []);
});

test('test staging publishes to the catalog path selected by the build context', { timeout: 30_000 }, async t => {
  const f = fixture(t), productRoot = f.root('workspace');
  const repositoryRoot = resolve(productRoot, '../../..');
  const catalog = join(repositoryRoot, '.runtime/local-delivery/tilt/catalog.json');
  const output = localTiltStageOutput(pathToFileURL(catalog).href);
  const asset = await stageTilt({ ...f.options, root: productRoot, ...output });
  assert.deepEqual(readFileSync(new URL(asset.url)), f.archive);
  assert.equal(existsSync(catalog), true);
});

test('corrupt cache and failed download cannot publish resources; retry recovers', { timeout: 30_000 }, async t => {
  const f = fixture(t), root = f.root('workspace');
  mkdirSync(f.options.cacheRoot);
  const cache = join(f.options.cacheRoot, `${f.declaration.archiveSha256}.tar.gz`);
  writeFileSync(cache, 'corrupt');
  await assert.rejects(stageTilt({ ...f.options, root, fetchArchive: async () => new Response('bad') }), /archive checksum/);
  assert.equal(existsSync(join(root, '.runtime/dist/catalog-v1.json')), false);
  assert.deepEqual(readdirSync(f.options.cacheRoot), [`${f.declaration.archiveSha256}.tar.gz`]);
  await assert.rejects(stageTilt({ ...f.options, root, fetchArchive: async () => new Response('', { status: 503 }) }), /HTTP 503/);
  await stageTilt({ ...f.options, root });
  assert.equal(hash(readFileSync(cache)), f.declaration.archiveSha256);
});

test('binary mismatch, version mismatch and unsupported platforms fail closed', { timeout: 30_000 }, async t => {
  const f = fixture(t), root = f.root('wrong-binary');
  writeFileSync(join(root, 'distribution.json'), JSON.stringify({ ...f.declaration, binarySha256: '0'.repeat(64) }));
  await assert.rejects(stageTilt({ ...f.options, root }), /binary checksum/);
  assert.equal(existsSync(join(root, '.runtime/dist/catalog-v1.json')), false);
  for (const platform of ['darwin-x64', 'linux-arm64', 'linux-x64']) {
    await assert.rejects(stageTilt({ ...f.options, root, platform }), /Unsupported managed Tilt platform/);
  }
  const wrong = fixture(t, '#!/bin/sh\necho "v0.0.0, wrong"\n');
  await assert.rejects(stageTilt({ ...wrong.options, root: wrong.root('wrong-version') }), /version probe/);
});

test('concurrent preparations publish complete archives and clean temporary files', { timeout: 30_000 }, async t => {
  const f = fixture(t);
  await Promise.all(['one', 'two'].map(name => stageTilt({ ...f.options, root: f.root(name) })));
  assert.deepEqual(readdirSync(f.options.cacheRoot), [`${f.declaration.archiveSha256}.tar.gz`]);
});
