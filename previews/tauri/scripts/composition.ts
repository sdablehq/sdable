import { readFile, rm } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stageServiceBundle } from '@sdable/build-tools/stage-service-bundle';
import { stageThirdPartyNotices } from '@sdable/build-tools/stage-third-party-notices';
import { stageCuaSdkRuntime } from './stage-cua-sdk.ts';
export const productRoot = fileURLToPath(new URL('..', import.meta.url));
export const repositoryRoot = resolve(productRoot, '../..');
export const runtimeRoot = join(productRoot, '.runtime');
export const stageRoot = join(runtimeRoot, 'stage');

export async function stagePreviewTauriRuntime(destination = stageRoot, { sourceRoot = repositoryRoot }: { sourceRoot?: string } = {}): Promise<string[]> {
  const sourceProduct = join(sourceRoot, "previews/tauri");
  const previewDirectory = join(destination, "preview-tauri");
  await rm(join(previewDirectory, "cua-transport.mjs"), { force: true });
  await stageCuaSdkRuntime(sourceProduct, previewDirectory);
  return stageServiceBundle({
    id: 'tauri',
    repositoryRoot: sourceRoot, destination, entry: join(sourceProduct, 'src/service-entry.ts'), externalPackages: ['@trycua/cua-driver'],
    moduleRoots: [
      { source: join(sourceProduct, 'src'), destination: 'preview-tauri' },
      { source: join(sourceRoot, 'packages/service-runtime/src'), destination: 'service-bundle' },
      { source: join(sourceRoot, 'packages/node-operations/src'), destination: 'service-bundle' },
      { source: join(sourceRoot, 'packages/preview-contracts/src'), destination: 'preview-tauri/contracts' },
    ],
    additionalEntries: ['provider', 'worker'].map(name => ({ source: join(sourceProduct, 'src', name + '.ts'), destination: `preview-tauri/${name}.mjs` })),
  });
}

export async function stageTauriNotices(): Promise<void> {
  const manifest = join(productRoot, 'package.json');
  const product = JSON.parse(await readFile(manifest, 'utf8')) as { sdableDelivery: { nativeTargets: Array<{ kind: string; manifest: string; target?: string }> } };
  const targets = product.sdableDelivery.nativeTargets;
  const summary = await stageThirdPartyNotices({
    repositoryRoot, productManifest: manifest, output: join(runtimeRoot, 'notices'), strict: process.env.SDABLE_RELEASE_NOTICES === '1',
    cargoTargets: targets.filter(target => target.kind === 'cargo').map(target => ({ ...target, manifest: resolve(productRoot, target.manifest) })),
    swiftPackages: targets.filter(target => target.kind === 'swift').map(target => dirname(resolve(productRoot, target.manifest))),
    supplementalLicenseFiles: [{ file: 'cua/LICENSE.md', source: join(productRoot, 'third-party/cua/LICENSE.md') }],
    supplementalAssets: [{ source: join(productRoot, 'third-party/cua'), destination: 'third-party/cua' }],
  });
  if (summary.strictFailed) throw new Error('Tauri Preview release notices are incomplete');
}
