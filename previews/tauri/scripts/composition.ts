import { execFileSync } from 'node:child_process';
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
  if (process.platform === 'win32') {
    const system = process.env.SystemRoot;
    if (!system || process.arch !== 'x64') throw new Error('Windows x64 SDK required for Preview indicator');
    execFileSync(join(system, 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'), [
      '/nologo', '/target:winexe', '/reference:System.Web.Extensions.dll',
      '/out:' + join(previewDirectory, 'preview-agent-indicator.exe'),
      join(sourceProduct, 'native/windows/PreviewIndicator.cs'),
    ], { windowsHide: true });
  }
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
    supplementalLicenseFiles: [{ file: 'cua/LICENSE.md', source: join(repositoryRoot, 'third-party/cua/LICENSE.md') }],
  });
  if (summary.strictFailed) throw new Error('Tauri Preview release notices are incomplete');
}
