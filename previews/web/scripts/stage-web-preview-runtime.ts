import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { productRoot, stageRoot } from './composition.ts';

export async function stageWebPreviewRuntime(destination = stageRoot): Promise<void> {
  if (process.platform === 'win32' && process.arch === 'x64') {
    mkdirSync(destination, { recursive: true });
    writeFileSync(join(destination, 'preview-capabilities.json'), JSON.stringify({ expand: false }) + '\n');
    return;
  }
  if (process.platform !== 'darwin' || process.arch !== 'arm64') throw new Error('Unsupported Web Preview target');
  const nativeRoot = join(productRoot, 'native');
  execFileSync('swift', ['build', '--package-path', nativeRoot, '-c', 'release'], { cwd: productRoot, stdio: 'inherit' });
  const executable = join(destination, 'preview-host/sdable-preview-host');
  mkdirSync(dirname(executable), { recursive: true });
  copyFileSync(join(nativeRoot, 'preview-capabilities.json'), join(destination, 'preview-capabilities.json'));
  copyFileSync(join(nativeRoot, '.build/release/sdable-preview-host'), executable);
  writeFileSync(join(dirname(executable), 'managed-kernel-v1'), '1\n');
  execFileSync('/usr/bin/codesign', ['--force', '--sign', process.env.SDABLE_PREVIEW_CODE_SIGN_IDENTITY ?? '-', '--entitlements', join(nativeRoot, 'SdablePreviewHost.entitlements'), executable], { stdio: 'inherit' });
}
