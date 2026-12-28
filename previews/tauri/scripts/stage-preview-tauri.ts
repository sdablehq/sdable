import { withBuildOwner } from '@sdable/build-tools/build-cache';
import { stageBundleWriterLock } from '@sdable/build-tools/stage-bundle-writer-lock';
import { cp, mkdir, rm } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { signCuaSdkNativeLibraries } from './stage-cua-sdk.ts';
import { productRoot, repositoryRoot, runtimeRoot, stageRoot, stagePreviewTauriRuntime } from './composition.ts';
export { stagePreviewTauriRuntime } from './composition.ts';

export async function buildTauriPreview(): Promise<void> {
  const windows = process.platform === 'win32' && process.arch === 'x64';
  if (!windows && (process.platform !== 'darwin' || process.arch !== 'arm64')) {
    throw new Error('Tauri Preview requires Windows x64 or macOS arm64');
  }
  await rm(stageRoot, { recursive: true, force: true }); await mkdir(stageRoot, { recursive: true });
  const destination = join(stageRoot, 'preview-tauri');
  await stagePreviewTauriRuntime();
  stageBundleWriterLock(repositoryRoot, join(stageRoot, 'service-bundle'));
  await cp(join(productRoot, 'src/preview-capabilities.json'), join(stageRoot, 'preview-capabilities.json'));
  await cp(join(productRoot, 'src/preview-capabilities.json'), join(destination, 'preview-capabilities.json'));
  await cp(join(repositoryRoot, 'packages/preview-contracts/src/native-tools.json'), join(destination, 'native-tools.json'));
  const identity = process.env.SDABLE_PREVIEW_CODE_SIGN_IDENTITY ?? '-';
  if (!windows) await signCuaSdkNativeLibraries(destination, identity);
  execFileSync('cargo', ['build', '--locked', '--release', '-p', 'sdable-tauri-preview-integration'], { cwd: repositoryRoot, stdio: 'inherit' });
  const suffix = windows ? '.exe' : '';
  await cp(join(process.env.CARGO_TARGET_DIR ? resolve(repositoryRoot, process.env.CARGO_TARGET_DIR) : join(repositoryRoot, 'target'), 'release/sdable-tauri-preview-integration' + suffix), join(destination, 'integration' + suffix));
  if (windows) return;
  const nativeRoot = join(productRoot, 'native');
  execFileSync('swift', ['build', '--package-path', nativeRoot, '-c', 'release'], { cwd: productRoot, stdio: 'inherit' });
  for (const name of ['process-path', 'preview-agent-indicator']) await cp(join(nativeRoot, '.build/release', name), join(destination, name));
  await cp(join(repositoryRoot, 'assets/brand/icons/128x128.png'), join(destination, 'sdable-icon.png'));
  for (const name of ['integration', 'process-path', 'preview-agent-indicator']) {
    execFileSync('/usr/bin/codesign', ['--force', '--sign', identity, join(destination, name)], { stdio: 'inherit' });
  }
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await withBuildOwner(join(runtimeRoot, 'cache/build'), buildTauriPreview);
