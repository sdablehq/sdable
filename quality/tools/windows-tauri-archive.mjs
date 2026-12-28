// Exercise the local test archive with a disposable signing key. Never write
// a release catalog or reuse the configured release credentials.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { generateKeyPairSync, verify, createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { packagePreviewBundle } from '../../tooling/build/src/package-preview-bundle.ts';
import { signingPayload } from '../../tooling/build/src/preview-bundle-signature.ts';
import { requirePreviewTarget } from '../../tooling/build/src/desktop-target.ts';
assert.equal(process.platform + '-' + process.arch, 'win32-x64');
const base = mkdtempSync(join(tmpdir(), 'sdable-tauri-archive-'));
try {
  const stage = resolve('previews/tauri/.runtime/stage');
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const signingKey = join(base, 'test.pem');
  writeFileSync(signingKey, privateKey.export({ type: 'pkcs8', format: 'pem' }), { flag: 'wx' });
  const options = {
    id: 'tauri',
    productManifest: resolve('previews/tauri/package.json'),
    stage,
    dist: join(base, 'dist'),
    cache: join(base, 'cache'),
    entry: 'preview-tauri/provider.mjs',
    protocolVersion: 1,
    signingKey,
    trustedPublicKeyContent: publicKey
      .export({ type: 'spki', format: 'der' })
      .subarray(-32)
      .toString('base64'),
    environment: 'test',
    configurationDigest: 'windows-local-test',
  };
  const item = await packagePreviewBundle(options);
  const archive = join(options.dist, item.url);
  assert.ok(
    verify(null, Buffer.from(signingPayload(item)), publicKey, Buffer.from(item.signature, 'base64')),
  );
  assert.equal(item.sha256, createHash('sha256').update(readFileSync(archive)).digest('hex'));
  assert.throws(() => requirePreviewTarget(item.id, item.platform, item.arch), /Unsupported Preview target/);
  await assert.rejects(
    packagePreviewBundle({ ...options, environment: 'production' }),
    /Unsupported Preview target/,
  );
  const unpack = join(base, 'unpacked');
  mkdirSync(unpack);
  execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-xzf', archive, '-C', unpack], {
    windowsHide: true,
  });
  for (const file of [
    'service-bundle/entry.mjs',
    'preview-tauri/integration.exe',
    'preview-tauri/preview-agent-indicator.exe',
    'preview-tauri/windows-status.mjs',
    item.entry,
  ]) {
    assert.ok(existsSync(join(unpack, file)), file);
    assert.deepEqual(readFileSync(join(unpack, file)), readFileSync(join(stage, file)));
  }
  console.log('Windows test archive verified. Production and catalog import denied.');
} finally {
  rmSync(base, { force: true, recursive: true, maxRetries: 4 });
}
