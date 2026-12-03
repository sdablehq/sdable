import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { TestContext } from 'vitest';

export function tiltUpstreamFixture(t: TestContext, input: string | ((root: string) => string) = '#!/bin/sh\necho "v0.37.7, fixture"\n') {
  const root = mkdtempSync(join(tmpdir(), 'sdable-tilt-input-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const binary = typeof input === 'function' ? input(root) : input;
  const upstream = join(root, 'source'); mkdirSync(upstream);
  writeFileSync(join(upstream, 'tilt'), binary, { mode: 0o755 });
  writeFileSync(join(upstream, 'LICENSE'), 'upstream license');
  writeFileSync(join(upstream, 'README.md'), 'upstream readme');
  const archivePath = join(root, 'archive.tar.gz');
  execFileSync('/usr/bin/tar', ['-czf', archivePath, '-C', upstream, 'tilt', 'LICENSE', 'README.md']);
  const archive = readFileSync(archivePath);
  const hash = (bytes: Buffer | string) => createHash('sha256').update(bytes).digest('hex');
  const declaration = { version: '0.37.7', platform: 'darwin-arm64', url: 'https://github.com/tilt-dev/tilt/releases/download/v0.37.7/tilt.0.37.7.mac.arm64.tar.gz', archiveSha256: hash(archive), binarySha256: hash(binary) };
  const product = join(root, 'third-party/tilt'); mkdirSync(product, { recursive: true });
  writeFileSync(join(product, 'distribution.json'), JSON.stringify(declaration));
  const cacheRoot = join(root, '.runtime/cache');
  const options = { cacheRoot, fetchArchive: async () => new Response(archive) };
  return { root, product, declaration, archive, options };
}
