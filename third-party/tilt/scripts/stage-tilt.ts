import { publishBuildOutput } from '@sdable/node-operations/publication';
import { existsSync } from 'node:fs';
import { copyFile, mkdir, readFile, rename, rm, stat } from 'node:fs/promises';
import { createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { basename, dirname, join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { readTiltDistribution, tiltFileMatches, withTiltUpstream, type TiltUpstreamCommand } from './tilt-upstream.ts';
import { fileURLToPath } from 'node:url';
import { withBuildOwner } from '@sdable/build-tools/build-cache';
import { joinArtifactUrl, resolveApplicationBuildContext } from '../../../tooling/build/src/application-build-context.ts';
import { readTiltNotices, type TiltNoticeManifest } from './tilt-notices.ts';
import { tiltAssetSigningPayload, type TiltAsset } from './tilt-asset.ts';

const productRoot = fileURLToPath(new URL('..', import.meta.url));
export function localTiltStageOutput(catalogUrl: string): { output: string; catalogName: string } {
  const url = new URL(catalogUrl);
  if (url.protocol !== 'file:') throw new Error('Local Tilt staging requires a configured file catalog URL');
  const catalog = fileURLToPath(url);
  return { output: dirname(catalog), catalogName: basename(catalog) };
}
export interface TiltAssetOptions {
  root?: string; output?: string; cacheRoot?: string; platform?: string;
  artifactBaseUrl: string; catalogName?: string;
  fetchArchive?: typeof fetch; signingKey?: string; trustedPublicKeyContent?: string;
}

const stageCommand: TiltUpstreamCommand = async (command, args, { kind }) => {
  const result = spawnSync(command, args, { encoding: 'utf8', ...(kind === 'version' ? { timeout: 10_000 } : {}) });
  if (kind === 'extract' && (result.error || result.status !== 0)) throw new Error(result.error?.message ?? `Tilt extraction failed: ${result.stderr}`);
  return { stdout: result.stdout ?? '', status: result.status };
};

export async function stageTilt({
  root = productRoot, output = join(root, '.runtime/dist'),
  cacheRoot,
  platform = `${process.platform}-${process.arch}`, fetchArchive = fetch,
  artifactBaseUrl, catalogName = 'catalog-v1.json',
  signingKey = process.env.SDABLE_PREVIEW_SIGNING_KEY,
  trustedPublicKeyContent,
}: TiltAssetOptions): Promise<TiltAsset> {
  const distribution = readTiltDistribution(root, platform);
  const { version, archiveSha256, binarySha256, url } = distribution;
  if (!signingKey) throw new Error('Tilt asset requires an explicit signing key');
  if (typeof trustedPublicKeyContent !== 'string' || !trustedPublicKeyContent.trim()) throw new Error('Tilt asset requires a trusted public key');
  const privateKey = createPrivateKey(await readFile(signingKey));
  const publicDer = createPublicKey(privateKey).export({ type: 'spki', format: 'der' });
  if (trustedPublicKeyContent.trim() !== publicDer.subarray(-32).toString('base64')) {
    throw new Error('Tilt signing key does not match the trusted public key');
  }
  return withBuildOwner(join(root, '.runtime/cache/build'), async () => {
    return withTiltUpstream({ root, ...(cacheRoot ? { cacheRoot } : {}), platform, fetchArchive, command: stageCommand }, async ({ directory: temporary, archive: cachedArchive, binary }) => {
      const windows = platform === 'win32-x64';
      const entry = windows ? 'tilt.exe' : 'tilt';
      const dependencies = readTiltNotices(binary, root, windows);
      const source = JSON.parse(await readFile(join(root, 'manifest.json'), 'utf8')) as TiltNoticeManifest & { sourceRevision: string; sourceArchiveUrl: string; sourceArchiveSha256: string };
      const notices = [`Tilt ${version}\nUpstream binary: ${url}\nArchive SHA-256: ${archiveSha256}\nBinary SHA-256: ${binarySha256}\nSource revision: ${source.sourceRevision}\nSource archive: ${source.sourceArchiveUrl}\nSource archive SHA-256: ${source.sourceArchiveSha256}\n`,
        `Upstream LICENSE\n${await readFile(join(temporary, 'LICENSE'), 'utf8')}`,
        `Upstream README.md\n${await readFile(join(temporary, 'README.md'), 'utf8')}`];
      for (const record of dependencies) {
        notices.push(`${record.name} ${record.version}${record.replacement ? ` (replacement: ${record.replacement.path} ${record.replacement.version})` : ''}`);
        for (const [index, path] of record.texts.entries()) {
          const text = record.sources[index]!;
          notices.push(`Source: ${text.url}\nOriginal path: ${text.basis}\n${await readFile(join(root, path.slice('third-party/tilt/'.length)), 'utf8')}`);
        }
      }
      const artifactName = archiveSha256 + (windows ? '.zip' : '.tar.gz');
      const unsigned: Omit<TiltAsset, 'signature'> = {
        schemaVersion: 1, version, platform: windows ? 'windows' : 'darwin', arch: windows ? 'x86_64' : 'aarch64', upstreamUrl: url,
        url: joinArtifactUrl(artifactBaseUrl, artifactName), sizeBytes: (await stat(cachedArchive)).size,
        sha256: archiveSha256, binarySha256, entry, requiredFiles: [entry, 'LICENSE', 'README.md'],
        noticesText: notices.join('\n\n'),
      };
      const asset: TiltAsset = { ...unsigned, signature: sign(null, Buffer.from(tiltAssetSigningPayload(unsigned)), privateKey).toString('base64') };
      await mkdir(output, { recursive: true });
      const archive = join(output, artifactName);
      if (!await tiltFileMatches(archive, archiveSha256)) {
        const candidate = join(output, `.${archiveSha256}.${process.pid}.partial`);
        try { await copyFile(cachedArchive, candidate); if (!await tiltFileMatches(candidate, archiveSha256)) throw new Error('Tilt archive copy checksum mismatch'); await rename(candidate, archive); }
        finally { await rm(candidate, { force: true }); }
      }
      const catalog = join(output, catalogName);
      publishBuildOutput(catalog, JSON.stringify(asset, null, 2) + '\n', { mode: existsSync(catalog) ? 'replace' : 'createNew' });
      console.log(`Prepared immutable Tilt ${version} (${archiveSha256})`);
      return asset;
    });
  });
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const repositoryRoot = fileURLToPath(new URL('../../../', import.meta.url));
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot, args: process.argv.slice(2) });
  if (remainingArgs.length) throw new Error('stage-tilt does not accept positional arguments');
  const localTest = resolved.context.environment === 'test';
  const catalog = resolved.context.configuration.delivery.tilt.catalogUrl;
  const localOutput = localTest ? localTiltStageOutput(catalog) : { catalogName: basename(new URL(catalog).pathname) };
  await stageTilt({
    artifactBaseUrl: resolved.context.configuration.publishing.tilt.artifactBaseUrl,
    trustedPublicKeyContent: resolved.context.configuration.delivery.publicKey,
    ...localOutput,
  });
}
