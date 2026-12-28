import { nativeBuildTarget, requirePreviewArchive } from "./desktop-target.ts";
import { createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { mkdir, readFile, rename, rm, stat } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { digestBuildInputs, readJsonIfPresent, sha256File, withBuildOwner, writeJsonAtomic } from './build-cache.ts';
import { writePreviewMaterials } from './preview-materials.ts';
import { signingPayload } from './preview-bundle-signature.ts';
import type { PreviewCatalogEntry } from './prepare-preview-release-catalog.ts';
import type { ApplicationEnvironment } from './application-configuration-types.ts';

export interface PreviewPackageOptions {
  id: 'web' | 'tauri'; productManifest: string; stage: string; dist: string; cache: string;
  entry: string; protocolVersion: number; signingKey: string; trustedPublicKeyContent: string;
  environment: ApplicationEnvironment; configurationDigest: string;
}
interface CachedArtifact { inputDigest: string; artifactName: string; sizeBytes: number; sha256: string }

export async function packagePreviewBundle(options: PreviewPackageOptions): Promise<PreviewCatalogEntry> {
  const { id, productManifest, stage, dist, cache, entry, protocolVersion, signingKey, trustedPublicKeyContent, environment, configurationDigest } = options;
  const target = nativeBuildTarget();
  requirePreviewArchive(id, target.platform, target.arch, environment);
  const { version } = JSON.parse(await readFile(productManifest, 'utf8')) as { version: string };
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Invalid ${id} product version`);
  const privateKey = createPrivateKey(await readFile(signingKey));
  const publicDer = createPublicKey(privateKey).export({ type: 'spki', format: 'der' });
  if (trustedPublicKeyContent.trim() !== publicDer.subarray(publicDer.length - 32).toString('base64')) {
    throw new Error('Preview signing key does not match the trusted public key');
  }
  await mkdir(dist, { recursive: true }); await mkdir(cache, { recursive: true });
  return withBuildOwner(join(cache, 'archive'), async () => {
    await writePreviewMaterials(stage, id, entry, target.nodeOS + "-" + target.nodeArch);
    const artifactName = `sdable-preview-${id}-${version}-${target.platform}-${target.arch}.tar.gz`;
    const artifact = join(dist, artifactName);
    const inputDigest = await digestBuildInputs({ namespace: 'preview-material-v4', values: [
      ['target', target.triple], ['id', id], ['version', version], ['protocol', protocolVersion], ['entry', entry],
      ['environment', environment], ['application-configuration', configurationDigest],
    ], paths: [{ path: stage, label: 'material' }] });
    const cached = await readJsonIfPresent<CachedArtifact>(join(cache, 'archive.json'), { invalid: 'miss' });
    let material: CachedArtifact;
    if (cached?.inputDigest === inputDigest && cached.artifactName === artifactName &&
        await stat(artifact).then(value => value.size === cached.sizeBytes, () => false) &&
        await sha256File(artifact).then(value => value === cached.sha256, () => false)) {
      material = cached;
    } else {
      const temporary = join(dist, `.${artifactName}.${process.pid}.partial`);
      try {
        // Git Bash prepends GNU tar on Windows. The bundle options require libarchive.
        const tar = process.platform === 'win32' ? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : '/usr/bin/tar';
        const result = spawnSync(tar, ['-czf', temporary, '--options', 'gzip:!timestamp', '-C', resolve(stage), '.'], { encoding: 'utf8' });
        if (result.error || result.status !== 0) throw new Error(result.error?.message ?? result.stderr ?? 'Preview archive failed');
        material = { inputDigest, artifactName, sizeBytes: (await stat(temporary)).size, sha256: await sha256File(temporary) };
        await rename(temporary, artifact);
      } finally { await rm(temporary, { force: true }); }
      await writeJsonAtomic(join(cache, 'archive.json'), material);
    }
    const basis = { id, version, protocolVersion, platform: target.platform, arch: target.arch, sizeBytes: material.sizeBytes, sha256: material.sha256, entry };
    const candidate = { ...basis, url: artifactName, signature: sign(null, Buffer.from(signingPayload(basis)), privateKey).toString('base64') };
    await writeJsonAtomic(join(dist, 'catalog-v1.json'), { schemaVersion: 1, bundles: [candidate] });
    console.log(`Packaged ${artifactName} (${candidate.sha256})`);
    return candidate;
  });
}
