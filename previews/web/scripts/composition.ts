import { readFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stageServiceBundle } from '@sdable/build-tools/stage-service-bundle';
import { stageThirdPartyNotices } from '@sdable/build-tools/stage-third-party-notices';
export const productRoot = fileURLToPath(new URL('..', import.meta.url));
export const repositoryRoot = resolve(productRoot, '../..');
export const runtimeRoot = join(productRoot, '.runtime');
export const stageRoot = join(runtimeRoot, 'stage');

export async function stageWebService(destination = stageRoot, { sourceRoot = repositoryRoot }: { sourceRoot?: string } = {}): Promise<string[]> {
  const sourceProduct = join(sourceRoot, "previews/web");
  return stageServiceBundle({
    id: 'web',
    repositoryRoot: sourceRoot, destination, entry: join(sourceProduct, 'src/service-entry.ts'),
    moduleRoots: [
      { source: join(sourceProduct, 'src'), destination: 'service-bundle' },
      { source: join(sourceRoot, 'packages/service-runtime/src'), destination: 'service-bundle' },
      { source: join(sourceRoot, 'packages/node-operations/src'), destination: 'service-bundle' },
      { source: join(sourceRoot, 'packages/preview-contracts/src'), destination: 'service-bundle/contracts' },
    ],
  });
}

export async function stageWebNotices(): Promise<void> {
  const manifest = join(productRoot, 'package.json');
  const product = JSON.parse(await readFile(manifest, 'utf8')) as { sdableDelivery: { nativeTargets: Array<{ kind: string; manifest: string; target?: string }> } };
  const targets = product.sdableDelivery.nativeTargets;
  const summary = await stageThirdPartyNotices({
    repositoryRoot, productManifest: manifest, output: join(runtimeRoot, 'notices'),
    strict: process.env.SDABLE_RELEASE_NOTICES === '1',
    cargoTargets: targets.filter(target => target.kind === 'cargo').map(target => ({ ...target, manifest: resolve(productRoot, target.manifest) })),
    swiftPackages: process.platform !== 'darwin' ? [] : targets.filter(target => target.kind === 'swift').map(target => dirname(resolve(productRoot, target.manifest))),
  });
  if (summary.strictFailed) throw new Error('Web Preview release notices are incomplete');
}
