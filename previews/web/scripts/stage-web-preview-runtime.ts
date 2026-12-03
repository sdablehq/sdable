import { copyFileSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { productRoot, stageRoot } from './composition.ts';

export async function stageWebPreviewRuntime(destination = stageRoot): Promise<void> {
  if (process.platform !== 'darwin' || process.arch !== 'arm64') throw new Error('Web Preview runtime currently builds only on macOS arm64');
  const nativeRoot = join(productRoot, 'native');
  execFileSync('swift', ['build', '--package-path', nativeRoot, '-c', 'release'], { cwd: productRoot, stdio: 'inherit' });
  const executable = join(destination, 'preview-host/sdable-preview-host');
  mkdirSync(dirname(executable), { recursive: true });
  copyFileSync(join(nativeRoot, 'preview-capabilities.json'), join(destination, 'preview-capabilities.json'));
  copyFileSync(join(nativeRoot, '.build/release/sdable-preview-host'), executable);
  execFileSync('/usr/bin/codesign', ['--force', '--sign', process.env.SDABLE_PREVIEW_CODE_SIGN_IDENTITY ?? '-', '--entitlements', join(nativeRoot, 'SdablePreviewHost.entitlements'), executable], { stdio: 'inherit' });
}
